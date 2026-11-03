use crate::addon::{AddonError, AddonQuality, AddonTrack};
use crate::addon_client::AddonClient;
use std::collections::HashSet;

/// Reproduces the legacy resolver's query ladder and conservative metadata matching,
/// returning every verified candidate in preference order so playback can skip decoy IDs.
pub fn resolve_candidates(
    client: &AddonClient,
    title: &str,
    artist: &str,
    duration_seconds: Option<u64>,
    album: Option<&str>,
    quality: AddonQuality,
    atmos: bool,
) -> Result<Vec<AddonTrack>, AddonError> {
    if title.trim().is_empty() || artist.trim().is_empty() || quality == AddonQuality::YoutubeOnly {
        return Ok(Vec::new());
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
    // Kotlin's legacy query ladder uses exact distinctness, not case-folded
    // distinctness. Preserve that order so each intended spelling is attempted.
    let mut seen_queries = HashSet::new();
    queries.retain(|q| !q.is_empty() && seen_queries.insert(q.clone()));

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
                        if atmos && is_atmos_or_spatial(&track) {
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

        // The legacy resolver gates language ambiguity across every verified
        // candidate before it chooses Atmos/stereo or hi-res preferences.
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
        if scored.len() >= 2 && expected_languages.is_empty() && verified_languages.len() >= 2 {
            continue;
        }

        // Stable sorting preserves match-score order within each quality group.
        if matches!(quality, AddonQuality::Pcm24_192 | AddonQuality::Pcm24_96) || atmos {
            scored.sort_by_key(|(_, track)| {
                std::cmp::Reverse(track.audio_quality.as_deref().is_some_and(is_hi_res))
            });
        }

        // Keep every verified candidate. Prefer the requested mode, but do not
        // discard alternatives: playback must be able to skip dummy/decoy IDs and
        // continue to another verified match if the preferred candidate is unusable.
        scored.sort_by_key(|(_, track)| {
            std::cmp::Reverse(if atmos {
                is_atmos_or_spatial(track)
            } else {
                !is_atmos_or_spatial(track)
            })
        });
        return Ok(scored.into_iter().map(|(_, track)| track).collect());
    }
    Ok(Vec::new())
}

/// Compatibility wrapper for call sites that only need the highest-ranked match.
pub fn resolve_candidate(
    client: &AddonClient,
    title: &str,
    artist: &str,
    duration_seconds: Option<u64>,
    album: Option<&str>,
    quality: AddonQuality,
    atmos: bool,
) -> Result<Option<AddonTrack>, AddonError> {
    Ok(resolve_candidates(
        client,
        title,
        artist,
        duration_seconds,
        album,
        quality,
        atmos,
    )?
    .into_iter()
    .next())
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

    let identities = artist_identities(track);
    let target_artists = split_artists(&normalize_text(expected_artist));
    let candidate_artists = identities
        .iter()
        .flat_map(|identity| split_artists(&normalize_text(identity)))
        .collect::<Vec<_>>();
    let artist_exact = !target_artists.is_empty()
        && target_artists.iter().any(|target| {
            candidate_artists
                .iter()
                .any(|candidate| target == candidate)
        });
    let artist_verified = verified_artist_match(expected_artist, track);
    let distance = levenshtein(&target_title, &candidate_title);
    let exact = target_title == candidate_title;
    // Kotlin String.length counts UTF-16 code units; match that behavior for
    // supplementary characters rather than counting Unicode scalar values.
    let max_fuzz = (target_title.encode_utf16().count() / 5).clamp(1, 2);
    let fuzzy = artist_exact && distance <= max_fuzz;
    let descriptor = artist_exact
        && target_title.encode_utf16().count() >= 4
        && candidate_title.encode_utf16().count() >= 4
        && (candidate_title.starts_with(&target_title)
            || target_title.starts_with(&candidate_title))
        && {
            let remainder = if candidate_title.starts_with(&target_title) {
                candidate_title[target_title.len()..].trim()
            } else {
                target_title[candidate_title.len()..].trim()
            };
            ["rap", "song", "theme", "track", "audio", "music"].contains(&remainder)
        };
    if !(exact || fuzzy || descriptor) || !artist_verified {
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
    if artist_exact {
        score += 300;
    }
    if variant_mismatch {
        score -= 400;
    }

    if let Some(duration) = expected_duration_seconds.filter(|value| *value > 0) {
        let candidate_duration = track.duration.filter(|value| *value > 0.0)? as u64;
        let difference = duration.abs_diff(candidate_duration);
        let max_difference = if exact && artist_exact && !variant_mismatch {
            12
        } else if exact || artist_exact {
            8
        } else {
            5
        };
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
    let mut cleaned = value.to_owned();
    if let Some(index) = cleaned.find('|') {
        cleaned.truncate(index);
    }
    let lower = cleaned.to_lowercase();
    'feature_clause: for marker in ["featuring", "feat", "ft"] {
        let mut search_from = 0usize;
        while let Some(relative) = lower[search_from..].find(marker) {
            let index = search_from + relative;
            let after_marker = index + marker.len();
            let after_dot = if lower[after_marker..].starts_with('.') {
                after_marker + 1
            } else {
                after_marker
            };
            let has_separator = lower[after_dot..]
                .chars()
                .next()
                .is_some_and(char::is_whitespace);
            let before = &lower[..index];
            let prefix = before.trim_end();
            let cut = if has_separator && (prefix.ends_with('(') || prefix.ends_with('[')) {
                prefix.len() - 1
            } else {
                index
            };
            let has_prefix_boundary = index == 0
                || lower[..index]
                    .chars()
                    .next_back()
                    .is_some_and(|ch| ch.is_whitespace() || ch == '(' || ch == '[');
            if has_separator && has_prefix_boundary {
                cleaned.truncate(cut);
                break 'feature_clause;
            }
            search_from = after_marker;
        }
    }
    let trimmed_len = cleaned.trim_end().len();
    let lower = cleaned[..trimmed_len].to_lowercase();
    if lower.ends_with(" topic") {
        cleaned.truncate(trimmed_len - " topic".len());
    } else {
        for dash in ["-", "–", "—"] {
            let suffix = format!("{dash}topic");
            if lower.ends_with(&suffix) {
                cleaned.truncate(trimmed_len - suffix.len());
                break;
            }
        }
    }

    // Remove platform labels while preserving meaningful recording variants.
    let display_labels = [
        "official audio",
        "audio",
        "official video",
        "music video",
        "video",
        "lyrics",
        "lyric video",
        "visualizer",
        "explicit",
        "clean",
        "full song",
        "full audio",
        "4k",
        "hd",
        "mv",
    ];
    let mut result = String::with_capacity(cleaned.len());
    let mut chars = cleaned.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '(' || ch == '[' {
            let close = if ch == '(' { ')' } else { ']' };
            let mut inner = String::new();
            let mut found_close = false;
            while let Some(next) = chars.next() {
                if next == close {
                    found_close = true;
                    break;
                }
                inner.push(next);
            }
            let label = inner.to_lowercase();
            let trimmed_label = label.trim();
            let quoted_soundtrack_suffix = trimmed_label.starts_with("from ")
                && (trimmed_label.contains('"') || trimmed_label.contains('“'))
                && (trimmed_label.contains("soundtrack")
                    || trimmed_label.contains("motion picture")
                    || trimmed_label.contains("movie")
                    || trimmed_label.contains("film")
                    || trimmed_label.starts_with("from \"")
                    || trimmed_label.starts_with("from “"));
            let display_prefixes = ["", "official ", "music ", "official music "];
            let display_suffixes = [
                "audio",
                "video",
                "lyrics",
                "lyric",
                "lyric video",
                "visualizer",
                "hd",
                "4k",
                "mv",
                "full song",
                "full audio",
            ];
            let is_display = display_labels.iter().any(|v| trimmed_label == *v)
                || display_prefixes.iter().any(|prefix| {
                    display_suffixes
                        .iter()
                        .any(|suffix| trimmed_label == format!("{prefix}{suffix}"))
                })
                || trimmed_label.starts_with("prod")
                || quoted_soundtrack_suffix;
            if !is_display {
                result.push(ch);
                result.push_str(&inner);
                if found_close {
                    result.push(close);
                }
            } else {
                result.push(' ');
            }
        } else {
            result.push(ch);
        }
    }
    let trimmed_len = result.trim_end().len();
    let lower = result[..trimmed_len].to_lowercase();
    let labels = [
        "audio",
        "video",
        "visualizer",
        "mv",
        "full song",
        "full audio",
    ];
    let prefixes = ["", "official ", "music ", "official music "];
    'display_suffix: for dash in ["-", "–", "—"] {
        for prefix in prefixes {
            for label in labels {
                let spaced = format!("{dash} {prefix}{label}");
                let compact = format!("{dash}{prefix}{label}");
                let suffix = if lower.ends_with(&spaced) {
                    Some(spaced)
                } else if lower.ends_with(&compact) {
                    Some(compact)
                } else {
                    None
                };
                if let Some(suffix) = suffix {
                    result.truncate(trimmed_len - suffix.len());
                    break 'display_suffix;
                }
            }
        }
    }
    result.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn artist_identities(track: &AddonTrack) -> Vec<String> {
    // The Kotlin AddonTrack model exposes one primary artist string. Its
    // TidalCandidateItem maps that same string to performerName, albumArtistName,
    // and performers; unknown JSON fields do not participate in matching.
    if track.artist.trim().is_empty() {
        Vec::new()
    } else {
        vec![track.artist.clone()]
    }
}

fn verified_artist_match(expected: &str, track: &AddonTrack) -> bool {
    let target = normalize_text(expected);
    if target.is_empty() {
        return false;
    }
    let identities = artist_identities(track)
        .into_iter()
        .map(|value| normalize_text(&value))
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>();
    if identities.iter().any(|identity| identity == &target) {
        return true;
    }

    let noise = [
        "the",
        "and",
        "feat",
        "ft",
        "featuring",
        "with",
        "x",
        "topic",
    ];
    let tokens = |value: &str| {
        value
            .split_whitespace()
            .filter(|token| !noise.contains(token))
            .map(str::to_owned)
            .collect::<HashSet<_>>()
    };
    let target_parts = split_artists(&target);
    for part in target_parts {
        let target_tokens = tokens(&part);
        if !target_tokens.is_empty()
            && identities.iter().any(|identity| {
                let identity_tokens = tokens(identity);
                target_tokens
                    .iter()
                    .all(|token| identity_tokens.contains(token))
            })
        {
            return true;
        }
    }

    let target_tokens = tokens(&target);
    if target_tokens.is_empty() {
        return false;
    }
    let all_identity_tokens = identities
        .iter()
        .flat_map(|identity| tokens(identity).into_iter())
        .collect::<HashSet<_>>();
    target_tokens
        .iter()
        .all(|token| all_identity_tokens.contains(token))
}

fn is_hi_res(value: &str) -> bool {
    value.to_ascii_uppercase().contains("HI_RES") || value.to_ascii_uppercase().contains("HI-RES")
}

fn normalize_text(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\u{0300}'..='\u{036f}' => {}
            _ => {
                let mapped = match ch {
                    'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' | 'Á' | 'À' | 'Â' | 'Ä'
                    | 'Ã' | 'Å' | 'Ā' | 'Ă' | 'Ą' => 'a',
                    'ç' | 'ć' | 'č' | 'Ç' | 'Ć' | 'Č' => 'c',
                    'ď' | 'Ď' => 'd',
                    'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'É' | 'È' | 'Ê' | 'Ë' | 'Ē' | 'Ė'
                    | 'Ę' => 'e',
                    'í' | 'ì' | 'î' | 'ï' | 'ī' | 'į' | 'Í' | 'Ì' | 'Î' | 'Ï' | 'Ī' | 'Į' => {
                        'i'
                    }
                    'ñ' | 'ń' | 'ň' | 'Ñ' | 'Ń' | 'Ň' => 'n',
                    'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ō' | 'ő' | 'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' | 'Ō'
                    | 'Ő' => 'o',
                    'ś' | 'š' | 'ş' | 'Ś' | 'Š' | 'Ş' => 's',
                    'ť' | 'ț' | 'Ť' | 'Ț' => 't',
                    'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'ų' | 'Ú' | 'Ù' | 'Û' | 'Ü' | 'Ū'
                    | 'Ů' | 'Ű' | 'Ų' => 'u',
                    'ý' | 'ÿ' | 'Ý' | 'Ÿ' => 'y',
                    'ž' | 'ź' | 'ż' | 'Ž' | 'Ź' | 'Ż' => 'z',
                    other => other,
                };
                if mapped.is_ascii_alphanumeric() || mapped.is_whitespace() {
                    output.extend(mapped.to_lowercase());
                } else {
                    output.push(' ');
                }
            }
        }
    }
    output.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn normalize_title(title: &str, artist: &str) -> String {
    let cleaned = clean_for_search(title);
    let cleaned = strip_artist_delimiters(&cleaned, artist);
    normalize_text(&cleaned)
}

