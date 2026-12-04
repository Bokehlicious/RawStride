//! Update checks against GitHub releases (ADR 0031 §9, UC1, T431).
//!
//! The check state is independent of the GUI. User-facing text comes from the shell text module.
//! Only [`check_now`] and [`start_check`] contact the network.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{SystemTime, UNIX_EPOCH};

/// The host of the GitHub release API.
pub const API_HOST: &str = "api.github.com";
/// Maximum number of bytes accepted in a response body.
pub const MAX_ANSWER_BYTES: usize = 1024 * 1024;
/// Minimum time between automatic startup checks.
pub const CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;
/// The timestamp file kept beside the application settings.
pub const LAST_CHECK_FILE: &str = "update-check.txt";

/// A release version ordered numerically by major, minor and patch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

fn parse_number(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Parses exactly three dot-separated unsigned decimal components.
pub fn parse_version(text: &str) -> Option<Version> {
    let mut parts = text.split('.');
    let version = Version {
        major: parse_number(parts.next()?)?,
        minor: parse_number(parts.next()?)?,
        patch: parse_number(parts.next()?)?,
    };
    parts.next().is_none().then_some(version)
}

/// Parses a release tag with a lowercase `v` prefix.
pub fn parse_tag(tag: &str) -> Option<Version> {
    parse_version(tag.strip_prefix('v')?)
}

/// Builds the latest-release API path from a GitHub repository address.
pub fn latest_release_path(repository: &str) -> Option<String> {
    let path = repository.strip_prefix("https://github.com/")?;
    let path = path.strip_suffix('/').unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    let valid = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };
    (valid(owner) && valid(name)).then(|| format!("/repos/{owner}/{name}/releases/latest"))
}

/// Builds a release page address from the repository and a parsed version.
pub fn release_page(repository: &str, version: Version) -> String {
    let repository = repository.strip_suffix('/').unwrap_or(repository);
    let Version {
        major,
        minor,
        patch,
    } = version;
    format!("{repository}/releases/tag/v{major}.{minor}.{patch}")
}

/// The HTTP status and raw response body.
#[derive(Debug, Clone)]
pub struct HttpAnswer {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Reads the string tag from a release response.
pub fn tag_from_answer(body: &[u8]) -> Result<String, CheckError> {
    let answer =
        serde_json::from_slice::<serde_json::Value>(body).map_err(|_| CheckError::BadAnswer)?;
    answer
        .as_object()
        .and_then(|object| object.get("tag_name"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or(CheckError::BadAnswer)
}

/// The result of comparing the running program with the latest release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    Newer {
        current: Version,
        latest: Version,
        page: String,
    },
    UpToDate {
        current: Version,
        latest: Version,
    },
}

/// Why an update check could not complete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckError {
    /// HTTPS checking is available only on Windows.
    Unsupported,
    /// The repository address could not be converted to an API path.
    BadRepository,
    /// The program version could not be parsed.
    BadProgramVersion,
    /// WinHTTP failed with the given system error code.
    Network { code: u32 },
    /// The server returned a status other than 200.
    Status(u16),
    /// The response body exceeded the size limit.
    TooLarge,
    /// The response did not contain valid release data.
    BadAnswer,
    /// The tag did not encode a version. This holds up to its first 64 characters.
    BadTag(String),
    /// The check could not start or its thread ended without sending a result.
    NoResult,
}

/// What the window opened from the Help menu displays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateWindow {
    /// The check runs; the window shows "Checking for updates…".
    Checking,
    /// The check ended with this result.
    Done(Result<CheckOutcome, CheckError>),
}

/// A newer release found by a startup check, shown in the status bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateNotice {
    /// The newer release's version.
    pub latest: Version,
    /// Its release page, made by [`release_page`].
    pub page: String,
}

/// Coordinates the background worker, the window and the startup notice.
#[derive(Debug, Default)]
pub struct UpdateChecks {
    running: Option<Receiver<Result<CheckOutcome, CheckError>>>,
    belongs_to_window: bool,
    window: Option<UpdateWindow>,
    notice: Option<UpdateNotice>,
}

