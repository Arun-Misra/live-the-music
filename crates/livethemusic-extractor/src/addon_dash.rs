use crate::addon::{AddonError, AddonIntent, AddonStream};
use crate::addon_client::AddonClient;
use std::{
    collections::{BTreeMap, VecDeque},
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Condvar, Mutex, OnceLock,
    },
    thread::{self, JoinHandle},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAX_SEGMENTS: usize = 2_000;
const MAX_ASSEMBLED_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Fully materializes the single-audio-Representation SegmentTemplate DASH profile used
/// by the legacy resolver. The caller still plays the sealed local file through Symphonia.
pub fn materialize_dash(
    client: &AddonClient,
    stream: &AddonStream,
    intent: AddonIntent,
) -> Result<PathBuf, AddonError> {
    let mut manifest_url: Option<String> = None;
    let xml = if let Some(xml) = stream
        .manifest_xml
        .as_deref()
        .filter(|v| v.contains("<MPD"))
    {
        xml.to_owned()
    } else if let Some(xml) = stream.manifest.as_deref().filter(|v| v.contains("<MPD")) {
        xml.to_owned()
    } else if let Some(data_url) = stream
        .data_url
        .as_deref()
        .filter(|v| v.starts_with("data:application/dash+xml"))
    {
        decode_data_url(data_url)?
    } else {
        let url = stream
            .data_url
            .as_deref()
            .or(stream.url.as_deref())
            .or(stream.manifest.as_deref())
            .filter(|value| value.starts_with("http://") || value.starts_with("https://"))
            .ok_or(AddonError::InvalidResponse("DASH manifest URL"))?
            .to_owned();
        let path = client.download_media(&url, Some("mpd"), intent)?;
        manifest_url = Some(url);
        let mut xml = String::new();
        let read_result = File::open(&path).and_then(|mut file| file.read_to_string(&mut xml));
        let _ = fs::remove_file(&path);
        read_result.map_err(|e| AddonError::Transport(format!("read DASH manifest: {e}")))?;
        xml
    };

    let plan = parse_manifest(&xml)?;
    let manifest_base = manifest_url.as_deref();
    let resolved_base = match plan.base_url.as_deref() {
        Some(base) if base.starts_with("http://") || base.starts_with("https://") => {
            Some(base.to_owned())
        }
        Some(base) => Some(resolve_segment_url(manifest_base, None, base)?),
        None => None,
    };
    let segment_base = resolved_base.as_deref();
    let initialization = resolve_segment_url(
        manifest_base,
        segment_base,
        &replace_representation(&plan.initialization, plan.representation_id.as_deref()),
    )?;
    let mut urls = Vec::with_capacity(plan.segment_count);
    for index in 0..plan.segment_count {
        let number = plan.start_number.saturating_add(index as u64);
        let segment = expand_number_template(&plan.media, number);
        urls.push(resolve_segment_url(
            manifest_base,
            segment_base,
            &replace_representation(&segment, plan.representation_id.as_deref()),
        )?);
    }

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| AddonError::Transport("System clock is before UNIX epoch.".into()))?
        .as_nanos();
    let output = std::env::temp_dir()
        .join("LiveTheMusic")
        .join("addon-cache")
        .join(format!("dash-{nonce}.media"));
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AddonError::Transport(format!("create DASH cache directory: {e}")))?;
    }
    let result = (|| {
        let init_path = client.download_media(&initialization, Some("mp4"), intent)?;
        let mut total = fs::metadata(&init_path)
            .map_err(|e| AddonError::Transport(e.to_string()))?
            .len();
        if total > MAX_ASSEMBLED_BYTES {
            let _ = fs::remove_file(&init_path);
            return Err(AddonError::MediaTooLarge);
        }
        let mut output_file = File::create(&output)
            .map_err(|e| AddonError::Transport(format!("create assembled DASH file: {e}")))?;
        let mut init_file = File::open(&init_path)
            .map_err(|e| AddonError::Transport(format!("open DASH initialization segment: {e}")))?;
        std::io::copy(&mut init_file, &mut output_file).map_err(|e| {
            AddonError::Transport(format!("write DASH initialization segment: {e}"))
        })?;
        let _ = fs::remove_file(&init_path);

        for batch_start in (0..urls.len()).step_by(6) {
            let batch_end = (batch_start + 6).min(urls.len());
            let batch = &urls[batch_start..batch_end];
            let results = std::thread::scope(|scope| {
                let (sender, receiver) = std::sync::mpsc::channel();
                for (offset, url) in batch.iter().enumerate() {
                    let sender = sender.clone();
                    let url = url.clone();
                    scope.spawn(move || {
                        let result = client.download_media(&url, Some("mp4"), intent);
                        let _ = sender.send((offset, result));
                    });
                }
                drop(sender);
                receiver.into_iter().collect::<Vec<_>>()
            });
            let mut downloaded = Vec::with_capacity(results.len());
            let mut batch_error = None;
            for (offset, result) in results {
                match result {
                    Ok(path) => downloaded.push((offset, path)),
                    Err(error) => batch_error = Some(error),
                }
            }
            if let Some(error) = batch_error {
                for (_, path) in downloaded {
                    let _ = fs::remove_file(path);
                }
                return Err(error);
            }
            downloaded.sort_by_key(|(offset, _)| *offset);
            for (_, segment_path) in downloaded {
                let size = fs::metadata(&segment_path)
                    .map_err(|e| AddonError::Transport(format!("inspect DASH segment: {e}")))?
                    .len();
                if total.saturating_add(size) > MAX_ASSEMBLED_BYTES {
                    let _ = fs::remove_file(&segment_path);
                    return Err(AddonError::MediaTooLarge);
                }
                let mut segment_file = File::open(&segment_path)
                    .map_err(|e| AddonError::Transport(format!("open DASH segment: {e}")))?;
                if let Err(error) = std::io::copy(&mut segment_file, &mut output_file) {
                    let _ = fs::remove_file(&segment_path);
                    return Err(AddonError::Transport(format!(
                        "assemble DASH segment: {error}"
                    )));
                }
                total = total.saturating_add(size);
                let _ = fs::remove_file(&segment_path);
            }
        }
        output_file
            .flush()
            .map_err(|e| AddonError::Transport(format!("flush assembled DASH media: {e}")))?;
        if total == 0 {
            return Err(AddonError::InvalidResponse("empty DASH media"));
        }
        Ok(output.clone())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&output);
    }
    result
}

const MAX_PARALLEL_SEGMENTS: usize = 6;
const SEGMENT_RETRIES: usize = 3;
const PROGRESS_POLL: Duration = Duration::from_millis(16);

static ACTIVE_PROGRESSIVE_SESSION: OnceLock<Mutex<Option<ProgressiveDashSession>>> =
    OnceLock::new();

struct ProgressiveShared {
    partial: PathBuf,
    available: AtomicU64,
    ready: AtomicBool,
    finished: AtomicBool,
    cancelled: AtomicBool,
    failure: Mutex<Option<String>>,
    completion: Mutex<Option<Result<PathBuf, String>>>,
    completion_changed: Condvar,
    verification_done: AtomicBool,
    server_stopped: AtomicBool,
}

/// Cloneable completion signal for the background DASH download. It resolves only
/// after the initialization segment and every media segment have been assembled.
#[derive(Clone)]
pub struct ProgressiveCompletion {
    shared: Arc<ProgressiveShared>,
}

