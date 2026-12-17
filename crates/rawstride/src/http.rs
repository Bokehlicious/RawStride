//! HTTPS GET requests over WinHTTP, used by the update check (ADR 0031 §9) and the map tile worker
//! (ADR 0028 L9). One client keeps one WinHTTP session for its life, so its connections are reused.

/// One HTTPS GET request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub host: String,
    pub path: String,
    /// Extra request headers as name and value, sent in this order.
    pub headers: Vec<(String, String)>,
    /// The largest response body accepted; a longer one is [`HttpError::TooLarge`].
    pub max_bytes: usize,
}

/// The HTTP status, the response body and the headers used for caching, read as text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpAnswer {
    pub status: u16,
    pub body: Vec<u8>,
    pub cache_control: Option<String>,
    pub expires: Option<String>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

/// Why a request gave no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpError {
    /// HTTPS requests are available only on Windows.
    Unsupported,
    /// WinHTTP failed with the given system error code.
    Network { code: u32 },
    /// The response body exceeded the size limit.
    TooLarge,
    /// The response could not be read as an answer.
    BadAnswer,
}

/// The request headers as `Name: value` lines separated by `\r\n`, without a trailing one.
pub(crate) fn header_block(headers: &[(String, String)]) -> String {
    headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}"))
        .collect::<Vec<_>>()
        .join("\r\n")
}

#[cfg(windows)]
pub(crate) use winhttp::HttpClient;

/// Off Windows no client can be made.
#[cfg(not(windows))]
#[derive(Debug)]
pub(crate) struct HttpClient;

#[cfg(not(windows))]
impl HttpClient {
    pub(crate) fn new(_user_agent: &str) -> Result<HttpClient, HttpError> {
        Err(HttpError::Unsupported)
    }

    pub(crate) fn fetch(&self, _request: &HttpRequest) -> Result<HttpAnswer, HttpError> {
        Err(HttpError::Unsupported)
    }
}

#[cfg(windows)]
mod winhttp {
    use std::ffi::{OsStr, c_void};
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{NonNull, null, null_mut};