impl UpdateChecks {
    /// Tracks a startup check when idle, dropping the supplied receiver if busy.
    pub fn start_at_startup(&mut self, receiver: Receiver<Result<CheckOutcome, CheckError>>) {
        if self.running.is_none() {
            self.running = Some(receiver);
            self.belongs_to_window = false;
        }
    }

    /// Opens the window once, adopting a running check or starting a new one. When `start`
    /// fails, the window shows `Done(Err(CheckError::NoResult))`.
    pub fn open_window<F>(&mut self, start: F)
    where
        F: FnOnce() -> io::Result<Receiver<Result<CheckOutcome, CheckError>>>,
    {
        if self.window.is_some() {
            return;
        }
        self.window = Some(UpdateWindow::Checking);
        self.belongs_to_window = true;
        if self.running.is_none() {
            match start() {
                Ok(receiver) => self.running = Some(receiver),
                Err(_) => self.window = Some(UpdateWindow::Done(Err(CheckError::NoResult))),
            }
        }
    }

    /// Routes a completed result and returns whether a check is still running.
    pub fn poll(&mut self) -> bool {
        let Some(receiver) = &self.running else {
            return false;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => Err(CheckError::NoResult),
        };
        self.running = None;
        if self.belongs_to_window {
            if self.window.is_some() {
                self.window = Some(UpdateWindow::Done(result));
            }
        } else if let Ok(CheckOutcome::Newer { latest, page, .. }) = result {
            self.notice = Some(UpdateNotice { latest, page });
        }
        false
    }

    /// Closes the window while leaving its running check to finish in the background.
    pub fn close_window(&mut self) {
        self.window = None;
    }

    /// Hides the startup notice.
    pub fn close_notice(&mut self) {
        self.notice = None;
    }

    /// Returns the current contents of the update window, if open.
    pub fn window(&self) -> Option<&UpdateWindow> {
        self.window.as_ref()
    }

    /// Returns the startup notice, if visible.
    pub fn notice(&self) -> Option<&UpdateNotice> {
        self.notice.as_ref()
    }
}

/// Checks for an update using the supplied fetch function.
pub fn check_with<F>(fetch: F, current: &str, repository: &str) -> Result<CheckOutcome, CheckError>
where
    F: FnOnce(&str, &str) -> Result<HttpAnswer, CheckError>,
{
    let current = parse_version(current).ok_or(CheckError::BadProgramVersion)?;
    let path = latest_release_path(repository).ok_or(CheckError::BadRepository)?;
    let answer = fetch(API_HOST, &path)?;
    if answer.status != 200 {
        return Err(CheckError::Status(answer.status));
    }
    let tag = tag_from_answer(&answer.body)?;
    let latest =
        parse_tag(&tag).ok_or_else(|| CheckError::BadTag(tag.chars().take(64).collect()))?;
    if latest > current {
        Ok(CheckOutcome::Newer {
            current,
            latest,
            page: release_page(repository, latest),
        })
    } else {
        Ok(CheckOutcome::UpToDate { current, latest })
    }
}

/// Checks synchronously using HTTPS. The WinHTTP phase timeouts are ten seconds each.
/// Use [`start_check`] on the drawing thread to avoid blocking it.
pub fn check_now() -> Result<CheckOutcome, CheckError> {
    check_with(fetch_https, crate::shell::VERSION, crate::shell::REPOSITORY)
}

/// Starts a background HTTPS check and returns its result receiver.
pub fn start_check() -> io::Result<Receiver<Result<CheckOutcome, CheckError>>> {
    start_check_with(
        fetch_https,
        crate::shell::VERSION.into(),
        crate::shell::REPOSITORY.into(),
    )
}

/// Runs a check using the supplied fetch function on a background thread.
pub fn start_check_with<F>(
    fetch: F,
    current: String,
    repository: String,
) -> io::Result<Receiver<Result<CheckOutcome, CheckError>>>
where
    F: FnOnce(&str, &str) -> Result<HttpAnswer, CheckError> + Send + 'static,
{
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name("pw-update-check".into())
        .spawn(move || {
            let _ = sender.send(check_with(fetch, &current, &repository));
        })?;
    Ok(receiver)
}