impl ProgressiveCompletion {
    pub fn wait(&self) -> Result<PathBuf, String> {
        let mut result = self
            .shared
            .completion
            .lock()
            .map_err(|_| "Progressive download completion state was poisoned.".to_owned())?;
        loop {
            if let Some(result) = result.as_ref() {
                return result.clone();
            }
            result =
                self.shared.completion_changed.wait(result).map_err(|_| {
                    "Progressive download completion state was poisoned.".to_owned()
                })?;
        }
    }

    /// Signals that post-download probing/cache promotion has finished reading the file.
    pub fn partial_path(&self) -> PathBuf {
        self.shared.partial.clone()
    }

    pub fn available_bytes(&self) -> u64 {
        self.shared.available.load(Ordering::Acquire)
    }

    pub fn is_finished(&self) -> bool {
        self.shared.finished.load(Ordering::Acquire)
    }

    pub fn wait_for_progress(&self, after: u64, timeout: Duration) -> u64 {
        let deadline = std::time::Instant::now() + timeout;
        let Ok(mut completion) = self.shared.completion.lock() else {
            return self.available_bytes();
        };
        while self.available_bytes() <= after && !self.is_finished() {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            match self
                .shared
                .completion_changed
                .wait_timeout(completion, remaining)
            {
                Ok((next, result)) => {
                    completion = next;
                    if result.timed_out() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        self.available_bytes()
    }

    pub fn mark_verification_done(&self) {
        self.shared.verification_done.store(true, Ordering::Release);
        self.shared.completion_changed.notify_all();
        if self.shared.cancelled.load(Ordering::Acquire)
            && self.shared.server_stopped.load(Ordering::Acquire)
        {
            let _ = fs::remove_file(&self.shared.partial);
        }
    }
}

/// Owns a growing DASH file, a loopback HTTP server, and the background downloader.
/// Playback consumes the loopback URL while the downloader writes ordered segments.
pub struct ProgressiveDashSession {
    url: String,
    shared: Arc<ProgressiveShared>,
    client: Arc<AddonClient>,
    worker: Option<JoinHandle<()>>,
    server: Option<JoinHandle<()>>,
}

impl ProgressiveDashSession {
    fn start(
        client: Arc<AddonClient>,
        stream: &AddonStream,
        intent: AddonIntent,
        cache_key: &str,
    ) -> Result<Self, AddonError> {
        let (xml, manifest_url) = load_manifest(&client, stream, intent)?;
        let plan = parse_manifest(&xml)?;
        let resolved_base = match plan.base_url.as_deref() {
            Some(base) if base.starts_with("http://") || base.starts_with("https://") => {
                Some(base.to_owned())
            }
            Some(base) => Some(resolve_segment_url(manifest_url.as_deref(), None, base)?),
            None => None,
        };
        let init_url = resolve_segment_url(
            manifest_url.as_deref(),
            resolved_base.as_deref(),
            &replace_representation(&plan.initialization, plan.representation_id.as_deref()),
        )?;
        let mut segment_urls = Vec::with_capacity(plan.segment_count);
        for index in 0..plan.segment_count {
            let number = plan.start_number.saturating_add(index as u64);
            let template = expand_number_template(&plan.media, number);
            segment_urls.push(resolve_segment_url(
                manifest_url.as_deref(),
                resolved_base.as_deref(),
                &replace_representation(&template, plan.representation_id.as_deref()),
            )?);
        }

        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| AddonError::Transport("System clock is before UNIX epoch.".into()))?
            .as_nanos();
        let directory = std::env::temp_dir()
            .join("LiveTheMusic")
            .join("addon-cache");
        fs::create_dir_all(&directory)
            .map_err(|error| AddonError::Transport(format!("create progressive cache: {error}")))?;
        let partial = directory.join(format!("progressive-{nonce}.m4a"));
        File::create(&partial)
            .map_err(|error| AddonError::Transport(format!("create progressive media: {error}")))?;

        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|error| {
            AddonError::Transport(format!("start loopback media server: {error}"))
        })?;
        listener.set_nonblocking(true).map_err(|error| {
            AddonError::Transport(format!("configure loopback media server: {error}"))
        })?;
        let port = listener
            .local_addr()
            .map_err(|error| AddonError::Transport(format!("read loopback media port: {error}")))?
            .port();
        let url = format!("http://127.0.0.1:{port}/track.m4a");

        let shared = Arc::new(ProgressiveShared {
            partial: partial.clone(),
            available: AtomicU64::new(0),
            ready: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            failure: Mutex::new(None),
            completion: Mutex::new(None),
            completion_changed: Condvar::new(),
            verification_done: AtomicBool::new(false),
            server_stopped: AtomicBool::new(false),
        });

        let server_shared = Arc::clone(&shared);
        let server = thread::Builder::new()
            .name("livethemusic-addon-loopback".into())
            .spawn(move || serve_loopback(listener, server_shared))
            .map_err(|error| {
                AddonError::Transport(format!("start loopback server thread: {error}"))
            })?;

        let worker_client = Arc::clone(&client);
        let worker_shared = Arc::clone(&shared);
        let worker = match thread::Builder::new()
            .name("livethemusic-addon-dash".into())
            .spawn(move || {
                let result = download_progressive_dash(
                    &worker_client,
                    &init_url,
                    &segment_urls,
                    intent,
                    &worker_shared,
                );
                if let Err(error) = &result {
                    if let Ok(mut failure) = worker_shared.failure.lock() {
                        *failure = Some(error.to_string());
                    }
                }
                worker_shared.finished.store(true, Ordering::Release);
                if let Ok(mut completion) = worker_shared.completion.lock() {
                    *completion = Some(
                        result
                            .map(|_| worker_shared.partial.clone())
                            .map_err(|e| e.to_string()),
                    );
                }
                worker_shared.completion_changed.notify_all();
            }) {
            Ok(worker) => worker,
            Err(error) => {
                shared.cancelled.store(true, Ordering::Release);
                let _ = server.join();
                let _ = fs::remove_file(&partial);
                return Err(AddonError::Transport(format!(
                    "start DASH download thread: {error}"
                )));
            }
        };

        let _ = cache_key; // The finished media is promoted under the cache key after probing.
        let session = Self {
            url,
            shared,
            client,
            worker: Some(worker),
            server: Some(server),
        };
        if let Err(error) = session.wait_until_ready() {
            let mut session = session;
            session.stop();
            return Err(error);
        }
        Ok(session)
    }

    fn wait_until_ready(&self) -> Result<(), AddonError> {
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        let mut completion = self.shared.completion.lock().map_err(|_| {
            AddonError::Transport("progressive completion state is unavailable".into())
        })?;
        loop {
            if self.shared.ready.load(Ordering::Acquire) {
                return Ok(());
            }
            if let Some(result) = completion.as_ref() {
                return Err(AddonError::Transport(match result {
                    Ok(_) => "progressive media completed without any bytes".to_owned(),
                    Err(message) => message.clone(),
                }));
            }
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return Err(AddonError::Transport(
                    "timed out waiting for the first progressive media bytes".into(),
                ));
            }
            let (next, timeout) = self
                .shared
                .completion_changed
                .wait_timeout(completion, remaining)
                .map_err(|_| {
                    AddonError::Transport("progressive completion state is unavailable".into())
                })?;
            completion = next;
            if timeout.timed_out() && !self.shared.ready.load(Ordering::Acquire) {
                return Err(AddonError::Transport(
                    "timed out waiting for the first progressive media bytes".into(),
                ));
            }
        }
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn completion(&self) -> ProgressiveCompletion {
        ProgressiveCompletion {
            shared: Arc::clone(&self.shared),
        }
    }

    fn stop(&mut self) {
        self.shared.cancelled.store(true, Ordering::Release);
        self.client.cancel();
        self.shared.completion_changed.notify_all();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        if let Some(server) = self.server.take() {
            let _ = server.join();
        }
        self.shared.server_stopped.store(true, Ordering::Release);
        let failed = self
            .shared
            .failure
            .lock()
            .ok()
            .is_some_and(|failure| failure.is_some());
        if !self.shared.finished.load(Ordering::Acquire)
            || failed
            || self.shared.verification_done.load(Ordering::Acquire)
        {
            let _ = fs::remove_file(&self.shared.partial);
        }
    }
}

impl Drop for ProgressiveDashSession {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Starts progressive DASH playback and replaces any older in-flight add-on stream.
fn install_progressive_session(session: ProgressiveDashSession) -> Result<String, AddonError> {
    let active = ACTIVE_PROGRESSIVE_SESSION.get_or_init(|| Mutex::new(None));
    let mut active = active
        .lock()
        .map_err(|_| AddonError::Transport("progressive session manager is unavailable".into()))?;
    if let Some(mut previous) = active.take() {
        previous.stop();
    }
    let url = session.url().to_owned();
    *active = Some(session);
    Ok(url)
}

pub fn start_progressive_dash(
    client: Arc<AddonClient>,
    stream: &AddonStream,
    intent: AddonIntent,
    cache_key: &str,
) -> Result<String, AddonError> {
    install_progressive_session(ProgressiveDashSession::start(
        client, stream, intent, cache_key,
    )?)
}

/// Proxies a direct progressive media URL through the same growing-file loopback
/// transport as DASH. Bytes are written to disk and published to playback together.
pub fn start_progressive_media(
    client: Arc<AddonClient>,
    media_url: &str,
    intent: AddonIntent,
    cache_key: &str,
    extension: &str,
) -> Result<String, AddonError> {
    let lowered = media_url.to_ascii_lowercase();
    if !media_url.starts_with("http://") && !media_url.starts_with("https://") {
        return Err(AddonError::InvalidUrl);
    }
    if lowered.contains("pranks-cdn") || lowered.contains("definatelynagato") {
        return Err(AddonError::InvalidResponse("decoy media URL"));
    }
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| AddonError::Transport("System clock is before UNIX epoch.".into()))?
        .as_nanos();
    let extension = safe_loopback_extension(extension);
    let directory = std::env::temp_dir()
        .join("LiveTheMusic")
        .join("addon-cache");
    fs::create_dir_all(&directory)
        .map_err(|error| AddonError::Transport(format!("create progressive cache: {error}")))?;
    let partial = directory.join(format!("progressive-{nonce}.{extension}"));
    File::create(&partial)
        .map_err(|error| AddonError::Transport(format!("create progressive media: {error}")))?;
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|error| AddonError::Transport(format!("start loopback media server: {error}")))?;
    listener.set_nonblocking(true).map_err(|error| {
        AddonError::Transport(format!("configure loopback media server: {error}"))
    })?;
    let port = listener
        .local_addr()
        .map_err(|error| AddonError::Transport(format!("read loopback media port: {error}")))?
        .port();
    let url = format!("http://127.0.0.1:{port}/track.{extension}");
    let shared = Arc::new(ProgressiveShared {
        partial: partial.clone(),
        available: AtomicU64::new(0),
        ready: AtomicBool::new(false),
        finished: AtomicBool::new(false),
        cancelled: AtomicBool::new(false),
        failure: Mutex::new(None),
        completion: Mutex::new(None),
        completion_changed: Condvar::new(),
        verification_done: AtomicBool::new(false),
        server_stopped: AtomicBool::new(false),
    });
    let server_shared = Arc::clone(&shared);
    let server = thread::Builder::new()
        .name("livethemusic-addon-loopback".into())
        .spawn(move || serve_loopback(listener, server_shared))
        .map_err(|error| AddonError::Transport(format!("start loopback server thread: {error}")))?;
    let worker_client = Arc::clone(&client);
    let worker_shared = Arc::clone(&shared);
    let worker_url = media_url.to_owned();
    let worker_partial = partial.clone();
    let worker = match thread::Builder::new()
        .name("livethemusic-addon-media".into())
        .spawn(move || {
            let result = worker_client
                .download_media_progressive(&worker_url, &worker_partial, intent, |bytes| {
                    worker_shared.available.store(bytes, Ordering::Release);
                    if bytes > 0 {
                        worker_shared.ready.store(true, Ordering::Release);
                    }
                    worker_shared.completion_changed.notify_all();
                })
                .map(|_| ());
            if let Err(error) = &result {
                if let Ok(mut failure) = worker_shared.failure.lock() {
                    *failure = Some(error.to_string());
                }
            }
            worker_shared.finished.store(true, Ordering::Release);
            if let Ok(mut completion) = worker_shared.completion.lock() {
                *completion = Some(
                    result
                        .map(|_| worker_shared.partial.clone())
                        .map_err(|error| error.to_string()),
                );
            }
            worker_shared.completion_changed.notify_all();
        }) {
        Ok(worker) => worker,
        Err(error) => {
            shared.cancelled.store(true, Ordering::Release);
            let _ = server.join();
            let _ = fs::remove_file(&partial);
            return Err(AddonError::Transport(format!(
                "start media download thread: {error}"
            )));
        }
    };
    let session = ProgressiveDashSession {
        url,
        shared,
        client,
        worker: Some(worker),
        server: Some(server),
    };
    if let Err(error) = session.wait_until_ready() {
        let mut session = session;
        session.stop();
        return Err(error);
    }
    let _ = cache_key;
    install_progressive_session(session)
}

