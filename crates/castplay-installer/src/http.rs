//! Lightweight HTTPS client built directly on Windows WinHTTP (`winhttp.dll`)
//! so `CastPlaySetup.exe` stays compact (~2 MB) with native TLS 1.2/1.3, automatic
//! proxy detection, CDN redirect handling, streaming SHA-256, and instant cancellation.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

const USER_AGENT: &str = concat!("CastPlaySetup/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedHttpsUrl {
    pub host: String,
    pub port: u16,
    pub path_and_query: String,
}

/// Strictly parses an `https://` URL into `(host, port, path_and_query)`.
/// Rejects non-HTTPS schemes to ensure transport security for all installer downloads.
pub fn parse_https_url(url: &str) -> Result<ParsedHttpsUrl, String> {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .ok_or_else(|| format!("Only HTTPS URLs are allowed: {trimmed}"))?;
    let (authority, path_and_query) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].to_string()),
        None => (rest, "/".to_string()),
    };
    if authority.is_empty() {
        return Err("URL is missing host name".to_string());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => {
            let port = p
                .parse::<u16>()
                .map_err(|_| format!("Invalid port in URL: {p}"))?;
            (h.to_string(), port)
        }
        _ => (authority.to_string(), 443),
    };
    Ok(ParsedHttpsUrl {
        host,
        port,
        path_and_query,
    })
}

#[cfg(windows)]
struct WinHttpHandle(*mut core::ffi::c_void);

#[cfg(windows)]
impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = windows::Win32::Networking::WinHttp::WinHttpCloseHandle(self.0);
            }
            self.0 = std::ptr::null_mut();
        }
    }
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn open_https_request(
    url: &str,
    extra_headers: Option<&str>,
    receive_timeout_ms: i32,
) -> Result<(WinHttpHandle, WinHttpHandle, WinHttpHandle, u32, Option<u64>), String> {
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinHttp::{
        WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
        WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS,
        WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    let parsed = parse_https_url(url)?;
    let agent_w = to_wide_null(USER_AGENT);
    let host_w = to_wide_null(&parsed.host);
    let path_w = to_wide_null(&parsed.path_and_query);
    let method_w = to_wide_null("GET");

    unsafe {
        let session = WinHttpOpen(
            PCWSTR(agent_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("Failed to initialize Windows HTTP session".to_string());
        }
        let session = WinHttpHandle(session);

        let connect = WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), parsed.port, 0);
        if connect.is_null() {
            return Err(format!("Cannot connect to {}", parsed.host));
        }
        let connect = WinHttpHandle(connect);

        let request = WinHttpOpenRequest(
            connect.0,
            PCWSTR(method_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            return Err(format!("Failed to create HTTPS request for {}", parsed.host));
        }
        let request = WinHttpHandle(request);

        let _ = WinHttpSetTimeouts(request.0, 12_000, 15_000, 30_000, receive_timeout_ms);

        let redirect_policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
        let _ = WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&redirect_policy.to_ne_bytes()),
        );

        let headers_w: Option<Vec<u16>> = extra_headers.map(|h| h.encode_utf16().collect());
        let send_res = WinHttpSendRequest(
            request.0,
            headers_w.as_deref(),
            None,
            0,
            0,
            0,
        );
        if send_res.is_err() {
            return Err(
                "Unable to reach GitHub. Please check your internet connection.".to_string(),
            );
        }

        if WinHttpReceiveResponse(request.0, std::ptr::null_mut()).is_err() {
            return Err(
                "No response from server. Please check your internet connection.".to_string(),
            );
        }

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut u32 as *mut _),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .map_err(|_| "Failed to read HTTP status code".to_string())?;

        // Read Content-Length header if present
        let mut cl_buf = [0u16; 64];
        let mut cl_bytes = (cl_buf.len() * 2) as u32;
        let content_length = if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_CONTENT_LENGTH,
            PCWSTR::null(),
            Some(cl_buf.as_mut_ptr() as *mut _),
            &mut cl_bytes,
            std::ptr::null_mut(),
        )
        .is_ok()
        {
            let chars = (cl_bytes as usize) / 2;
            String::from_utf16_lossy(&cl_buf[..chars])
                .trim()
                .parse::<u64>()
                .ok()
        } else {
            None
        };

        Ok((session, connect, request, status_code, content_length))
    }
}

