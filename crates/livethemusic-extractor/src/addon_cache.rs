use std::{
    fs::{self, File, FileTimes, OpenOptions},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

const MAX_CACHE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MAX_CACHE_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

fn cache_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("LiveTheMusic")
        .join("addon-cache")
}

/// Stable key independent of Rust's randomized HashMap hasher.
fn key_name(key: &str) -> String {
    // Kotlin MediaCache.digest uses SHA-256 and keeps the first 40 hex chars.
    // Keep the same deterministic key derivation across both implementations.
    let digest = crate::addon::sha256(key.as_bytes());
    let hex = digest
        .iter()
        .take(20)
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    hex
}

pub fn lookup(key: &str) -> Option<PathBuf> {
    let directory = cache_dir();
    let prefix = key_name(key);
    let entries = fs::read_dir(&directory).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        if !path.is_file()
            || extension == "partial"
            || !is_allowed_cache_extension(extension)
            || path.file_stem().and_then(|value| value.to_str()) != Some(prefix.as_str())
        {
            continue;
        }
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if metadata.len() == 0 {
            let _ = fs::remove_file(&path);
            continue;
        }
        if metadata
            .modified()
            .ok()
            .and_then(|time| SystemTime::now().duration_since(time).ok())
            .is_some_and(|age| age > MAX_CACHE_AGE)
        {
            let _ = fs::remove_file(&path);
            continue;
        }
        if File::open(&path).is_err() {
            let _ = fs::remove_file(&path);
            continue;
        }
        touch(&path);
        return Some(path);
    }
    None
}

/// Copies a fully verified file into the persistent cache while leaving the source in
/// place. Progressive playback still serves its growing/finished file to the active reader.
pub fn store_verified_copy(key: &str, source: &Path, extension: &str) -> Result<PathBuf, String> {
    let directory = cache_dir();
    fs::create_dir_all(&directory).map_err(|error| format!("create add-on cache: {error}"))?;
    let extension = sanitize_extension(extension);
    let target = directory.join(format!("{}.{}", key_name(key), extension));
    if target.exists() {
        touch(&target);
        return Ok(target);
    }
    let staging = directory.join(format!("{}.partial", key_name(key)));
    if staging.exists() {
        let _ = fs::remove_file(&staging);
    }
    fs::copy(source, &staging)
        .map_err(|error| format!("copy verified media into cache: {error}"))?;
    if let Err(error) = fs::rename(&staging, &target) {
        let _ = fs::remove_file(&staging);
        return Err(format!("publish verified media cache entry: {error}"));
    }
    touch(&target);
    evict_old_entries(&directory, Some(&target));
    Ok(target)
}

/// Atomically promotes a fully downloaded and codec-verified file into the persistent cache.
pub fn store_verified(key: &str, source: &Path, extension: &str) -> Result<PathBuf, String> {
    let directory = cache_dir();
    fs::create_dir_all(&directory).map_err(|e| format!("create add-on cache: {e}"))?;
    let extension = sanitize_extension(extension);
    let target = directory.join(format!("{}.{}", key_name(key), extension));
    if target.exists() {
        let _ = fs::remove_file(source);
        touch(&target);
        return Ok(target);
    }
    let staging = directory.join(format!("{}.partial", key_name(key)));
    if staging.exists() {
        let _ = fs::remove_file(&staging);
    }
    fs::copy(source, &staging).map_err(|e| format!("copy verified media into cache: {e}"))?;
    if let Err(error) = fs::rename(&staging, &target) {
        let _ = fs::remove_file(&staging);
        return Err(format!("publish verified media cache entry: {error}"));
    }
    let _ = fs::remove_file(source);
    touch(&target);
    evict_old_entries(&directory, Some(&target));
    Ok(target)
}

fn is_allowed_cache_extension(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "flac" | "webm" | "mp3" | "opus" | "ogg" | "aac" | "m4a" | "wav" | "eac3" | "media"
    )
}

fn sanitize_extension(value: &str) -> &str {
    let lowered = value.to_ascii_lowercase();
    let normalized = lowered.strip_prefix("codec_id_").unwrap_or(&lowered);
    match normalized {
        "flac" => "flac",
        "webm" => "webm",
        "mp3" | "mpeg" => "mp3",
        "opus" => "opus",
        "ogg" | "vorbis" => "ogg",
        "aac" => "aac",
        "alac" | "m4a" | "mp4" => "m4a",
        "wav" | "pcm" => "wav",
        "eac3" | "ec-3" | "ac3" | "ac-3" => "eac3",
        _ => "media",
    }
}

fn touch(path: &Path) {
    if let Ok(file) = OpenOptions::new().write(true).open(path) {
        let _ = file.set_times(FileTimes::new().set_modified(SystemTime::now()));
    }
}

fn evict_old_entries(directory: &Path, preserve: Option<&Path>) {
    let now = SystemTime::now();
    let mut entries = fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() || path.extension().and_then(|e| e.to_str()) == Some("partial") {
                return None;
            }
            let metadata = fs::metadata(&path).ok()?;
            let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            Some((path, metadata.len(), modified))
        })
        .collect::<Vec<_>>();

    entries.retain(|(path, _, modified)| {
        let expired = now
            .duration_since(*modified)
            .is_ok_and(|age| age > MAX_CACHE_AGE);
        if expired && preserve != Some(path.as_path()) {
            let _ = fs::remove_file(path);
            false
        } else {
            true
        }
    });

    let mut total = entries.iter().map(|(_, size, _)| *size).sum::<u64>();
    if total <= MAX_CACHE_BYTES {
        return;
    }
    entries.sort_by_key(|(_, _, modified)| *modified);
    for (path, size, _) in entries {
        if total <= MAX_CACHE_BYTES {
            break;
        }
        if preserve == Some(path.as_path()) {
            continue;
        }
        if fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{key_name, sanitize_extension};

    #[test]
    fn cache_key_matches_legacy_sha256_digest() {
        let input = "addon|123|hi_res";
        let digest = crate::addon::sha256(input.as_bytes());
        let expected = digest
            .iter()
            .take(20)
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        assert_eq!(key_name(input), expected);
        assert_eq!(key_name(input).len(), 40);
        assert_eq!(key_name(input), key_name(input));
        assert_ne!(key_name(input), key_name("addon|123|lossless"));
    }

    #[test]
    fn cache_lookup_rejects_partial_and_unknown_extensions() {
        assert!(!super::is_allowed_cache_extension("partial"));
        assert!(!super::is_allowed_cache_extension("exe"));
        assert!(super::is_allowed_cache_extension("flac"));
        assert!(super::is_allowed_cache_extension("m4a"));
    }

    #[test]
    fn extension_is_allowlisted() {
        assert_eq!(sanitize_extension("FLAC"), "flac");
        assert_eq!(sanitize_extension("../../evil"), "media");
    }
}