pub fn active_progressive_completion() -> Option<ProgressiveCompletion> {
    ACTIVE_PROGRESSIVE_SESSION
        .get()
        .and_then(|active| active.lock().ok())
        .and_then(|active| active.as_ref().map(ProgressiveDashSession::completion))
}

pub fn stop_progressive_dash() {
    if let Some(active) = ACTIVE_PROGRESSIVE_SESSION.get() {
        if let Ok(mut active) = active.lock() {
            if let Some(mut session) = active.take() {
                session.stop();
            }
        }
    }
}

fn load_manifest(
    client: &AddonClient,
    stream: &AddonStream,
    intent: AddonIntent,
) -> Result<(String, Option<String>), AddonError> {
    if let Some(xml) = stream
        .manifest_xml
        .as_deref()
        .filter(|value| value.contains("<MPD"))
    {
        return Ok((xml.to_owned(), None));
    }
    if let Some(xml) = stream
        .manifest
        .as_deref()
        .filter(|value| value.contains("<MPD"))
    {
        return Ok((xml.to_owned(), None));
    }
    if let Some(data_url) = stream
        .data_url
        .as_deref()
        .filter(|value| value.starts_with("data:application/dash+xml"))
    {
        return Ok((decode_data_url(data_url)?, None));
    }
    if let Some(url) = stream
        .manifest
        .as_deref()
        .filter(|value| value.starts_with("data:application/dash+xml"))
    {
        return Ok((decode_data_url(url)?, None));
    }
    let url = stream
        .manifest
        .as_deref()
        .or(stream.data_url.as_deref())
        .or(stream.url.as_deref())
        .filter(|value| value.starts_with("http://") || value.starts_with("https://"))
        .ok_or(AddonError::InvalidResponse("DASH manifest URL"))?
        .to_owned();
    let path = client.download_media(&url, Some("mpd"), intent)?;
    let mut xml = String::new();
    let result = File::open(&path).and_then(|mut file| file.read_to_string(&mut xml));
    let _ = fs::remove_file(path);
    result.map_err(|error| AddonError::Transport(format!("read DASH manifest: {error}")))?;
    if !xml.contains("<MPD") {
        return Err(AddonError::InvalidResponse("DASH manifest XML"));
    }
    Ok((xml, Some(url)))
}

