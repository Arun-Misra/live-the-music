use crate::addon::{AddonError, AddonQuality, AddonTrack};
use crate::addon_client::AddonClient;
use std::collections::HashSet;

/// Reproduces the legacy resolver's query ladder and conservative metadata matching.
/// Search is unmetered; the caller still makes at most one metered /stream request.
pub fn resolve_candidate(
    client: &AddonClient,
    title: &str,
    artist: &str,
    duration_seconds: Option<u64>,
    album: Option<&str>,
    quality: AddonQuality,
    atmos: bool,
) -> Result<Option<AddonTrack>, AddonError> {
    if title.trim().is_empty() || artist.trim().is_empty() || quality == AddonQuality::YoutubeOnly {
        return Ok(None);
    }
    let clean_title = clean_for_search(title);
    let clean_artist = clean_for_search(artist);
    let unaccent_title = normalize_text(&clean_title);
    let unaccent_artist = normalize_text(&clean_artist);
    let mut queries = vec![
        format!("{} {}", clean_title, clean_artist)
            .trim()
            .to_owned(),
    ];
    if !unaccent_title.is_empty() && unaccent_title != clean_title.to_lowercase() {
        queries.push(
            format!("{unaccent_title} {unaccent_artist}")
                .trim()
                .to_owned(),
        );
    }
    queries.push(clean_title.trim().to_owned());
    if !unaccent_title.is_empty() && unaccent_title != clean_title.to_lowercase() {
        queries.push(unaccent_title.trim().to_owned());
    }
    let mut seen_queries = HashSet::new();
    queries.retain(|q| !q.is_empty() && seen_queries.insert(q.to_lowercase()));

    for query in queries {
        let tracks = match client.search(&query, quality, atmos) {
            Ok(tracks) => tracks,
            Err(_) => continue,
        };
        let mut scored: Vec<(i32, AddonTrack)> = tracks
            .into_iter()
            .filter_map(|track| {
                verified_match_score(&track, title, artist, duration_seconds, album).map(
                    |mut score| {
                        if atmos && is_spatial(&track) {
                            score += 200;
                        }
                        (score, track)
                    },
                )
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        let mut seen_ids = HashSet::new();
        scored.retain(|(_, track)| seen_ids.insert(track.id.clone()));
        if scored.is_empty() {
            continue;
        }

        // Preserve the legacy mode gate: prefer spatial masters only for an Atmos
        // request, and prefer ordinary stereo masters for every other request.
        if atmos && scored.iter().any(|(_, track)| is_spatial(track)) {
            scored.retain(|(_, track)| is_spatial(track));
        } else if !atmos && scored.iter().any(|(_, track)| !is_spatial(track)) {
            scored.retain(|(_, track)| !is_spatial(track));
        }

        // A hi-res request must prefer masters independently flagged as hi-res,
        // without disturbing the match-score order within either group.
        if matches!(quality, AddonQuality::Pcm24_192 | AddonQuality::Pcm24_96) || atmos {
            scored.sort_by_key(|(_, track)| {
                let flagged = track.audio_quality.as_deref().is_some_and(is_hi_res);
                std::cmp::Reverse(flagged)
            });
        }

        let expected_languages = language_tokens(&format!("{} {}", title, album.unwrap_or("")));
        let verified_languages: HashSet<String> = scored
            .iter()
            .flat_map(|(_, track)| {
                language_tokens(&format!(
                    "{} {}",
                    track.title,
                    track.album.as_deref().unwrap_or("")
                ))
            })
            .collect();
        if expected_languages.is_empty() && verified_languages.len() >= 2 {
            // Do not guess between same-title releases in different languages.
            continue;
        }
        return Ok(scored.into_iter().next().map(|(_, track)| track));
    }
    Ok(None)
}

fn verified_match_score(
    track: &AddonTrack,
    expected_title: &str,
    expected_artist: &str,
    expected_duration_seconds: Option<u64>,
    expected_album: Option<&str>,
) -> Option<i32> {
    let target_title = normalize_title(expected_title, expected_artist);
    let candidate_title = normalize_title(&track.title, expected_artist);
    if target_title.is_empty() || candidate_title.is_empty() {
        return None;
    }

    let target_artists = split_artists(&normalize_text(expected_artist));
    let candidate_artists = split_artists(&normalize_text(&track.artist));
    let artist_exact = !target_artists.is_empty()
        && target_artists.iter().any(|target| {
            candidate_artists.iter().any(|candidate| {
                target == candidate
                    || target.len() >= 4
                        && (target.contains(candidate) || candidate.contains(target))
            })
        });
    let distance = levenshtein(&target_title, &candidate_title);
    let exact = target_title == candidate_title;
    let max_fuzz = (target_title.chars().count() / 5).clamp(1, 2);
    let fuzzy = artist_exact && distance <= max_fuzz;
    let descriptor = artist_exact
        && target_title.chars().count() >= 4
        && (candidate_title.starts_with(&target_title)
            || target_title.starts_with(&candidate_title))
        && {
            let remainder = if candidate_title.starts_with(&target_title) {
                candidate_title[target_title.len()..].trim()
            } else {
                target_title[candidate_title.len()..].trim()
            };
            [
                "remaster",
                "remastered",
                "live",
                "acoustic",
                "deluxe",
                "bonus",
                "version",
                "edit",
            ]
            .iter()
            .any(|word| remainder == *word || remainder.starts_with(&format!("{word} ")))
        };
    if !(exact || fuzzy || descriptor) || !artist_exact {
        return None;
    }

    let expected_languages = language_tokens(&format!(
        "{} {}",
        expected_title,
        expected_album.unwrap_or("")
    ));
    let candidate_languages = language_tokens(&format!(
        "{} {}",
        track.title,
        track.album.as_deref().unwrap_or("")
    ));
    if !expected_languages.is_empty()
        && !candidate_languages.is_empty()
        && expected_languages.is_disjoint(&candidate_languages)
    {
        return None;
    }

    let variant_mismatch = identity_variant(expected_title, expected_artist)
        != identity_variant(&track.title, expected_artist);
    let mut score = 1_000 - (distance as i32 * 50);
    score += 300;
    if variant_mismatch {
        score -= 400;
    }

    if let Some(duration) = expected_duration_seconds.filter(|value| *value > 0) {
        let candidate_duration = track.duration.filter(|value| *value > 0.0)? as u64;
        let difference = duration.abs_diff(candidate_duration);
        let max_difference = if exact && !variant_mismatch { 12 } else { 8 };
        if difference > max_difference {
            return None;
        }
        score += ((max_difference - difference) * 10) as i32;
    }

    if let (Some(expected), Some(candidate)) = (
        expected_album.filter(|v| !v.trim().is_empty()),
        track.album.as_deref(),
    ) {
        let expected = normalize_title(expected, "");
        let candidate = normalize_title(candidate, "");
        if !expected.is_empty() && !candidate.is_empty() {
            if expected == candidate {
                score += 500;
            } else if expected.contains(&candidate) || candidate.contains(&expected) {
                score += 300;
            } else {
                let expected_tokens: HashSet<_> = expected
                    .split_whitespace()
                    .filter(|v| v.len() > 1)
                    .collect();
                let candidate_tokens: HashSet<_> = candidate
                    .split_whitespace()
                    .filter(|v| v.len() > 1)
                    .collect();
                let expected_numbers: HashSet<_> = expected
                    .split_whitespace()
                    .filter(|v| v.chars().all(char::is_numeric))
                    .collect();
                let candidate_numbers: HashSet<_> = candidate
                    .split_whitespace()
                    .filter(|v| v.chars().all(char::is_numeric))
                    .collect();
                let overlap = expected_tokens.intersection(&candidate_tokens).count();
                let numbers_clash = !expected_numbers.is_empty()
                    && !candidate_numbers.is_empty()
                    && expected_numbers != candidate_numbers;
                if !numbers_clash
                    && !expected_tokens.is_empty()
                    && overlap >= expected_tokens.len().min(2)
                    && overlap * 2 >= expected_tokens.len()
                {
                    score += 150;
                } else {
                    score -= 250;
                }
            }
        }
    }
    Some(score)
}

fn clean_for_search(value: &str) -> String {
    let lowered = value.to_lowercase();
    let mut output = String::with_capacity(lowered.len());
    for ch in lowered.chars() {
        if ch.is_alphanumeric() || ch.is_whitespace() {
            output.push(ch);
        } else {
            output.push(' ');
        }
    }
    output.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn normalize_text(value: &str) -> String {
    value
        .chars()
        .map(|ch| match ch {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' | 'Á' | 'À' | 'Â' | 'Ä' | 'Ã'
            | 'Å' | 'Ā' | 'Ă' | 'Ą' => 'a',
            'ç' | 'ć' | 'č' | 'Ç' | 'Ć' | 'Č' => 'c',
            'ď' | 'đ' | 'Ď' | 'Đ' => 'd',
            'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'É' | 'È' | 'Ê' | 'Ë' | 'Ē' | 'Ė' | 'Ę' => {
                'e'
            }
            'í' | 'ì' | 'î' | 'ï' | 'ī' | 'į' | 'Í' | 'Ì' | 'Î' | 'Ï' | 'Ī' | 'Į' => {
                'i'
            }
            'ñ' | 'ń' | 'ň' | 'Ñ' | 'Ń' | 'Ň' => 'n',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' | 'ő' | 'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' | 'Ø'
            | 'Ō' | 'Ő' => 'o',
            'ś' | 'š' | 'ş' | 'Ś' | 'Š' | 'Ş' => 's',
            'ť' | 'ț' | 'Ť' | 'Ț' => 't',
            'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'ų' | 'Ú' | 'Ù' | 'Û' | 'Ü' | 'Ū' | 'Ů'
            | 'Ű' | 'Ų' => 'u',
            'ý' | 'ÿ' | 'Ý' | 'Ÿ' => 'y',
            'ž' | 'ź' | 'ż' | 'Ž' | 'Ź' | 'Ż' => 'z',
            'æ' | 'Æ' => 'a',
            'ß' => 's',
            other => other.to_ascii_lowercase(),
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn normalize_title(title: &str, artist: &str) -> String {
    let mut value = normalize_text(title);
    let artist = normalize_text(artist);
    for suffix in [
        "official music video",
        "official video",
        "official audio",
        "remastered",
        "remaster",
        "acoustic version",
        "live version",
        "deluxe edition",
        "extended mix",
        "radio edit",
        "lyrics",
        "lyric video",
        "visualizer",
        "audio",
    ] {
        if let Some(index) = value.find(suffix) {
            if index > 0 {
                value.truncate(index);
            }
        }
    }
    if !artist.is_empty() && value.starts_with(&artist) {
        value = value[artist.len()..].trim().to_owned();
    }
    let mut cleaned = String::new();
    for ch in value.chars() {
        if ch.is_alphanumeric() || ch.is_whitespace() {
            cleaned.push(ch);
        } else {
            cleaned.push(' ');
        }
    }
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn split_artists(value: &str) -> Vec<String> {
    value
        .split(|ch: char| {
            ch == ',' || ch == '&' || ch == '/' || ch == ';' || ch == '+' || ch == '|' || ch == '、'
        })
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .collect()
}

fn identity_variant(title: &str, artist: &str) -> String {
    let value = normalize_title(title, artist);
    let mut tokens = value.split_whitespace().collect::<Vec<_>>();
    tokens.retain(|token| {
        ![
            "remaster",
            "remastered",
            "live",
            "acoustic",
            "edit",
            "version",
            "official",
            "video",
            "audio",
        ]
        .contains(token)
    });
    tokens.join(" ")
}

fn language_tokens(value: &str) -> HashSet<String> {
    let normalized = normalize_text(value);
    [
        "hindi",
        "tamil",
        "telugu",
        "punjabi",
        "bengali",
        "odia",
        "oriya",
        "kannada",
        "malayalam",
        "marathi",
        "gujarati",
        "urdu",
        "english",
        "japanese",
        "korean",
        "spanish",
        "french",
        "arabic",
    ]
    .iter()
    .filter(|language| normalized.split_whitespace().any(|word| word == **language))
    .map(|value| (*value).to_owned())
    .collect()
}

fn is_spatial(track: &AddonTrack) -> bool {
    track.atmos.unwrap_or(false)
        || track.audio_modes.as_ref().is_some_and(|modes| {
            modes.iter().any(|mode| {
                let mode = mode.to_ascii_lowercase();
                mode.contains("dolby")
                    || mode.contains("atmos")
                    || mode.contains("360")
                    || mode.contains("spatial")
            })
        })
}

fn is_hi_res(value: &str) -> bool {
    value.to_ascii_uppercase().contains("HI_RES") || value.to_ascii_uppercase().contains("HI-RES")
}

fn levenshtein(left: &str, right: &str) -> usize {
    let a = left.chars().collect::<Vec<_>>();
    let b = right.chars().collect::<Vec<_>>();
    let mut previous = (0..=b.len()).collect::<Vec<_>>();
    for (i, ca) in a.iter().enumerate() {
        let mut current = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            current[j + 1] = (current[j] + 1)
                .min(previous[j + 1] + 1)
                .min(previous[j] + usize::from(ca != cb));
        }
        previous = current;
    }
    previous[b.len()]
}

#[cfg(test)]
mod tests {
    use super::{normalize_text, normalize_title, verified_match_score};
    use crate::addon::AddonTrack;

    fn track(title: &str, artist: &str, duration: Option<f64>, album: Option<&str>) -> AddonTrack {
        AddonTrack {
            id: "1".into(),
            title: title.into(),
            artist: artist.into(),
            album: album.map(str::to_owned),
            duration,
            format: Some("flac".into()),
            audio_quality: Some("LOSSLESS".into()),
            atmos: Some(false),
            audio_modes: Some(vec![]),
            artwork_url: None,
        }
    }

    #[test]
    fn matches_clean_title_artist_duration_and_album() {
        let item = track(
            "Cure For Me",
            "AURORA",
            Some(202.0),
            Some("The Gods We Can Touch"),
        );
        assert!(
            verified_match_score(
                &item,
                "AURORA - Cure For Me (Official Audio)",
                "AURORA",
                Some(202),
                Some("The Gods We Can Touch")
            )
            .is_some()
        );
    }

    #[test]
    fn rejects_wrong_artist_even_when_title_matches() {
        let item = track("Cure For Me", "Another Artist", Some(202.0), None);
        assert!(verified_match_score(&item, "Cure For Me", "AURORA", Some(202), None).is_none());
    }

    #[test]
    fn rejects_wrong_duration() {
        let item = track("Cure For Me", "AURORA", Some(300.0), None);
        assert!(verified_match_score(&item, "Cure For Me", "AURORA", Some(202), None).is_none());
    }

    #[test]
    fn rejects_declared_language_mismatch() {
        let item = track("Love Song Telugu", "Artist", Some(200.0), None);
        assert!(
            verified_match_score(&item, "Love Song Hindi", "Artist", Some(200), None).is_none()
        );
    }

    #[test]
    fn normalizes_accents_and_video_noise() {
        assert_eq!(normalize_text("Beyoncé"), "beyonce");
        assert_eq!(
            normalize_title("AURORA - Cure For Me Official Audio", "AURORA"),
            "cure for me"
        );
    }
}