#[cfg(not(windows))]
fn fetch_https(_host: &str, _path: &str) -> Result<HttpAnswer, CheckError> {
    Err(CheckError::Unsupported)
}

#[cfg(windows)]
use winhttp::fetch_https;

#[cfg(windows)]
mod winhttp {
    use std::ffi::{OsStr, c_void};
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{NonNull, null, null_mut};

    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::Networking::WinHttp::{
        INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
        WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData,
        WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    };

    use super::{CheckError, HttpAnswer, MAX_ANSWER_BYTES};

    struct Handle(NonNull<c_void>);

    impl Handle {
        fn new(raw: *mut c_void) -> Result<Self, CheckError> {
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

    fn network_error() -> CheckError {
        // SAFETY: GetLastError takes no arguments and reads this thread's last error.
        CheckError::Network {
            code: unsafe { GetLastError() },
        }
    }

    fn check(result: i32) -> Result<(), CheckError> {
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

    pub(super) fn fetch_https(host: &str, path: &str) -> Result<HttpAnswer, CheckError> {
        const TIMEOUT_MS: i32 = 10_000;
        let agent = wide("RawStride");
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
        let host = wide(host);
        // SAFETY: session is live, host is NUL-terminated and the reserved argument is zero.
        let connection = Handle::new(unsafe {
            WinHttpConnect(session.raw(), host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0)
        })?;
        let verb = wide("GET");
        let path = wide(path);
        // SAFETY: connection is live, verb and path are NUL-terminated and null selects the
        // defaults for HTTP version, referrer and accepted types.
        let request = Handle::new(unsafe {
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
        let header = wide("Accept: application/vnd.github+json");
        // The helper always appends one terminator, which is not part of the header length.
        let header_len = u32::try_from(header.len() - 1).map_err(|_| CheckError::BadAnswer)?;
        // SAFETY: request is live, header_len describes the UTF-16 header, and the body is empty.
        check(unsafe {
            WinHttpSendRequest(request.raw(), header.as_ptr(), header_len, null(), 0, 0, 0)
        })?;
        // SAFETY: request is live and the reserved pointer is null.
        check(unsafe { WinHttpReceiveResponse(request.raw(), null_mut()) })?;

        let mut status = 0u32;
        let mut status_len = 4;
        // SAFETY: numeric status mode writes a u32 to status; status_len specifies its size.
        // The standard status query needs neither a header name nor an index.
        check(unsafe {
            WinHttpQueryHeaders(
                request.raw(),
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&mut status as *mut u32).cast(),
                &mut status_len,
                null_mut(),
            )
        })?;
        let status = u16::try_from(status).map_err(|_| CheckError::BadAnswer)?;

        let mut body = Vec::new();
        let mut buffer = [0u8; 16 * 1024];
        let capacity = u32::try_from(buffer.len()).map_err(|_| CheckError::BadAnswer)?;
        loop {
            let mut read = 0;
            // SAFETY: request is live, buffer has capacity writable bytes, and read is writable.
            check(unsafe {
                WinHttpReadData(
                    request.raw(),
                    buffer.as_mut_ptr().cast(),
                    capacity,
                    &mut read,
                )
            })?;
            if read == 0 {
                return Ok(HttpAnswer { status, body });
            }
            let bytes = buffer.get(..read as usize).ok_or(CheckError::BadAnswer)?;
            let len = body
                .len()
                .checked_add(bytes.len())
                .ok_or(CheckError::TooLarge)?;
            if len > MAX_ANSWER_BYTES {
                return Err(CheckError::TooLarge);
            }
            body.extend_from_slice(bytes);
        }
    }
}

/// Determines whether a startup check is due. UC2 saves `now` with [`save_last_check`] before
/// calling [`start_check`] when the setting is on and this returns true for the timestamp loaded
/// by [`load_last_check`]. Failed checks count. Menu checks leave the timestamp file alone.
pub fn startup_check_due(last: Option<u64>, now: u64) -> bool {
    last.is_none_or(|last| now < last || now - last >= CHECK_INTERVAL_SECS)
}

/// Returns the time of a due, enabled startup check. Save it with [`save_last_check`] before
/// calling [`start_check`], since a failed check counts too.
pub fn startup_check_time(setting: bool, last: Option<u64>, now: Option<u64>) -> Option<u64> {
    now.filter(|&now| setting && startup_check_due(last, now))
}

/// Opens the page built by [`release_page`] in the default browser.
#[cfg(windows)]
pub fn open_release_page(page: &str) -> Result<(), String> {
    let explorer = match std::env::var_os("SystemRoot") {
        Some(root) => Path::new(&root).join("explorer.exe"),
        None => PathBuf::from("explorer.exe"),
    };
    std::process::Command::new(explorer)
        .arg(page)
        .spawn()
        .map(|_child| ())
        .map_err(|error| error.to_string())
}

/// Returns the reason opening a release page is unavailable on this platform.
#[cfg(not(windows))]
pub fn open_release_page(_page: &str) -> Result<(), String> {
    use crate::shell_text::{UpdateText, update_text};

    Err(update_text(UpdateText::OpenUnsupported))
}

/// Returns the current Unix time in seconds, or `None` before the Unix epoch.
pub fn unix_now() -> Option<u64> {
    Some(SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs())
}

/// Locates the timestamp file in RawStride's local settings folder.
pub fn last_check_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|data| !data.is_empty())
        .map(|data| PathBuf::from(data).join("RawStride").join(LAST_CHECK_FILE))
}

/// Saves the timestamp through a synced temporary file beside the destination.
pub fn save_last_check(path: &Path, secs: u64) -> io::Result<()> {
    let file_name = path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "timestamp path has no file name",
        )
    })?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut temp_name = file_name.to_os_string();
    temp_name.push(".tmp");
    let temp = path.with_file_name(temp_name);
    let written = (|| {
        let mut file = File::create(&temp)?;
        writeln!(file, "# RawStride\nlast_check = {secs}")?;
        file.sync_all()
    })()
    .and_then(|()| fs::rename(&temp, path));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

