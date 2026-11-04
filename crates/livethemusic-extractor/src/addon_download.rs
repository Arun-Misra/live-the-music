use crate::addon::AddonError;
use std::{
    ffi::c_void,
    fs::{self, File},
    io::Write,
    path::Path,
    ptr,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_MEDIA_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const USER_AGENT: &str = "LiveTheMusic-Desktop/0.1";

#[cfg(windows)]
pub fn download_to_file(
    url: &str,
    headers: &[(String, String)],
    output: &Path,
    generation: u64,
    current_generation: &AtomicU64,
) -> Result<u64, AddonError> {
    download_to_file_with_progress(url, headers, output, generation, current_generation, |_| {})
}

#[cfg(windows)]
pub fn download_to_file_with_progress(
    url: &str,
    headers: &[(String, String)],
    output: &Path,
    generation: u64,
    current_generation: &AtomicU64,
    mut on_progress: impl FnMut(u64),
) -> Result<u64, AddonError> {
    use windows::{
        Win32::Networking::WinHttp::{
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS,
            WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle,
            WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
            WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
            WinHttpSetTimeouts,
        },
        core::PCWSTR,
    };

    struct Handle(*mut c_void);
    impl Handle {
        fn new(raw: *mut c_void, stage: &'static str) -> Result<Self, AddonError> {
            if raw.is_null() {
                Err(AddonError::Transport(format!(
                    "{stage}: {}",
                    std::io::Error::last_os_error()
                )))
            } else {
                Ok(Self(raw))
            }
        }
    }
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                let _ = unsafe { WinHttpCloseHandle(self.0) };
            }
        }
    }
    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }
    fn ensure_current(generation: u64, current: &AtomicU64) -> Result<(), AddonError> {
        if current.load(Ordering::Acquire) == generation {
            Ok(())
        } else {
            Err(AddonError::Cancelled)
        }
    }

    ensure_current(generation, current_generation)?;
    let (origin, path) = crate::addon::split_http_url(url)?;
    let (scheme, authority) = origin.split_once("://").ok_or(AddonError::InvalidUrl)?;
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if port.parse::<u16>().is_ok() => (
            host,
            port.parse::<u16>().map_err(|_| AddonError::InvalidUrl)?,
        ),
        _ if scheme == "https" => (authority, 443),
        _ => (authority, 80),
    };
    if host.is_empty() {
        return Err(AddonError::InvalidUrl);
    }
    let agent = wide(USER_AGENT);
    let host_wide = wide(host);
    let verb = wide("GET");
    let path_wide = wide(&path);
    let session = Handle::new(
        unsafe {
            WinHttpOpen(
                PCWSTR(agent.as_ptr()),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            )
        },
        "open media session",
    )?;
    // Match the legacy OkHttp media transport: 20s connection setup and
    // 60s read timeout. Eight seconds was too aggressive for large DASH
    // segments on slower CDNs and could cancel the progressive session early.
    unsafe { WinHttpSetTimeouts(session.0, 20_000, 20_000, 20_000, 60_000) }
        .map_err(|e| AddonError::Transport(format!("configure media timeout: {e}")))?;
    let connection = Handle::new(
        unsafe { WinHttpConnect(session.0, PCWSTR(host_wide.as_ptr()), port, 0) },
        "connect media host",
    )?;
    let flags = if scheme == "https" {
        WINHTTP_FLAG_SECURE
    } else {
        WINHTTP_OPEN_REQUEST_FLAGS(0)
    };
    let request = Handle::new(
        unsafe {
            WinHttpOpenRequest(
                connection.0,
                PCWSTR(verb.as_ptr()),
                PCWSTR(path_wide.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                ptr::null(),
                flags,
            )
        },
        "open media request",
    )?;
    let mut header_text = String::from("Accept: */*\r\n");
    for (name, value) in headers {
        if name.contains(['\r', '\n', ':']) || value.contains(['\r', '\n']) {
            return Err(AddonError::InvalidUrl);
        }
        header_text.push_str(name);
        header_text.push_str(": ");
        header_text.push_str(value);
        header_text.push_str("\r\n");
    }
    let wide_headers = header_text.encode_utf16().collect::<Vec<_>>();
    ensure_current(generation, current_generation)?;
    unsafe { WinHttpSendRequest(request.0, Some(&wide_headers), None, 0, 0, 0) }
        .map_err(|e| AddonError::Transport(format!("send media request: {e}")))?;
    unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) }
        .map_err(|e| AddonError::Transport(format!("receive media response: {e}")))?;
    ensure_current(generation, current_generation)?;
    let mut status = 0_u32;
    let mut status_len = std::mem::size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast::<c_void>()),
            &mut status_len,
            ptr::null_mut(),
        )
    }
    .map_err(|e| AddonError::Transport(format!("read media HTTP status: {e}")))?;
    if !(200..300).contains(&status) {
        return Err(AddonError::HttpStatus(status));
    }

    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AddonError::Transport(format!("create media cache directory: {e}")))?;
    }
    let mut file = File::create(output)
        .map_err(|e| AddonError::Transport(format!("create media cache file: {e}")))?;
    on_progress(0);
    let result = (|| {
        let mut total = 0u64;
        loop {
            ensure_current(generation, current_generation)?;
            let mut available = 0u32;
            unsafe { WinHttpQueryDataAvailable(request.0, &mut available) }
                .map_err(|e| AddonError::Transport(format!("query media bytes: {e}")))?;
            if available == 0 {
                break;
            }
            if total.saturating_add(available as u64) > MAX_MEDIA_BYTES {
                return Err(AddonError::MediaTooLarge);
            }
            let mut chunk = vec![0u8; available as usize];
            let mut read = 0u32;
            unsafe {
                WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr().cast::<c_void>(),
                    available,
                    &mut read,
                )
            }
            .map_err(|e| AddonError::Transport(format!("read media bytes: {e}")))?;
            if read == 0 {
                break;
            }
            file.write_all(&chunk[..read as usize])
                .and_then(|_| file.flush())
                .map_err(|e| AddonError::Transport(format!("write media cache: {e}")))?;
            total = total.saturating_add(read as u64);
            on_progress(total);
        }
        file.flush()
            .map_err(|e| AddonError::Transport(format!("flush media cache: {e}")))?;
        if total == 0 {
            return Err(AddonError::InvalidResponse("empty media body"));
        }
        Ok(total)
    })();
    if result.is_err() {
        drop(file);
        let _ = fs::remove_file(output);
    }
    result
}

#[cfg(not(windows))]
pub fn download_to_file(
    _url: &str,
    _headers: &[(String, String)],
    _output: &Path,
    _generation: u64,
    _current_generation: &AtomicU64,
) -> Result<u64, AddonError> {
    Err(AddonError::Transport(
        "Media download currently targets Windows.".into(),
    ))
}

#[cfg(not(windows))]
pub fn download_to_file_with_progress(
    _url: &str,
    _headers: &[(String, String)],
    _output: &Path,
    _generation: u64,
    _current_generation: &AtomicU64,
    _on_progress: impl FnMut(u64),
) -> Result<u64, AddonError> {
    Err(AddonError::Transport(
        "Media download currently targets Windows.".into(),
    ))
}