fn download_progressive_dash(
    client: &AddonClient,
    initialization: &str,
    segments: &[String],
    intent: AddonIntent,
    shared: &ProgressiveShared,
) -> Result<(), AddonError> {
    if shared.cancelled.load(Ordering::Acquire) {
        return Err(AddonError::Cancelled);
    }
    let init = download_segment_with_retry(client, initialization, intent, shared)?;
    append_segment(&shared.partial, &init, shared)?;
    let _ = fs::remove_file(init);
    if segments.is_empty() {
        return Err(AddonError::InvalidResponse("empty DASH segment list"));
    }

    let queue = Arc::new(Mutex::new(
        segments
            .iter()
            .cloned()
            .enumerate()
            .collect::<VecDeque<_>>(),
    ));
    let (sender, receiver) = std::sync::mpsc::channel::<(usize, Result<PathBuf, String>)>();
    let worker_count = MAX_PARALLEL_SEGMENTS.min(segments.len());
    thread::scope(|scope| {
        for _ in 0..worker_count {
            let queue = Arc::clone(&queue);
            let sender = sender.clone();
            let client = client;
            scope.spawn(move || loop {
                if shared.cancelled.load(Ordering::Acquire) {
                    break;
                }
                let task = queue.lock().ok().and_then(|mut queue| queue.pop_front());
                let Some((index, url)) = task else { break };
                let result = download_segment_with_retry(client, &url, intent, shared)
                    .map_err(|error| error.to_string());
                if sender.send((index, result)).is_err() {
                    break;
                }
            });
        }
        drop(sender);
        let mut pending = BTreeMap::<usize, PathBuf>::new();
        let mut next_append = 0usize;
        let mut received = 0usize;
        while received < segments.len() {
            if shared.cancelled.load(Ordering::Acquire) {
                return Err(AddonError::Cancelled);
            }
            let (index, result) = receiver.recv().map_err(|_| {
                AddonError::Transport("DASH segment workers stopped unexpectedly".into())
            })?;
            received += 1;
            match result {
                Ok(path) => {
                    pending.insert(index, path);
                }
                Err(message) => {
                    shared.cancelled.store(true, Ordering::Release);
                    client.cancel();
                    for (_, path) in pending {
                        let _ = fs::remove_file(path);
                    }
                    return Err(AddonError::Transport(message));
                }
            }
            while let Some(path) = pending.remove(&next_append) {
                let append_result = append_segment(&shared.partial, &path, shared);
                let _ = fs::remove_file(path);
                if let Err(error) = append_result {
                    shared.cancelled.store(true, Ordering::Release);
                    client.cancel();
                    for (_, pending_path) in pending {
                        let _ = fs::remove_file(pending_path);
                    }
                    return Err(error);
                }
                if next_append == 0 {
                    shared.ready.store(true, Ordering::Release);
                    shared.completion_changed.notify_all();
                }
                next_append += 1;
            }
        }
        Ok(())
    })
}

fn download_segment_with_retry(
    client: &AddonClient,
    url: &str,
    intent: AddonIntent,
    shared: &ProgressiveShared,
) -> Result<PathBuf, AddonError> {
    for attempt in 0..=SEGMENT_RETRIES {
        if shared.cancelled.load(Ordering::Acquire) {
            return Err(AddonError::Cancelled);
        }
        match client.download_media(url, Some("mp4"), intent) {
            Ok(path) => return Ok(path),
            Err(error) => {
                let retryable = matches!(
                    error,
                    AddonError::HttpStatus(429)
                        | AddonError::HttpStatus(500..=599)
                        | AddonError::Transport(_)
                );
                if !retryable || attempt == SEGMENT_RETRIES {
                    return Err(error);
                }
                let wait = Duration::from_millis((500u64 << attempt).min(8_000));
                let deadline = std::time::Instant::now() + wait;
                while std::time::Instant::now() < deadline {
                    if shared.cancelled.load(Ordering::Acquire) {
                        return Err(AddonError::Cancelled);
                    }
                    thread::sleep(Duration::from_millis(25));
                }
            }
        }
    }
    Err(AddonError::Transport(
        "DASH segment retry loop exhausted".into(),
    ))
}

fn append_segment(
    partial: &PathBuf,
    source: &PathBuf,
    shared: &ProgressiveShared,
) -> Result<(), AddonError> {
    let size = fs::metadata(source)
        .map_err(|error| AddonError::Transport(format!("inspect DASH segment: {error}")))?
        .len();
    let current = shared.available.load(Ordering::Acquire);
    if current.saturating_add(size) > MAX_ASSEMBLED_BYTES {
        return Err(AddonError::MediaTooLarge);
    }
    let mut input = File::open(source)
        .map_err(|error| AddonError::Transport(format!("open DASH segment: {error}")))?;
    let mut output = OpenOptions::new()
        .create(true)
        .append(true)
        .open(partial)
        .map_err(|error| AddonError::Transport(format!("append DASH media: {error}")))?;
    std::io::copy(&mut input, &mut output)
        .map_err(|error| AddonError::Transport(format!("assemble DASH segment: {error}")))?;
    output
        .flush()
        .and_then(|_| output.sync_data())
        .map_err(|error| AddonError::Transport(format!("publish DASH bytes: {error}")))?;
    shared
        .available
        .store(current.saturating_add(size), Ordering::Release);
    shared.completion_changed.notify_all();
    Ok(())
}

fn safe_loopback_extension(value: &str) -> &'static str {
    match value.trim_start_matches('.').to_ascii_lowercase().as_str() {
        "flac" => "flac",
        "mp3" | "mpeg" => "mp3",
        "ogg" | "opus" | "vorbis" => "ogg",
        "webm" => "webm",
        "aac" => "aac",
        "wav" | "pcm" => "wav",
        "m4a" | "mp4" | "alac" => "m4a",
        "eac3" | "ec-3" | "ac3" | "ac-3" => "eac3",
        _ => "m4a",
    }
}

fn loopback_diagnostic(message: &str) {
    let path = std::env::temp_dir()
        .join("LiveTheMusic")
        .join("diagnostics")
        .join("loopback.log");
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{:?} {message}", SystemTime::now());
    }
}
fn serve_loopback(listener: TcpListener, shared: Arc<ProgressiveShared>) {
    let mut handlers = Vec::new();
    while !shared.cancelled.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((stream, peer)) => {
                // The listener is nonblocking for responsive shutdown. Accepted
                // sockets must be blocking because the stream writer does not
                // implement retry handling for WSAEWOULDBLOCK.
                if let Err(error) = stream.set_nonblocking(false) {
                    loopback_diagnostic(&format!(
                        "failed to switch accepted socket to blocking mode: {error}"
                    ));
                    continue;
                }
                loopback_diagnostic(&format!("accepted peer={peer} blocking=true"));
                let shared = Arc::clone(&shared);
                handlers.push(thread::spawn(move || {
                    serve_loopback_connection(stream, &shared)
                }));
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => break,
        }
    }
    for handler in handlers {
        let _ = handler.join();
    }
}