/// Performs an HTTPS GET request and returns the response body as UTF-8 text.
#[cfg(windows)]
pub fn get_text(url: &str, accept_header: Option<&str>, cancel: &AtomicBool) -> Result<String, String> {
    use windows::Win32::Networking::WinHttp::WinHttpReadData;

    if cancel.load(Ordering::Relaxed) {
        return Err("Cancelled by user.".to_string());
    }
    let header_str = accept_header.map(|a| format!("Accept: {a}\r\n"));
    let (_session, _connect, request, status, _) =
        open_https_request(url, header_str.as_deref(), 20_000)?;

    if !(200..300).contains(&status) {
        return Err(format!("Server returned HTTP {status}"));
    }

    let mut body = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled by user.".to_string());
        }
        let mut read_bytes: u32 = 0;
        let ok = unsafe {
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr() as *mut _,
                chunk.len() as u32,
                &mut read_bytes,
            )
        };
        if ok.is_err() {
            return Err("Connection interrupted while reading server response.".to_string());
        }
        if read_bytes == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read_bytes as usize]);
        if body.len() > 8 * 1024 * 1024 {
            return Err("Metadata response exceeded safety size limit.".to_string());
        }
    }

    String::from_utf8(body).map_err(|e| format!("Invalid UTF-8 response: {e}"))
}

#[cfg(not(windows))]
pub fn get_text(_url: &str, _accept_header: Option<&str>, _cancel: &AtomicBool) -> Result<String, String> {
    Err("WinHTTP client is only supported on Windows.".to_string())
}

/// Streams an HTTPS download directly to `dest_path`, computing its lowercase hex SHA-256
/// digest on the fly and reporting `(downloaded_bytes, total_bytes)` to `on_progress`.
/// Removes `dest_path` immediately if cancelled or if an error occurs.
#[cfg(windows)]
pub fn download_to_file<F>(
    url: &str,
    dest_path: &Path,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<String, String>
where
    F: FnMut(u64, Option<u64>),
{
    use windows::Win32::Networking::WinHttp::WinHttpReadData;

    if cancel.load(Ordering::Relaxed) {
        return Err("Cancelled by user.".to_string());
    }

    let (_session, _connect, request, status, total_bytes) =
        open_https_request(url, None, 60_000)?;
    if !(200..300).contains(&status) {
        return Err(format!("Download failed with HTTP {status}"));
    }

    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create target directory: {e}"))?;
    }

    let mut file = File::create(dest_path)
        .map_err(|e| format!("Failed to create temporary file: {e}"))?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut buf = [0u8; 64 * 1024];

    on_progress(0, total_bytes);

    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(file);
            let _ = fs::remove_file(dest_path);
            return Err("Installation cancelled.".to_string());
        }
        let mut read_bytes: u32 = 0;
        let ok = unsafe {
            WinHttpReadData(
                request.0,
                buf.as_mut_ptr() as *mut _,
                buf.len() as u32,
                &mut read_bytes,
            )
        };
        if ok.is_err() {
            drop(file);
            let _ = fs::remove_file(dest_path);
            return Err("Download interrupted. Please check your internet connection.".to_string());
        }
        if read_bytes == 0 {
            break;
        }
        let slice = &buf[..read_bytes as usize];
        if let Err(e) = file.write_all(slice) {
            drop(file);
            let _ = fs::remove_file(dest_path);
            return Err(format!("Disk write error: {e}"));
        }
        hasher.update(slice);
        downloaded += read_bytes as u64;
        on_progress(downloaded, total_bytes);
    }

    if let Err(e) = file.flush() {
        drop(file);
        let _ = fs::remove_file(dest_path);
        return Err(format!("Failed to finalize downloaded file: {e}"));
    }
    drop(file);

    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        hex.push_str(&format!("{b:02x}"));
    }
    Ok(hex)
}

#[cfg(not(windows))]
pub fn download_to_file<F>(
    _url: &str,
    _dest_path: &Path,
    _cancel: &AtomicBool,
    _on_progress: F,
) -> Result<String, String>
where
    F: FnMut(u64, Option<u64>),
{
    Err("WinHTTP client is only supported on Windows.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_https_urls_and_rejects_plain_http() {
        let p = parse_https_url(
            "https://api.github.com/repos/Goichi24/CastPlay/releases/latest",
        )
        .expect("should parse");
        assert_eq!(p.host, "api.github.com");
        assert_eq!(p.port, 443);
        assert_eq!(p.path_and_query, "/repos/Goichi24/CastPlay/releases/latest");

        let custom = parse_https_url("https://example.com:8443/dl?v=1").expect("custom port");
        assert_eq!(custom.host, "example.com");
        assert_eq!(custom.port, 8443);
        assert_eq!(custom.path_and_query, "/dl?v=1");

        assert!(parse_https_url("http://example.com/file.exe").is_err());
        assert!(parse_https_url("https://").is_err());
    }
}