fn strip_artist_prefix_only(title: &str, artist: &str) -> String {
    let clean_artist = clean_for_search(artist);
    if clean_artist.is_empty() {
        return title.to_owned();
    }
    let artist_key = clean_artist
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    for (index, separator) in title
        .char_indices()
        .filter(|(_, ch)| matches!(ch, '-' | '–' | '—' | ':'))
    {
        let prefix = title[..index]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if prefix == artist_key {
            return title[index + separator.len_utf8()..]
                .trim_start()
                .to_owned();
        }
    }
    title.to_owned()
}

fn strip_artist_delimiters(title: &str, artist: &str) -> String {
    let clean_artist = clean_for_search(artist);
    if clean_artist.is_empty() {
        return title.to_owned();
    }
    let artist_key = clean_artist
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let same_artist = |value: &str| {
        value
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
            == artist_key
    };

    let mut value = title.to_owned();
    // Kotlin strips an artist only when a dash, en dash, em dash, or colon
    // separates it from the title. Do not strip a meaningful "Artist Song"
    // prefix merely because it begins with the artist's name.
    let prefix_separator = value
        .char_indices()
        .find(|(_, ch)| matches!(ch, '-' | '–' | '—' | ':'));
    if let Some((index, separator)) = prefix_separator {
        if same_artist(value[..index].trim()) {
            value = value[index + separator.len_utf8()..]
                .trim_start()
                .to_owned();
        }
    }

    let suffix_separator = value
        .char_indices()
        .rev()
        .find(|(_, ch)| matches!(ch, '-' | '–' | '—' | ':'));
    if let Some((index, separator)) = suffix_separator {
        if same_artist(value[index + separator.len_utf8()..].trim()) {
            value.truncate(index);
            value = value.trim_end().to_owned();
        }
    }
    value
}