fn serve_loopback_connection(mut stream: TcpStream, shared: &ProgressiveShared) {
    // Progressive consumers can pause briefly while the decoder probes or the output\n    // device is being initialized. A short socket timeout silently tears down the\n    // HTTP chunked response, which Symphonia correctly reports as a truncated stream.\n    // Keep a bounded timeout for shutdown safety, but tolerate normal decoder stalls.\n    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let cloned = match stream.try_clone() {
        Ok(cloned) => cloned,
        Err(_) => return,
    };
    let mut reader = BufReader::new(cloned);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() || request_line.len() > 4_096 {
        return;
    }
    let mut range_start = None;
    let mut header_bytes = request_line.len();
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(count) => header_bytes += count,
        }
        if header_bytes > 16 * 1024 {
            return;
        }
        if line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("range") {
                range_start = value
                    .trim()
                    .strip_prefix("bytes=")
                    .and_then(|value| value.split('-').next())
                    .and_then(|value| value.parse::<u64>().ok());
            }
        }
    }
    loopback_diagnostic(&format!(
        "request={} range={range_start:?}",
        request_line.trim()
    ));
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");
    if method == "HEAD" && path == "/status" {
        let failed = shared
            .failure
            .lock()
            .ok()
            .is_some_and(|failure| failure.is_some());
        let finished = shared.finished.load(Ordering::Acquire) && !failed;
        let total = shared.available.load(Ordering::Acquire);
        let ranges = if finished {
            "Accept-Ranges: bytes\r\n"
        } else {
            ""
        };
        let response = format!(
            "HTTP/1.1 200 OK\r\nX-LTM-Finished: {finished}\r\nX-LTM-Total-Bytes: {total}\r\n{ranges}Content-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let _ = stream.write_all(response.as_bytes());
        return;
    }
    if method != "GET"
        || !path
            .split('?')
            .next()
            .unwrap_or(path)
            .starts_with("/track.")
    {
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\nContent-Length: 0\r\n\r\n");
        return;
    }
    let extension = path
        .split('?')
        .next()
        .unwrap_or(path)
        .rsplit('.')
        .next()
        .unwrap_or("m4a");
    let content_type = match extension.to_ascii_lowercase().as_str() {
        "flac" => "audio/flac",
        "mp3" => "audio/mpeg",
        "ogg" | "opus" => "audio/ogg",
        "webm" => "audio/webm",
        "aac" => "audio/aac",
        "wav" => "audio/wav",
        _ => "audio/mp4",
    };
    if let Ok(failure) = shared.failure.lock() {
        if shared.finished.load(Ordering::Acquire) && failure.is_some() {
            let _ = stream.write_all(
                b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
            );
            return;
        }
    }

    let finished = shared.finished.load(Ordering::Acquire);
    let total = shared.available.load(Ordering::Acquire);
    if finished {
        if let Some(start) = range_start {
            if start >= total {
                let response = format!(
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
                );
                let _ = stream.write_all(response.as_bytes());
                return;
            }
            let length = total - start;
            let response = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Type: {content_type}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{}/{}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n",
                total.saturating_sub(1),
                total
            );
            if stream.write_all(response.as_bytes()).is_err() {
                return;
            }
            if let Ok(mut file) = File::open(&shared.partial) {
                if file.seek(SeekFrom::Start(start)).is_ok() {
                    let _ = std::io::copy(&mut file.take(length), &mut stream);
                }
            }
            return;
        }
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nAccept-Ranges: bytes\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
        );
        if stream.write_all(response.as_bytes()).is_err() {
            return;
        }
        if let Ok(mut file) = File::open(&shared.partial) {
            let _ = std::io::copy(&mut file, &mut stream);
        }
        return;
    }

    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
    );
    if stream.write_all(response.as_bytes()).is_err() {
        return;
    }
    let mut file = match File::open(&shared.partial) {
        Ok(file) => file,
        Err(_) => return,
    };
    let mut sent = 0u64;
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        if shared.cancelled.load(Ordering::Acquire) && !shared.finished.load(Ordering::Acquire) {
            // Cancellation is terminal for the producer, but an already-open
            // chunked response must still be closed with its HTTP zero chunk.
            // The legacy HttpServer closes response bodies normally on both
            // download failure and explicit session teardown. Returning here
            // would make Symphonia report a truncated progressive HTTP stream.
            thread::sleep(PROGRESS_POLL);
            continue;
        }
        let available = shared.available.load(Ordering::Acquire);
        if sent < available {
            let wanted = (available - sent).min(buffer.len() as u64) as usize;
            let read = match file.read(&mut buffer[..wanted]) {
                Ok(0) => {
                    thread::sleep(PROGRESS_POLL);
                    continue;
                }
                Ok(read) => read,
                Err(_) => return,
            };
            let header = format!("{read:X}\r\n");
            if let Err(error) = stream
                .write_all(header.as_bytes())
                .and_then(|_| stream.write_all(&buffer[..read]))
                .and_then(|_| stream.write_all(b"\r\n"))
            {
                loopback_diagnostic(&format!("chunk write failed sent={sent} available={available} finished={} cancelled={} error={error}", shared.finished.load(Ordering::Acquire), shared.cancelled.load(Ordering::Acquire)));
                return;
            }
            sent += read as u64;
            continue;
        }
        if shared.finished.load(Ordering::Acquire) {
            // Java HttpServer in the reference desktop closes the response body
            // on both success and download failure. Preserve the actual transfer
            // error separately in ProgressiveCompletion and /status; do not turn
            // a downloader error into a misleading malformed-HTTP-stream error.
            let final_result = stream.write_all(b"0\r\n\r\n");
            loopback_diagnostic(&format!(
                "final chunk sent={sent} available={available} result={final_result:?}"
            ));
            return;
        }
        thread::sleep(PROGRESS_POLL);
    }
}

struct DashPlan {
    base_url: Option<String>,
    representation_id: Option<String>,
    initialization: String,
    media: String,
    start_number: u64,
    segment_count: usize,
}