/// Loads the previous startup check time from a valid timestamp file.
pub fn load_last_check(path: &Path) -> Option<u64> {
    let text = fs::read_to_string(path).ok()?;
    let mut last = None;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once('=')?;
        if key.trim() != "last_check" || last.is_some() {
            return None;
        }
        last = Some(parse_number(value.trim())?);
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const REPOSITORY: &str = "https://github.com/Owner/Repo";
    const CURRENT: &str = "0.9.0";
    const RELEASE_PAGE: &str = "https://github.com/Owner/Repo/releases/tag/v0.10.0";
    const RELEASE: &[u8] = br#"{
        "tag_name": "v0.10.0", "html_url": "https://other.example.com/x",
        "draft": false, "prerelease": false, "body": "Release notes", "assets": []
    }"#;

    fn version(major: u64, minor: u64, patch: u64) -> Version {
        Version {
            major,
            minor,
            patch,
        }
    }

    #[test]
    fn startup_check_time_requires_opt_in_a_clock_and_a_due_check() {
        let last = 100;
        assert_eq!(startup_check_time(false, None, Some(last)), None);
        assert_eq!(startup_check_time(true, None, Some(last)), Some(last));
        assert_eq!(
            startup_check_time(true, Some(last), Some(last + 86_399)),
            None
        );
        assert_eq!(
            startup_check_time(true, Some(last), Some(last + 86_400)),
            Some(last + 86_400)
        );
        assert_eq!(startup_check_time(true, None, None), None);
    }

    #[test]
    fn startup_check_reports_a_newer_release_as_a_dismissible_notice() {
        let mut checks = UpdateChecks::default();
        let (sender, receiver) = mpsc::channel();
        checks.start_at_startup(receiver);
        assert!(checks.poll());
        sender.send(Ok(newer())).unwrap();
        assert!(!checks.poll());
        assert_eq!(checks.window(), None);
        assert_eq!(
            checks.notice(),
            Some(&UpdateNotice {
                latest: version(0, 10, 0),
                page: RELEASE_PAGE.to_owned(),
            })
        );
        checks.close_notice();
        assert_eq!(checks.notice(), None);
    }

    #[test]
    fn startup_check_is_quiet_when_up_to_date_or_failed() {
        for result in [
            Ok(CheckOutcome::UpToDate {
                current: version(0, 9, 0),
                latest: version(0, 9, 0),
            }),
            Err(CheckError::Network { code: 12007 }),
        ] {
            let mut checks = UpdateChecks::default();
            let (sender, receiver) = mpsc::channel();
            checks.start_at_startup(receiver);
            sender.send(result).unwrap();
            assert!(!checks.poll());
            assert_eq!(checks.window(), None);
            assert_eq!(checks.notice(), None);
        }
    }

    #[test]
    fn opening_the_window_starts_one_check_and_shows_its_result() {
        let mut checks = UpdateChecks::default();
        let (sender, receiver) = mpsc::channel();
        let mut starts = 0;
        checks.open_window(|| {
            starts += 1;
            Ok(receiver)
        });
        assert_eq!(starts, 1);
        assert_eq!(checks.window(), Some(&UpdateWindow::Checking));
        sender.send(Ok(newer())).unwrap();
        assert!(!checks.poll());
        let done = UpdateWindow::Done(Ok(newer()));
        assert_eq!(checks.window(), Some(&done));
        assert_eq!(checks.notice(), None);

        checks.open_window(|| {
            starts += 1;
            Ok(mpsc::channel().1)
        });
        assert_eq!(starts, 1);
        assert_eq!(checks.window(), Some(&done));
    }

    #[test]
    fn the_window_can_take_over_a_running_startup_check() {
        let mut checks = UpdateChecks::default();
        let (sender, receiver) = mpsc::channel();
        checks.start_at_startup(receiver);
        let mut called = false;
        checks.open_window(|| {
            called = true;
            Ok(mpsc::channel().1)
        });
        assert!(!called);
        assert_eq!(checks.window(), Some(&UpdateWindow::Checking));
        sender.send(Ok(newer())).unwrap();
        assert!(!checks.poll());
        assert_eq!(checks.window(), Some(&UpdateWindow::Done(Ok(newer()))));
        assert_eq!(checks.notice(), None);
    }

    #[test]
    fn closing_the_window_discards_its_result_and_can_be_opened_again() {
        for startup in [false, true] {
            let mut checks = UpdateChecks::default();
            let (sender, receiver) = mpsc::channel();
            if startup {
                checks.start_at_startup(receiver);
                checks.open_window(|| panic!("startup check is already running"));
            } else {
                checks.open_window(|| Ok(receiver));
            }
            checks.close_window();
            assert!(checks.poll());
            sender.send(Ok(newer())).unwrap();
            assert!(!checks.poll());
            assert_eq!(checks.window(), None);
            assert_eq!(checks.notice(), None);

            let mut called = false;
            checks.open_window(|| {
                called = true;
                Ok(mpsc::channel().1)
            });
            assert!(called);
            assert_eq!(checks.window(), Some(&UpdateWindow::Checking));
        }
    }

    #[test]
    fn the_window_shows_a_failure_to_start() {
        let mut checks = UpdateChecks::default();
        checks.open_window(|| Err(io::Error::other("could not start")));
        assert_eq!(
            checks.window(),
            Some(&UpdateWindow::Done(Err(CheckError::NoResult)))
        );
        assert!(!checks.poll());
        assert_eq!(checks.notice(), None);
    }

    #[test]
    fn a_disconnected_worker_is_reported_only_in_its_open_window() {
        let mut checks = UpdateChecks::default();
        let (sender, receiver) = mpsc::channel();
        checks.start_at_startup(receiver);
        drop(sender);
        assert!(!checks.poll());
        assert_eq!(checks.window(), None);
        assert_eq!(checks.notice(), None);

        let (sender, receiver) = mpsc::channel();
        checks.open_window(|| Ok(receiver));
        drop(sender);
        assert!(!checks.poll());
        assert_eq!(
            checks.window(),
            Some(&UpdateWindow::Done(Err(CheckError::NoResult)))
        );
        assert_eq!(checks.notice(), None);
    }

    #[test]
    fn a_busy_check_ignores_another_startup_receiver_and_a_menu_check_keeps_the_notice() {
        let mut checks = UpdateChecks::default();
        let (sender, receiver) = mpsc::channel();
        checks.start_at_startup(receiver);
        let (extra, receiver) = mpsc::channel();
        checks.start_at_startup(receiver);
        assert!(extra.send(Ok(newer())).is_err());
        sender.send(Ok(newer())).unwrap();
        assert!(!checks.poll());
        let notice = checks.notice().cloned().unwrap();

        let (sender, receiver) = mpsc::channel();
        checks.open_window(|| Ok(receiver));
        sender
            .send(Ok(CheckOutcome::Newer {
                current: version(0, 9, 0),
                latest: version(1, 0, 0),
                page: release_page(REPOSITORY, version(1, 0, 0)),
            }))
            .unwrap();
        assert!(!checks.poll());
        assert_eq!(checks.notice(), Some(&notice));
    }

    #[test]
    fn tags_require_lowercase_v_and_three_decimal_components() {
        assert_eq!(parse_tag("v0.9.0"), Some(version(0, 9, 0)));
        assert_eq!(parse_tag("v10.20.30"), Some(version(10, 20, 30)));
        for tag in [
            "",
            "v",
            "0.9.0",
            "V0.9.0",
            "v0.9",
            "v0.9.0.1",
            "v0.9.0-rc.1",
            "v0.9.0+build",
            "v 0.9.0",
            " v0.9.0",
            "v0.9.0 ",
            "v0..0",
            "v+1.0.0",
            "v-1.0.0",
            "v0.9.x",
            "v99999999999999999999.0.0",
        ] {
            assert_eq!(parse_tag(tag), None, "{tag:?}");
        }
    }

    #[test]
    fn versions_are_ordered_by_number() {
        for (newer, older) in [
            ("0.10.0", "0.9.0"),
            ("1.0.0", "0.99.99"),
            ("0.9.1", "0.9.0"),
        ] {
            assert!(parse_version(newer).unwrap() > parse_version(older).unwrap());
        }
        assert_eq!(parse_version(CURRENT).unwrap(), version(0, 9, 0));
    }

    #[test]
    fn the_program_version_and_repository_parse() {
        assert!(parse_version(crate::shell::VERSION).is_some());
        assert!(latest_release_path(crate::shell::REPOSITORY).is_some());
    }

    #[test]
    fn api_paths_require_a_github_repository_address() {
        for repo in [REPOSITORY, "https://github.com/Owner/Repo/"] {
            assert_eq!(
                latest_release_path(repo).as_deref(),
                Some("/repos/Owner/Repo/releases/latest"),
            );
        }
        for repo in [
            "http://github.com/a/b",
            "https://gitlab.com/a/b",
            "https://github.com/a",
            "https://github.com/a/b/c",
            "https://github.com//b",
            "https://github.com/a/b?x=1",
            "https://github.com/a b/c",
            "",
        ] {
            assert_eq!(latest_release_path(repo), None, "{repo:?}");
        }
    }

    #[test]
    fn release_pages_use_the_repository_and_version() {
        for repo in [REPOSITORY, "https://github.com/Owner/Repo/"] {
            assert_eq!(release_page(repo, version(0, 10, 0)), RELEASE_PAGE);
        }
    }

    #[test]
    fn an_answer_must_contain_a_string_tag() {
        assert_eq!(tag_from_answer(RELEASE), Ok("v0.10.0".into()));
        for body in [
            "",
            "not json",
            "[]",
            "{}",
            r#"{"tag_name": 10}"#,
            r#"{"tag_name": null}"#,
        ] {
            assert_eq!(
                tag_from_answer(body.as_bytes()),
                Err(CheckError::BadAnswer),
                "{body:?}"
            );
        }
    }

    fn newer() -> CheckOutcome {
        CheckOutcome::Newer {
            current: version(0, 9, 0),
            latest: version(0, 10, 0),
            page: RELEASE_PAGE.into(),
        }
    }

    #[test]
    fn the_check_compares_releases_and_reports_fetch_or_validation_errors() {
        let mut calls = Vec::new();
        let result = check_with(
            |host, path| {
                assert_eq!(host, "api.github.com");
                assert_eq!(path, "/repos/Owner/Repo/releases/latest");
                calls.push((host.to_owned(), path.to_owned()));
                Ok(HttpAnswer {
                    status: 200,
                    body: RELEASE.to_vec(),
                })
            },
            CURRENT,
            REPOSITORY,
        );
        assert_eq!(calls.len(), 1);
        assert_eq!(result, Ok(newer()));

        let with_tag = |tag: &str| {
            check_with(
                |_, _| {
                    Ok(HttpAnswer {
                        status: 200,
                        body: serde_json::to_vec(&serde_json::json!({ "tag_name": tag })).unwrap(),
                    })
                },
                CURRENT,
                REPOSITORY,
            )
        };
        for (tag, minor) in [("v0.9.0", 9), ("v0.8.0", 8)] {
            assert_eq!(
                with_tag(tag),
                Ok(CheckOutcome::UpToDate {
                    current: version(0, 9, 0),
                    latest: version(0, minor, 0),
                })
            );
        }
        for status in [404, 403] {
            let result = check_with(
                |_, _| {
                    Ok(HttpAnswer {
                        status,
                        body: Vec::new(),
                    })
                },
                CURRENT,
                REPOSITORY,
            );
            assert_eq!(result, Err(CheckError::Status(status)));
        }
        let network = CheckError::Network { code: 12007 };
        assert_eq!(
            check_with(|_, _| Err(network.clone()), CURRENT, REPOSITORY),
            Err(network)
        );
        assert_eq!(
            with_tag("v1.0.0-beta"),
            Err(CheckError::BadTag("v1.0.0-beta".into()))
        );
        assert_eq!(
            with_tag(&"å".repeat(100)),
            Err(CheckError::BadTag("å".repeat(64)))
        );

        assert_eq!(
            check_with(
                |_, _| panic!("the version must be checked first"),
                "0.9",
                REPOSITORY
            ),
            Err(CheckError::BadProgramVersion),
        );
        assert_eq!(
            check_with(
                |_, _| panic!("the repository must be checked first"),
                CURRENT,
                "https://gitlab.com/a/b"
            ),
            Err(CheckError::BadRepository),
        );
    }

    #[test]
    fn the_background_check_sends_one_result() {
        let receiver = start_check_with(
            |_, _| {
                Ok(HttpAnswer {
                    status: 200,
                    body: RELEASE.to_vec(),
                })
            },
            CURRENT.into(),
            REPOSITORY.into(),
        )
        .unwrap();
        let limit = Duration::from_secs(10);
        assert_eq!(receiver.recv_timeout(limit), Ok(Ok(newer())));
        assert_eq!(
            receiver.recv_timeout(limit),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }

    #[test]
    fn startup_checks_observe_the_daily_interval_and_a_backdated_clock() {
        assert!(startup_check_due(None, 30));
        assert!(!startup_check_due(Some(30), 30));
        assert!(!startup_check_due(Some(30), 30 + 86_399));
        assert!(startup_check_due(Some(30), 30 + 86_400));
        assert!(startup_check_due(Some(30), 29));
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir()
                .join(format!("pw-update-check-{}-{stamp}", std::process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_timestamp_file_round_trips_and_rejects_bad_contents() {
        let dir = TempDir::new();
        let folder = dir.0.join("RawStride");
        let path = folder.join(LAST_CHECK_FILE);
        assert_eq!(load_last_check(&path), None);
        let saved = 1_764_806_400;
        save_last_check(&path, saved).unwrap();
        assert_eq!(load_last_check(&path), Some(saved));
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "# RawStride\nlast_check = 1764806400\n"
        );
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        save_last_check(&path, saved + 1).unwrap();
        assert_eq!(load_last_check(&path), Some(saved + 1));
        for content in [
            "",
            "last_check = soon",
            "last_check = -5",
            "other = 5",
            "last_check = 1\nlast_check = 2\n",
        ] {
            fs::write(&path, content).unwrap();
            assert_eq!(load_last_check(&path), None, "{content:?}");
        }
        fs::write(&path, "   # note\n\n  last_check=42  \n").unwrap();
        assert_eq!(load_last_check(&path), Some(42));
    }
}