    use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, GetLastError};
    use windows_sys::Win32::Networking::WinHttp::{
        ERROR_WINHTTP_HEADER_NOT_FOUND, INTERNET_DEFAULT_HTTPS_PORT,
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_CACHE_CONTROL,
        WINHTTP_QUERY_ETAG, WINHTTP_QUERY_EXPIRES, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_LAST_MODIFIED, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
        WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData,
        WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    };

    use super::{HttpAnswer, HttpError, HttpRequest, header_block};

    #[derive(Debug)]
    struct Handle(NonNull<c_void>);

    impl Handle {
        fn new(raw: *mut c_void) -> Result<Self, HttpError> {
            NonNull::new(raw).map(Self).ok_or_else(network_error)
        }

        fn raw(&self) -> *mut c_void {
            self.0.as_ptr()
        }
    }

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: this guard owns a live WinHTTP handle and closes it exactly once.
            unsafe { WinHttpCloseHandle(self.raw()) };
        }
    }

    fn last_error() -> u32 {
        // SAFETY: GetLastError takes no arguments and reads this thread's last error.
        unsafe { GetLastError() }
    }

    fn network_error() -> HttpError {
        HttpError::Network { code: last_error() }
    }

    fn check(result: i32) -> Result<(), HttpError> {
        if result == 0 {
            Err(network_error())
        } else {
            Ok(())
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        OsStr::new(text)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    /// One WinHTTP session with automatic proxy and ten-second timeouts.
    #[derive(Debug)]
    pub(crate) struct HttpClient {
        session: Handle,
    }

    impl HttpClient {
        pub(crate) fn new(user_agent: &str) -> Result<HttpClient, HttpError> {
            const TIMEOUT_MS: i32 = 10_000;
            let agent = wide(user_agent);
            // SAFETY: agent is NUL-terminated; automatic proxy mode accepts null proxy arguments.
            let session = Handle::new(unsafe {
                WinHttpOpen(
                    agent.as_ptr(),
                    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                    null(),
                    null(),
                    0,
                )
            })?;
            // SAFETY: session is live and all four timeouts are in milliseconds.
            check(unsafe {
                WinHttpSetTimeouts(
                    session.raw(),
                    TIMEOUT_MS,
                    TIMEOUT_MS,
                    TIMEOUT_MS,
                    TIMEOUT_MS,
                )
            })?;
            Ok(HttpClient { session })
        }

        pub(crate) fn fetch(&self, request: &HttpRequest) -> Result<HttpAnswer, HttpError> {
            let host = wide(&request.host);
            // SAFETY: session is live, host is NUL-terminated and the reserved argument is zero.
            let connection = Handle::new(unsafe {
                WinHttpConnect(
                    self.session.raw(),
                    host.as_ptr(),
                    INTERNET_DEFAULT_HTTPS_PORT,
                    0,
                )
            })?;
            let verb = wide("GET");
            let path = wide(&request.path);
            // SAFETY: connection is live, verb and path are NUL-terminated and null selects the
            // defaults for HTTP version, referrer and accepted types.
            let handle = Handle::new(unsafe {
                WinHttpOpenRequest(
                    connection.raw(),
                    verb.as_ptr(),
                    path.as_ptr(),
                    null(),
                    null(),
                    null(),
                    WINHTTP_FLAG_SECURE,
                )
            })?;
            let headers = wide(&header_block(&request.headers));
            // The helper always appends one terminator, which is not part of the header length.
            let headers_len = headers.len().saturating_sub(1);
            let headers_len = u32::try_from(headers_len).map_err(|_| HttpError::BadAnswer)?;
            let headers_ptr = if headers_len == 0 {
                null()
            } else {
                headers.as_ptr()
            };
            // SAFETY: handle is live, headers_len describes the UTF-16 headers (null when there
            // are none), and the body is empty.
            check(unsafe {
                WinHttpSendRequest(handle.raw(), headers_ptr, headers_len, null(), 0, 0, 0)
            })?;
            // SAFETY: handle is live and the reserved pointer is null.
            check(unsafe { WinHttpReceiveResponse(handle.raw(), null_mut()) })?;

            let mut status = 0u32;
            let mut status_len = 4;
            // SAFETY: numeric status mode writes a u32 to status; status_len specifies its size.
            // The standard status query needs neither a header name nor an index.
            check(unsafe {
                WinHttpQueryHeaders(
                    handle.raw(),
                    WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                    null(),
                    (&mut status as *mut u32).cast(),
                    &mut status_len,
                    null_mut(),
                )
            })?;
            let status = u16::try_from(status).map_err(|_| HttpError::BadAnswer)?;
            let cache_control = text_header(&handle, WINHTTP_QUERY_CACHE_CONTROL)?;
            let expires = text_header(&handle, WINHTTP_QUERY_EXPIRES)?;
            let etag = text_header(&handle, WINHTTP_QUERY_ETAG)?;
            let last_modified = text_header(&handle, WINHTTP_QUERY_LAST_MODIFIED)?;

            let mut body = Vec::new();
            let mut buffer = [0u8; 16 * 1024];
            let capacity = u32::try_from(buffer.len()).map_err(|_| HttpError::BadAnswer)?;
            loop {
                let mut read = 0;
                // SAFETY: handle is live, buffer has capacity writable bytes, and read is
                // writable.
                check(unsafe {
                    WinHttpReadData(
                        handle.raw(),
                        buffer.as_mut_ptr().cast(),
                        capacity,
                        &mut read,
                    )
                })?;
                if read == 0 {
                    return Ok(HttpAnswer {
                        status,
                        body,
                        cache_control,
                        expires,
                        etag,
                        last_modified,
                    });
                }
                let bytes = buffer.get(..read as usize).ok_or(HttpError::BadAnswer)?;
                let len = body
                    .len()
                    .checked_add(bytes.len())
                    .ok_or(HttpError::TooLarge)?;
                if len > request.max_bytes {
                    return Err(HttpError::TooLarge);
                }
                body.extend_from_slice(bytes);
            }
        }
    }

    /// One response header as text; `None` when the answer does not have it.
    fn text_header(handle: &Handle, query: u32) -> Result<Option<String>, HttpError> {
        let mut len = 0u32;
        // SAFETY: handle is live; a null buffer with a zero length asks only for the size in
        // bytes, written to len. The standard header query needs neither a name nor an index.
        let found = unsafe {
            WinHttpQueryHeaders(
                handle.raw(),
                query,
                null(),
                null_mut(),
                &mut len,
                null_mut(),
            )
        };
        if found != 0 {
            return Ok(Some(String::new()));
        }
        match last_error() {
            ERROR_INSUFFICIENT_BUFFER => {}
            ERROR_WINHTTP_HEADER_NOT_FOUND => return Ok(None),
            code => return Err(HttpError::Network { code }),
        }
        let mut buffer = vec![0u16; (len as usize).div_ceil(2)];
        let mut len = u32::try_from(buffer.len() * 2).map_err(|_| HttpError::BadAnswer)?;
        // SAFETY: handle is live, buffer has len writable bytes and len is writable; on success
        // WinHTTP writes the text and its length in bytes without the terminator.
        check(unsafe {
            WinHttpQueryHeaders(
                handle.raw(),
                query,
                null(),
                buffer.as_mut_ptr().cast(),
                &mut len,
                null_mut(),
            )
        })?;
        let text = buffer.get(..len as usize / 2).ok_or(HttpError::BadAnswer)?;
        Ok(Some(String::from_utf16_lossy(text)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_block_joins_two_headers_with_crlf_and_no_trailing_one() {
        let headers = [
            ("If-None-Match".to_string(), "\"abc\"".to_string()),
            (
                "If-Modified-Since".to_string(),
                "Tue, 15 Dec 2026 10:00:00 GMT".to_string(),
            ),
        ];
        assert_eq!(
            header_block(&headers),
            "If-None-Match: \"abc\"\r\nIf-Modified-Since: Tue, 15 Dec 2026 10:00:00 GMT"
        );
    }

    #[test]
    fn header_block_of_no_headers_is_empty() {
        assert_eq!(header_block(&[]), "");
    }
}