fn parse_manifest(xml: &str) -> Result<DashPlan, AddonError> {
    if !xml.contains("<MPD") {
        return Err(AddonError::InvalidResponse("DASH XML"));
    }
    let template_start = xml
        .find("<SegmentTemplate")
        .ok_or(AddonError::InvalidResponse("DASH SegmentTemplate"))?;
    let template_end = xml[template_start..]
        .find('>')
        .map(|offset| template_start + offset + 1)
        .ok_or(AddonError::InvalidResponse("DASH SegmentTemplate"))?;
    let template_tag = &xml[template_start..template_end];
    let initialization = attribute(template_tag, "initialization")
        .ok_or(AddonError::InvalidResponse("DASH initialization template"))?;
    let media = attribute(template_tag, "media")
        .ok_or(AddonError::InvalidResponse("DASH media template"))?;
    let start_number = attribute(template_tag, "startNumber")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(1);
    let representation_id = xml.find("<Representation").and_then(|start| {
        let end = xml[start..].find('>').map(|offset| start + offset + 1)?;
        attribute(&xml[start..end], "id")
    });
    let base_url = xml.find("<BaseURL>").and_then(|start| {
        let content_start = start + "<BaseURL>".len();
        let end = xml[content_start..].find("</BaseURL>")? + content_start;
        Some(decode_xml(&xml[content_start..end]))
    });
    let timeline_start = xml
        .find("<SegmentTimeline")
        .ok_or(AddonError::InvalidResponse("DASH SegmentTimeline"))?;
    let timeline_end = xml[timeline_start..]
        .find("</SegmentTimeline>")
        .map(|offset| timeline_start + offset)
        .ok_or(AddonError::InvalidResponse("DASH SegmentTimeline"))?;
    let timeline = &xml[timeline_start..timeline_end];
    let mut count = 0usize;
    let mut rest = timeline;
    while let Some(start) = rest.find("<S") {
        let tag_end = rest[start..]
            .find('>')
            .map(|offset| start + offset)
            .ok_or(AddonError::InvalidResponse("DASH timeline entry"))?;
        let tag = &rest[start..=tag_end];
        if tag.starts_with("<S ") || tag.starts_with("<S\t") || tag.starts_with("<S\n") {
            let repeat = attribute(tag, "r")
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(0);
            count = count.saturating_add(if repeat < 0 { 1 } else { repeat as usize + 1 });
            if count > MAX_SEGMENTS {
                return Err(AddonError::InvalidResponse("DASH segment count"));
            }
        }
        rest = &rest[tag_end + 1..];
    }
    if count == 0 {
        return Err(AddonError::InvalidResponse("empty DASH timeline"));
    }
    Ok(DashPlan {
        base_url,
        representation_id,
        initialization: decode_xml(&initialization),
        media: decode_xml(&media),
        start_number,
        segment_count: count,
    })
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let mut search_from = 0usize;
    while let Some(relative) = tag[search_from..].find(name) {
        let index = search_from + relative;
        let before_ok = index == 0
            || tag.as_bytes()[index - 1].is_ascii_whitespace()
            || tag.as_bytes()[index - 1] == b'<';
        let mut cursor = index + name.len();
        while cursor < tag.len() && tag.as_bytes()[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if !before_ok || cursor >= tag.len() || tag.as_bytes()[cursor] != b'=' {
            search_from = index + name.len();
            continue;
        }
        cursor += 1;
        while cursor < tag.len() && tag.as_bytes()[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= tag.len() {
            return None;
        }
        let quote = tag.as_bytes()[cursor];
        if quote != b'"' {
            return None;
        }
        let value_start = cursor + 1;
        let value_end = tag[value_start..].find(quote as char)? + value_start;
        return Some(tag[value_start..value_end].to_owned());
    }
    None
}

fn replace_representation(value: &str, id: Option<&str>) -> String {
    value.replace("$RepresentationID$", id.unwrap_or("0"))
}

fn expand_number_template(template: &str, number: u64) -> String {
    let marker = "$Number";
    let Some(start) = template.find(marker) else {
        return template.to_owned();
    };
    let mut end = start + marker.len();
    let mut width = 0usize;
    if template[end..].starts_with("%0") {
        let digits_start = end + 2;
        if let Some(digits_end_offset) = template[digits_start..].find('d') {
            let digits_end = digits_start + digits_end_offset;
            if let Ok(parsed) = template[digits_start..digits_end].parse::<usize>() {
                width = parsed.min(12);
                end = digits_end + 1;
            }
        }
    }
    if template[end..].starts_with('$') {
        end += 1;
    } else {
        return template.to_owned();
    }
    let rendered = if width == 0 {
        number.to_string()
    } else {
        format!("{number:0width$}")
    };
    format!("{}{}{}", &template[..start], rendered, &template[end..])
}

fn resolve_segment_url(
    manifest_url: Option<&str>,
    base_url: Option<&str>,
    segment: &str,
) -> Result<String, AddonError> {
    let resolved = if segment.starts_with("http://") || segment.starts_with("https://") {
        segment.to_owned()
    } else {
        let base = base_url.or(manifest_url).ok_or(AddonError::InvalidUrl)?;
        let (origin, path) = crate::addon::split_http_url(base)?;
        if segment.starts_with('/') {
            format!("{origin}{segment}")
        } else if base_url.is_some() {
            format!(
                "{}/{}",
                base.trim_end_matches('/'),
                segment.trim_start_matches('/')
            )
        } else {
            let path_without_query = path.split('?').next().unwrap_or("/");
            let directory = path_without_query
                .rsplit_once('/')
                .map(|(dir, _)| dir)
                .unwrap_or("");
            format!("{origin}{directory}/{}", segment.trim_start_matches('/'))
        }
    };
    let lowered = resolved.to_ascii_lowercase();
    if lowered.contains("pranks-cdn") || lowered.contains("definatelynagato") {
        return Err(AddonError::InvalidResponse("decoy DASH media URL"));
    }
    Ok(resolved)
}

/// Detects the codec markers used by the legacy Kotlin resolver in raw DASH XML or
/// an encoded DASH data URL. Remote manifest URLs must be fetched before inspecting XML.
pub fn manifest_has_atmos_marker(value: &str) -> bool {
    manifest_text(value).is_some_and(|xml| {
        let lower = xml.to_ascii_lowercase();
        ["ec-3", "eac3", "ec3", "atmos", "joc"]
            .iter()
            .any(|marker| lower.contains(marker))
    })
}

/// Detects the spatial-audio markers used by the legacy Kotlin resolver.
pub fn manifest_has_spatial_marker(value: &str) -> bool {
    manifest_text(value).is_some_and(|xml| {
        let lower = xml.to_ascii_lowercase();
        ["mha1", "mhm1", "mpeg-h", "360ra", "sony_360", "spatial"]
            .iter()
            .any(|marker| lower.contains(marker))
    })
}

fn manifest_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.starts_with("<") {
        Some(trimmed.to_owned())
    } else if trimmed
        .to_ascii_lowercase()
        .starts_with("data:application/dash+xml")
    {
        decode_data_url(trimmed).ok()
    } else {
        None
    }
}

/// Extracts the first DASH `codecs` attribute, including from an encoded data URL.
pub fn manifest_codec(value: &str) -> Option<String> {
    let xml = manifest_text(value)?;
    let lower = xml.to_ascii_lowercase();
    let start = lower.find("codecs=\"")? + "codecs=\"".len();
    let end = lower[start..].find('"')? + start;
    let codec = xml[start..end].trim();
    (!codec.is_empty()).then(|| codec.to_owned())
}

/// Extracts DASH audioSamplingRate in Hz, matching the Kotlin manifest helper.
pub fn manifest_sample_rate_hz(value: &str) -> Option<u32> {
    let xml = manifest_text(value)?;
    let lower = xml.to_ascii_lowercase();
    let marker = "audiosamplingrate=\"";
    let start = lower.find(marker)? + marker.len();
    let digits = lower[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>();
    digits.parse::<u32>().ok().filter(|rate| *rate > 0)
}

/// Mirrors Kotlin's isAtmosCodec plus its manifest marker checks.
pub fn manifest_is_atmos_stream(value: &str) -> bool {
    manifest_has_atmos_marker(value)
        || manifest_codec(value).is_some_and(|codec| {
            let codec = codec.trim().to_ascii_lowercase();
            codec.starts_with("ec-3") || codec.starts_with("eac3") || codec.starts_with("ac-3")
        })
}

fn decode_data_url(url: &str) -> Result<String, AddonError> {
    let (_, payload) = url
        .split_once(',')
        .ok_or(AddonError::InvalidResponse("DASH data URL"))?;
    if url[..url.find(',').unwrap_or(0)].contains(";base64") {
        decode_base64(payload).ok_or(AddonError::InvalidResponse("base64 DASH data URL"))
    } else {
        Ok(payload
            .replace("%3C", "<")
            .replace("%3c", "<")
            .replace("%3E", ">")
            .replace("%3e", ">")
            .replace("%22", "\"")
            .replace("%20", " "))
    }
}

fn decode_base64(input: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(input.len() * 3 / 4);
    let mut accumulator = 0u32;
    let mut bits = 0u8;
    for byte in input.bytes().filter(|byte| !byte.is_ascii_whitespace()) {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => return None,
        };
        accumulator = (accumulator << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((accumulator >> bits) as u8);
            accumulator &= (1u32 << bits) - 1;
        }
    }
    String::from_utf8(bytes).ok()
}

fn decode_xml(value: &str) -> String {
    // Match the legacy MediaCache decoder: decode named and decimal numeric
    // entities in one pass. A one-pass scan matters for signed CDN query
    // strings because "&amp;amp;" must become "&amp;", not "&".
    let mut output = String::with_capacity(value.len());
    let mut remaining = value;

    while let Some(start) = remaining.find('&') {
        output.push_str(&remaining[..start]);
        let entity_start = start + 1;
        let Some(relative_end) = remaining[entity_start..].find(';') else {
            output.push_str(&remaining[start..]);
            return output;
        };
        let end = entity_start + relative_end;
        let entity = &remaining[entity_start..end];
        let decoded = match entity {
            "amp" => Some("&".to_owned()),
            "lt" => Some("<".to_owned()),
            "gt" => Some(">".to_owned()),
            "quot" => Some("\"".to_owned()),
            "apos" => Some("'".to_owned()),
            numeric if numeric.starts_with('#') => numeric[1..]
                .parse::<u32>()
                .ok()
                .and_then(char::from_u32)
                .map(|character| character.to_string()),
            _ => None,
        };
        if let Some(decoded) = decoded {
            output.push_str(&decoded);
        } else {
            output.push_str(&remaining[start..=end]);
        }
        remaining = &remaining[end + 1..];
    }

    output.push_str(remaining);
    output
}
#[cfg(test)]
mod tests {
    use super::{expand_number_template, parse_manifest, serve_loopback, ProgressiveShared};
    use std::{
        fs::{self, File, OpenOptions},
        io::{BufRead, BufReader, Read, Write},
        net::{TcpListener, TcpStream},
        sync::{
            atomic::{AtomicBool, AtomicU64, Ordering},
            Arc, Condvar, Mutex,
        },
        thread,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn parses_legacy_segment_template_and_repeat_counts() {
        let xml = r#"<MPD><BaseURL>https://cdn.example/media/</BaseURL><Period><AdaptationSet><Representation id="audio" bandwidth="100000" codecs="flac"><SegmentTemplate timescale="1000" initialization="init-$RepresentationID$.m4s" media="chunk-$Number%05d$.m4s" startNumber="1"><SegmentTimeline><S d="1000" r="2"/><S d="1000"/></SegmentTimeline></SegmentTemplate></Representation></AdaptationSet></Period></MPD>"#;
        let plan = parse_manifest(xml).unwrap();
        assert_eq!(plan.segment_count, 4);
        assert_eq!(plan.initialization, "init-$RepresentationID$.m4s");
        assert_eq!(plan.media, "chunk-$Number%05d$.m4s");
    }

    #[test]
    fn resolves_relative_segments_and_rejects_decoy_hosts() {
        assert_eq!(
            super::resolve_segment_url(
                Some("https://cdn.example/audio/manifest.mpd"),
                None,
                "chunk.m4s"
            )
            .unwrap(),
            "https://cdn.example/audio/chunk.m4s"
        );
        assert_eq!(
            super::resolve_segment_url(None, Some("https://cdn.example/audio/"), "chunk.m4s")
                .unwrap(),
            "https://cdn.example/audio/chunk.m4s"
        );
        assert!(super::resolve_segment_url(
            None,
            Some("https://definatelynagato.example/audio/"),
            "chunk.m4s"
        )
        .is_err());
    }

    #[test]
    fn progressive_server_streams_ordered_bytes_then_supports_ranges() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let partial =
            std::env::temp_dir().join(format!("livethemusic-progressive-test-{nonce}.m4a"));
        File::create(&partial).unwrap();
        let shared = Arc::new(ProgressiveShared {
            partial: partial.clone(),
            available: AtomicU64::new(0),
            ready: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            failure: Mutex::new(None),
            completion: Mutex::new(None),
            completion_changed: Condvar::new(),
            verification_done: AtomicBool::new(false),
            server_stopped: AtomicBool::new(false),
        });
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server_shared = Arc::clone(&shared);
        let server = thread::spawn(move || serve_loopback(listener, server_shared));

        let mut reader = BufReader::new(TcpStream::connect(("127.0.0.1", port)).unwrap());
        write!(
            reader.get_mut(),
            "GET /track.m4a HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        reader.get_mut().flush().unwrap();
        let mut status = String::new();
        reader.read_line(&mut status).unwrap();
        assert!(status.contains("200 OK"));
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line == "\r\n" || line == "\n" {
                break;
            }
        }

        let mut output = OpenOptions::new().append(true).open(&partial).unwrap();
        output.write_all(b"hello").unwrap();
        output.flush().unwrap();
        shared.available.store(5, Ordering::Release);
        shared.completion_changed.notify_all();

        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line.trim(), "5");
        let mut first = [0u8; 5];
        reader.read_exact(&mut first).unwrap();
        assert_eq!(&first, b"hello");
        let mut ending = [0u8; 2];
        reader.read_exact(&mut ending).unwrap();
        assert_eq!(&ending, b"\r\n");

        output.write_all(b" world").unwrap();
        output.flush().unwrap();
        shared.available.store(11, Ordering::Release);
        shared.finished.store(true, Ordering::Release);
        shared.completion_changed.notify_all();

        line.clear();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line.trim(), "6");
        let mut second = [0u8; 6];
        reader.read_exact(&mut second).unwrap();
        assert_eq!(&second, b" world");
        reader.read_exact(&mut ending).unwrap();
        line.clear();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line.trim(), "0");
        line.clear();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line, "\r\n");
        drop(reader);
        drop(output);

        let mut range = BufReader::new(TcpStream::connect(("127.0.0.1", port)).unwrap());
        write!(
            range.get_mut(),
            "GET /track.m4a HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nRange: bytes=6-\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        range.get_mut().flush().unwrap();
        status.clear();
        range.read_line(&mut status).unwrap();
        assert!(status.contains("206 Partial Content"));
        loop {
            let mut line = String::new();
            range.read_line(&mut line).unwrap();
            if line == "\r\n" || line == "\n" {
                break;
            }
        }
        let mut suffix = Vec::new();
        range.read_to_end(&mut suffix).unwrap();
        assert_eq!(suffix, b"world");

        shared.cancelled.store(true, Ordering::Release);
        let _ = server.join();
        let _ = fs::remove_file(partial);
    }

    #[test]
    fn progressive_server_terminates_chunked_response_after_clean_cancellation() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let partial =
            std::env::temp_dir().join(format!("livethemusic-progressive-cancel-{nonce}.m4a"));
        let mut initial = File::create(&partial).unwrap();
        initial.write_all(b"x").unwrap();
        initial.flush().unwrap();
        let shared = Arc::new(ProgressiveShared {
            partial: partial.clone(),
            available: AtomicU64::new(1),
            ready: AtomicBool::new(true),
            finished: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            failure: Mutex::new(None),
            completion: Mutex::new(None),
            completion_changed: Condvar::new(),
            verification_done: AtomicBool::new(false),
            server_stopped: AtomicBool::new(false),
        });
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server_shared = Arc::clone(&shared);
        let server = thread::spawn(move || serve_loopback(listener, server_shared));

        let mut reader = BufReader::new(TcpStream::connect(("127.0.0.1", port)).unwrap());
        write!(
            reader.get_mut(),
            "GET /track.m4a HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        reader.get_mut().flush().unwrap();
        let mut status = String::new();
        reader.read_line(&mut status).unwrap();
        assert!(status.contains("200 OK"));
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line == "\r\n" || line == "\n" {
                break;
            }
        }

        let mut chunk_header = String::new();
        reader.read_line(&mut chunk_header).unwrap();
        assert_eq!(chunk_header.trim(), "1");
        let mut first_byte = [0u8; 1];
        reader.read_exact(&mut first_byte).unwrap();
        assert_eq!(first_byte, [b'x']);
        let mut crlf = [0u8; 2];
        reader.read_exact(&mut crlf).unwrap();
        assert_eq!(&crlf, b"\r\n");

        shared.cancelled.store(true, Ordering::Release);
        shared.finished.store(true, Ordering::Release);
        shared.completion_changed.notify_all();

        let mut terminator = String::new();
        reader.read_line(&mut terminator).unwrap();
        assert_eq!(terminator.trim(), "0");
        terminator.clear();
        reader.read_line(&mut terminator).unwrap();
        assert_eq!(terminator, "\r\n");
        drop(reader);
        server.join().unwrap();
        fs::remove_file(partial).unwrap();
    }

    #[test]
    fn progressive_server_terminates_chunked_response_after_download_failure() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let partial =
            std::env::temp_dir().join(format!("livethemusic-progressive-failure-{nonce}.m4a"));
        let mut initial = File::create(&partial).unwrap();
        initial.write_all(b"x").unwrap();
        initial.flush().unwrap();
        let shared = Arc::new(ProgressiveShared {
            partial: partial.clone(),
            available: AtomicU64::new(1),
            ready: AtomicBool::new(true),
            finished: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            failure: Mutex::new(None),
            completion: Mutex::new(None),
            completion_changed: Condvar::new(),
            verification_done: AtomicBool::new(false),
            server_stopped: AtomicBool::new(false),
        });
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server_shared = Arc::clone(&shared);
        let server = thread::spawn(move || serve_loopback(listener, server_shared));

        let mut reader = BufReader::new(TcpStream::connect(("127.0.0.1", port)).unwrap());
        write!(
            reader.get_mut(),
            "GET /track.m4a HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        reader.get_mut().flush().unwrap();
        let mut status = String::new();
        reader.read_line(&mut status).unwrap();
        assert!(status.contains("200 OK"));
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line == "\r\n" || line == "\n" {
                break;
            }
        }

        let mut chunk_header = String::new();
        reader.read_line(&mut chunk_header).unwrap();
        assert_eq!(chunk_header.trim(), "1");
        let mut first_byte = [0u8; 1];
        reader.read_exact(&mut first_byte).unwrap();
        assert_eq!(first_byte, [b'x']);
        let mut crlf = [0u8; 2];
        reader.read_exact(&mut crlf).unwrap();
        assert_eq!(&crlf, b"\r\n");

        *shared.failure.lock().unwrap() = Some("simulated segment download failure".into());
        shared.cancelled.store(true, Ordering::Release);
        shared.finished.store(true, Ordering::Release);
        shared.completion_changed.notify_all();

        let mut terminator = String::new();
        reader.read_line(&mut terminator).unwrap();
        assert_eq!(terminator.trim(), "0");
        terminator.clear();
        reader.read_line(&mut terminator).unwrap();
        assert_eq!(terminator, "\r\n");
        drop(reader);
        server.join().unwrap();
        fs::remove_file(partial).unwrap();
    }

    #[test]
    fn manifest_codec_markers_match_legacy_atmos_and_spatial_detection() {
        let atmos_xml = r#"<MPD><Representation codecs="ec-3"/></MPD>"#;
        let spatial_xml = r#"<MPD><Representation codecs="mha1.0.0"/></MPD>"#;
        assert!(super::manifest_has_atmos_marker(atmos_xml));
        assert!(!super::manifest_has_spatial_marker(atmos_xml));
        assert!(super::manifest_has_spatial_marker(spatial_xml));
        assert!(!super::manifest_has_atmos_marker(spatial_xml));
    }

    #[test]
    fn manifest_codec_and_sample_rate_match_legacy_data_url_helpers() {
        let xml = r#"<MPD><Representation codecs="ac-3" audioSamplingRate="96000"/></MPD>"#;
        let encoded = base64_encode_for_test(xml.as_bytes());
        let data_url = format!("data:application/dash+xml;base64,{encoded}");
        assert_eq!(super::manifest_codec(&data_url).as_deref(), Some("ac-3"));
        assert_eq!(super::manifest_sample_rate_hz(&data_url), Some(96_000));
        assert!(super::manifest_is_atmos_stream(&data_url));
    }

    #[test]
    fn manifest_codec_markers_decode_base64_dash_data_urls() {
        let xml = r#"<MPD><Representation codecs="ec-3"/></MPD>"#;
        let encoded = base64_encode_for_test(xml.as_bytes());
        let data_url = format!("data:application/dash+xml;base64,{encoded}");
        assert!(super::manifest_has_atmos_marker(&data_url));
        assert!(!super::manifest_has_spatial_marker(&data_url));
    }

    #[test]
    fn xml_decoder_matches_legacy_named_and_decimal_entities_in_one_pass() {
        assert_eq!(
            super::decode_xml("https://cdn.example/a?x=1&amp;y=2&amp;amp;z=3"),
            "https://cdn.example/a?x=1&y=2&amp;z=3"
        );
        assert_eq!(
            super::decode_xml("caf&#233; &#128512; &lt;audio&gt; &unknown;"),
            "café 😀 <audio> &unknown;"
        );
    }

    fn base64_encode_for_test(input: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut output = String::new();
        for chunk in input.chunks(3) {
            let a = chunk[0];
            let b = *chunk.get(1).unwrap_or(&0);
            let c = *chunk.get(2).unwrap_or(&0);
            output.push(TABLE[(a >> 2) as usize] as char);
            output.push(TABLE[(((a & 0x03) << 4) | (b >> 4)) as usize] as char);
            output.push(if chunk.len() > 1 {
                TABLE[(((b & 0x0f) << 2) | (c >> 6)) as usize] as char
            } else {
                '='
            });
            output.push(if chunk.len() > 2 {
                TABLE[(c & 0x3f) as usize] as char
            } else {
                '='
            });
        }
        output
    }

    #[test]
    fn expands_number_templates_with_padding() {
        assert_eq!(
            expand_number_template("seg-$Number%05d$.m4s", 12),
            "seg-00012.m4s"
        );
        assert_eq!(expand_number_template("seg-$Number$.m4s", 3), "seg-3.m4s");
        assert_eq!(expand_number_template("single.m4s", 3), "single.m4s");
    }
}