fn split_artists(value: &str) -> Vec<String> {
    let normalized = value.to_lowercase();
    let mut parts = Vec::new();
    let mut segment_start = 0usize;
    let mut cursor = 0usize;

    while cursor < normalized.len() {
        let ch = normalized[cursor..]
            .chars()
            .next()
            .expect("cursor is within a valid UTF-8 string");
        if matches!(ch, '&' | ',' | '+') {
            let part = normalized[segment_start..cursor].trim();
            if !part.is_empty() {
                parts.push(part.to_owned());
            }
            cursor += ch.len_utf8();
            segment_start = cursor;
            continue;
        }

        let previous_is_word = normalized[..cursor]
            .chars()
            .next_back()
            .is_some_and(is_artist_word_char);
        if !previous_is_word {
            let mut matched_end = None;
            for marker in ["featuring", "feat", "ft", "with", "x"] {
                if !normalized[cursor..].starts_with(marker) {
                    continue;
                }
                let mut end = cursor + marker.len();
                if matches!(marker, "feat" | "ft") && normalized[end..].starts_with('.') {
                    end += 1;
                }
                let next_is_word = normalized[end..]
                    .chars()
                    .next()
                    .is_some_and(is_artist_word_char);
                if (marker == "feat" || marker == "ft")
                    && normalized[cursor..].starts_with(&format!("{marker}."))
                    || !next_is_word
                {
                    matched_end = Some(end);
                    break;
                }
            }
            if let Some(end) = matched_end {
                let part = normalized[segment_start..cursor].trim();
                if !part.is_empty() {
                    parts.push(part.to_owned());
                }
                cursor = end;
                segment_start = end;
                continue;
            }
        }
        cursor += ch.len_utf8();
    }

    let part = normalized[segment_start..].trim();
    if !part.is_empty() {
        parts.push(part.to_owned());
    }
    parts
}

fn is_artist_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn language_tokens(value: &str) -> HashSet<String> {
    const LANGUAGES: &[&str] = &[
        "telugu",
        "tamil",
        "hindi",
        "kannada",
        "malayalam",
        "punjabi",
        "marathi",
        "gujarati",
        "bengali",
        "bhojpuri",
        "odia",
        "oriya",
        "assamese",
        "urdu",
        "sanskrit",
        "english",
        "spanish",
        "french",
        "german",
        "italian",
        "portuguese",
        "japanese",
        "korean",
        "chinese",
        "arabic",
        "turkish",
    ];
    normalize_text(value)
        .split_whitespace()
        .filter(|word| LANGUAGES.contains(word))
        .map(str::to_owned)
        .collect()
}

fn identity_variant(title: &str, artist: &str) -> HashSet<&'static str> {
    // Kotlin's identityVariants strips only a literal artist prefix and does
    // not run the broader display-noise cleaner used by normalizeTitle.
    let normalized = normalize_text(&strip_artist_prefix_only(title, artist));
    let padded = format!(" {normalized} ");
    let mut variants = HashSet::new();
    let has = |phrase: &str| padded.contains(&format!(" {phrase} "));
    if has("live") {
        variants.insert("live");
    }
    if has("acoustic") {
        variants.insert("acoustic");
    }
    if has("karaoke") {
        variants.insert("karaoke");
    }
    if has("instrumental") {
        variants.insert("instrumental");
    }
    if has("tribute") {
        variants.insert("tribute");
    }
    if has("cover") {
        variants.insert("cover");
    }
    if has("remix") || has("remixed") {
        variants.insert("remix");
    }
    if has("mashup") || has("mash up") || has("mash-up") {
        variants.insert("mashup");
    }
    let words = normalized.split_whitespace().collect::<Vec<_>>();
    if words.windows(3).any(|window| {
        window[1] == "x"
            && !window[0].is_empty()
            && !window[2].is_empty()
            && window[0].chars().all(|ch| ch.is_ascii_alphanumeric())
            && window[2].chars().all(|ch| ch.is_ascii_alphanumeric())
    }) {
        variants.insert("mashup");
    }
    if has("demo") {
        variants.insert("demo");
    }
    if has("slowed") {
        variants.insert("slowed");
    }
    if has("reverb") {
        variants.insert("reverb");
    }
    if has("sped up") {
        variants.insert("sped-up");
    }
    if has("nightcore") {
        variants.insert("nightcore");
    }
    if has("radio edit") {
        variants.insert("radio-edit");
    }
    if has("extended") {
        variants.insert("extended");
    }
    variants
}

fn mode_flags(track: &AddonTrack) -> (bool, bool) {
    // Match the Kotlin resolver's AddonTrack mapping: only the atmos flag and
    // audioModes are used to classify candidate mode, not extra unknown fields.
    let mut atmos = track.atmos.unwrap_or(false);
    let mut spatial = false;
    if let Some(modes) = &track.audio_modes {
        for mode in modes {
            let mode = mode.to_ascii_uppercase();
            if mode.contains("DOLBY") || mode.contains("ATMOS") {
                atmos = true;
            }
            if mode.contains("360") || mode.contains("SPATIAL") {
                spatial = true;
            }
        }
    }
    (atmos, spatial)
}

fn is_atmos_or_spatial(track: &AddonTrack) -> bool {
    let (atmos, spatial) = mode_flags(track);
    atmos || spatial
}

fn levenshtein(left: &str, right: &str) -> usize {
    // Kotlin String indexing and length use UTF-16 code units. Match that
    // representation to preserve fuzzy scores for supplementary symbols.
    let a = left.encode_utf16().collect::<Vec<_>>();
    let b = right.encode_utf16().collect::<Vec<_>>();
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
    use super::{normalize_text, normalize_title, verified_artist_match, verified_match_score};
    use crate::addon::AddonTrack;

    fn track(title: &str, artist: &str, duration: Option<f64>, album: Option<&str>) -> AddonTrack {
        AddonTrack {
            id: "1".into(),
            title: title.into(),
            artist: artist.into(),
            performer_name: None,
            album_artist_name: None,
            performers_text: None,
            performers: None,
            album: album.map(str::to_owned),
            duration,
            format: Some("flac".into()),
            audio_quality: Some("LOSSLESS".into()),
            atmos: Some(false),
            audio_modes: Some(vec![]),
            media_metadata: None,
            media_metadata_tags: vec![],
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
    fn descriptor_match_requires_both_titles_to_be_at_least_four_utf16_units() {
        let item = track("abc", "Artist", None, None);
        assert!(verified_match_score(&item, "abc song", "Artist", None, None).is_none());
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
    fn identity_variant_flags_match_kotlin_variant_vocabulary() {
        assert!(super::identity_variant("Song Remixed", "Artist").contains("remix"));
        assert!(super::identity_variant("Song Mash-Up", "Artist").contains("mashup"));
        assert!(super::identity_variant("Song Tribute", "Artist").contains("tribute"));
        assert!(super::identity_variant("Song Reverb", "Artist").contains("reverb"));
        assert!(super::identity_variant("Song Extended Version", "Artist").contains("extended"));
        assert!(!super::identity_variant("Song Remastered", "Artist").contains("remaster"));
        assert!(!super::identity_variant("Song Piano", "Artist").contains("piano"));
    }

    #[test]
    fn exact_title_without_exact_primary_artist_uses_eight_second_duration_tolerance() {
        let item = track("Song", "Artist", Some(212.0), None);
        assert!(verified_match_score(&item, "Song", "The Artist", Some(202), None).is_none());
    }

    #[test]
    fn language_tokens_match_kotlin_supported_language_list() {
        assert!(super::language_tokens("Song Bhojpuri").contains("bhojpuri"));
        assert!(super::language_tokens("Song Turkish").contains("turkish"));
        assert!(super::language_tokens("Song Chinese").contains("chinese"));
        assert!(!super::language_tokens("Song Mandarin").contains("mandarin"));
        assert!(!super::language_tokens("Song Vietnamese").contains("vietnamese"));
    }

    #[test]
    fn rejects_declared_language_mismatch() {
        let item = track("Love Song Telugu", "Artist", Some(200.0), None);
        assert!(
            verified_match_score(&item, "Love Song Hindi", "Artist", Some(200), None).is_none()
        );
    }

    #[test]
    fn normalize_text_matches_kotlin_ascii_only_fold() {
        assert_eq!(normalize_text("Café 東京 Καλημέρα"), "cafe");
        assert_eq!(normalize_text("Straße Æther Øresund"), "stra e ther resund");
    }

    #[test]
    fn normalizes_accents_and_video_noise() {
        assert_eq!(normalize_text("Beyoncé"), "beyonce");
        assert_eq!(
            normalize_title("AURORA - Cure For Me — Official Audio", "AURORA"),
            "cure for me"
        );
    }

    #[test]
    fn strips_artist_only_when_a_legacy_separator_is_present() {
        assert_eq!(normalize_title("Artist - Song", "Artist"), "song");
        assert_eq!(normalize_title("Song — Artist", "Artist"), "song");
        assert_eq!(normalize_title("Artist: Song", "Artist"), "song");
        assert_eq!(normalize_title("Artist Song", "Artist"), "artist song");
    }

    #[test]
    fn strips_feature_clauses_with_or_without_brackets_and_spaces() {
        assert_eq!(normalize_title("Song(feat. Guest)", "Artist"), "song");
        assert_eq!(normalize_title("Song [ft Guest]", "Artist"), "song");
        assert_eq!(normalize_title("Song featuring Guest", "Artist"), "song");
        assert_eq!(
            normalize_title("Song Featuring", "Artist"),
            "song featuring"
        );
    }

    #[test]
    fn strips_kotlin_bracketed_display_noise_combinations() {
        assert_eq!(
            normalize_title("Song (Official Music Video)", "Artist"),
            "song"
        );
        assert_eq!(normalize_title("Song [Lyric]", "Artist"), "song");
        assert_eq!(normalize_title("Song (HD)", "Artist"), "song");
        assert_eq!(normalize_title("Song (Live)", "Artist"), "song live");
    }

    #[test]
    fn preserves_meaningful_title_words_and_removes_legacy_soundtrack_suffixes() {
        assert_eq!(
            super::normalize_title("Audio Drama", "Artist"),
            "audio drama"
        );
        assert_eq!(
            super::normalize_title("Song (From \"Original Film\" )", "Artist"),
            "song"
        );
        assert_eq!(
            super::normalize_title("Song (prod. by Example)", "Artist"),
            "song"
        );
    }

    #[test]
    fn strips_topic_suffixes_with_all_kotlin_dash_forms() {
        assert_eq!(normalize_title("Song-Topic", "Artist"), "song");
        assert_eq!(normalize_title("Song–Topic", "Artist"), "song");
        assert_eq!(normalize_title("Song—Topic", "Artist"), "song");
    }

    #[test]
    fn strips_topic_pipe_and_feature_display_noise() {
        assert_eq!(
            normalize_title("AURORA - Cure For Me | Topic", "AURORA"),
            "cure for me"
        );
        assert_eq!(
            normalize_title("Song feat. Guest Artist (Official Video)", "Main Artist"),
            "song"
        );
    }

    #[test]
    fn levenshtein_matches_kotlin_utf16_code_unit_counting() {
        assert_eq!(super::levenshtein("😀", ""), 2);
        assert_eq!(super::levenshtein("a😀", "a"), 2);
    }

    #[test]
    fn splits_artist_credits_like_kotlin_delimiters() {
        assert_eq!(
            super::split_artists("AURORA feat.Pomme"),
            vec!["aurora", "pomme"]
        );
        assert_eq!(
            super::split_artists("Artist x Another, Guest & Band"),
            vec!["artist", "another", "guest", "band"]
        );
        assert_eq!(
            super::split_artists("Artist / Another"),
            vec!["artist / another"]
        );
    }

    #[test]
    fn artist_prefix_similarity_does_not_count_as_verified_identity() {
        assert!(!verified_artist_match(
            "AURORA",
            &track("Song", "AUR", None, None)
        ));
        assert!(!verified_artist_match(
            "The Weeknd",
            &track("Song", "The Weekend", None, None)
        ));
        assert!(verified_artist_match(
            "AURORA feat. Pomme",
            &track("Song", "Pomme & AURORA", None, None)
        ));
        let mut album_artist = track("Song", "", None, None);
        album_artist.album_artist_name = Some("AURORA".into());
        assert!(!verified_artist_match("AURORA", &album_artist));
    }

    #[test]
    fn spatial_and_atmos_tags_are_considered_for_mode_preference() {
        let mut spatial = track("Song", "Artist", None, None);
        spatial.audio_modes = Some(vec!["Sony 360 Reality Audio".into()]);
        assert!(super::is_atmos_or_spatial(&spatial));

        let mut atmos = track("Song", "Artist", None, None);
        atmos.audio_modes = Some(vec!["DOLBY ATMOS".into()]);
        assert!(super::is_atmos_or_spatial(&atmos));

        let mut extra_fields_only = track("Song", "", None, None);
        extra_fields_only.audio_quality = Some("DOLBY ATMOS".into());
        extra_fields_only.media_metadata = Some(crate::addon::AddonMediaMetadata {
            tags: vec!["Sony 360 Reality Audio".into()],
        });
        assert!(!super::is_atmos_or_spatial(&extra_fields_only));
    }
}
