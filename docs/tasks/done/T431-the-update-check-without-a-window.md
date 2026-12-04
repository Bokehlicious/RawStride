# T431. ADR 0031 UC1: the check for a new version, without a window — Done

- **Why:** ADR 0031 §9 (UC-Q1–UC-Q10, accepted 2026-12-04) lets RawStride ask GitHub, only when
  the user asks for it, whether a newer release exists. This task is step UC1: the call over
  HTTPS, reading the answer, comparing the versions and the once-a-day rule, in plain Rust with
  tests that use no network. Nothing calls it yet and nothing is shown: the menu item, the
  setting, the status line, the window and every text the user sees are UC2's (a later task).
- **Crates:** `pw-loupe`. **Files:**
  - `crates/pw-loupe/Cargo.toml` (one feature, one dependency);
  - `Cargo.lock` (changed by Cargo only: `pw-loupe`'s list of dependencies gains `serde_json`;
    no new package);
  - `crates/pw-loupe/src/update_check.rs` (new);
  - `crates/pw-loupe/src/lib.rs` (one `pub mod` line);
  - `docs/test-inventory.md` (rule 12).
- **Model:** Opus — FFI (WinHTTP through `windows-sys`) and a background thread.
- **What:**
  1. **`Cargo.toml` of `pw-loupe`** (approved by the owner: the feature with ADR 0031 UC-Q4,
     `serde_json` on 2026-12-04, ADR 0031 §9):
     - add `"Win32_Networking_WinHttp"` to the features of the `windows-sys` line under
       `[target.'cfg(windows)'.dependencies]`, the other features as they are;
     - add `serde_json = "=1.0.154"` under `[dependencies]` (the same pinned version as
       `crates/pw-metadata/Cargo.toml`; no `features`).

     Nothing else in any `Cargo.toml`. Run `cargo build --workspace` once so `Cargo.lock` is
     updated; its diff must be only the line `"serde_json",` in `pw-loupe`'s `dependencies`.
  2. **`lib.rs`:** `pub mod update_check;` in the module list, in alphabetical order (after
     `thumbs`, before `watcher`). It is `pub` because nothing in the crate uses it until UC2;
     a private module would give `dead_code` warnings.
  3. **`update_check.rs`**, module doc comment: what it is (ADR 0031 §9, UC1, T431), that it
     shows nothing and holds no text the user sees (UC2 makes the texts in a text module,
     `docs/tasks/README.md` rule 13), and that it contacts the network only when
     [`check_now`] or [`start_check`] is called. Every public type derives at least `Debug`
     (the workspace warns on `missing_debug_implementations`) and has a doc comment. The
     program's version and repository are `crate::shell::VERSION` and `crate::shell::REPOSITORY`
     (`https://github.com/Bokehlicious/RawStride` today); neither is written out again in this
     file outside the tests.
  4. **The version** (UC-Q6):
     - `pub struct Version { pub major: u64, pub minor: u64, pub patch: u64 }`, deriving `Clone,
       Copy, Debug, PartialEq, Eq, PartialOrd, Ord` (the fields in this order, so the derived
       order compares number by number: `0.10.0` is higher than `0.9.0`);
     - `pub fn parse_version(text: &str) -> Option<Version>`: exactly three parts separated by
       `.`, each one or more ASCII digits (`b'0'..=b'9'` only, so `+1` and `-1` are refused,
       which `str::parse::<u64>` alone would let `+1` through) that fit in `u64`; nothing before
       or after (no spaces, no `-rc.1`, no `+build`);
     - `pub fn parse_tag(tag: &str) -> Option<Version>`: a lower-case `v` followed by what
       `parse_version` accepts; any other form gives `None` (`0.9.0`, `V0.9.0`, `v0.9`,
       `v0.9.0.1`, `v0.9.0-rc.1`);
     - the program's own version is `parse_version(crate::shell::VERSION)`.
  5. **The address** (UC-Q5, UC-Q7):
     - `pub const API_HOST: &str = "api.github.com";`
     - `pub fn latest_release_path(repository: &str) -> Option<String>`: from
       `https://github.com/<owner>/<name>` (one trailing `/` allowed) gives
       `/repos/<owner>/<name>/releases/latest`. `<owner>` and `<name>` are each non-empty and
       only ASCII letters, digits, `-`, `_` and `.`; any other repository text (another scheme
       or host, fewer or more path parts, an empty part, another character) gives `None`.
     - `pub fn release_page(repository: &str, version: Version) -> String`: the repository text
       without a trailing `/`, then `/releases/tag/v{major}.{minor}.{patch}`, made from the
       parsed version, never from the answer's text (UC-Q7: the answer's `html_url` is not
       read).
  6. **The answer:**
     - `pub struct HttpAnswer { pub status: u16, pub body: Vec<u8> }` (`Debug, Clone`);
     - `pub const MAX_ANSWER_BYTES: usize = 1024 * 1024;`
     - `pub fn tag_from_answer(body: &[u8]) -> Result<String, CheckError>`: the body read with
       `serde_json::from_slice::<serde_json::Value>`; the top level must be an object with a
       string `tag_name`; that string is returned as it is. Not JSON, another top level, a
       missing `tag_name` or one that is not a string gives `CheckError::BadAnswer`.
  7. **The result:**
     - `pub enum CheckOutcome` (`Debug, Clone, PartialEq, Eq`):
       `Newer { current: Version, latest: Version, page: String }` and
       `UpToDate { current: Version, latest: Version }`;
     - `pub enum CheckError` (`Debug, Clone, PartialEq, Eq`), each variant with a doc comment:
       `Unsupported` (no HTTPS call on this system: every system but Windows),
       `BadRepository` (`latest_release_path` gave `None`), `BadProgramVersion`
       (`crate::shell::VERSION` does not parse), `Network { code: u32 }` (a WinHTTP call failed;
       `code` is `GetLastError()`'s value, for example `ERROR_WINHTTP_NAME_NOT_RESOLVED` 12007,
       `ERROR_WINHTTP_TIMEOUT` 12002, `ERROR_WINHTTP_CANNOT_CONNECT` 12029,
       `ERROR_WINHTTP_SECURE_FAILURE` 12175; UC2 turns it into a reason), `Status(u16)` (an HTTP
       status other than 200; 404 is what GitHub answers when no release is published, 403 and
       429 when its rate limit is reached), `TooLarge` (the body passed `MAX_ANSWER_BYTES`),
       `BadAnswer` (see point 6) and `BadTag(String)` (the tag is not of the form `vMAJOR.MINOR.PATCH`,
       UC-Q6; the tag as given, cut to its first 64 characters with `chars().take(64)`, never by
       a byte slice, which could panic inside a multi-byte character).
     - `pub fn check_with<F>(fetch: F, current: &str, repository: &str) -> Result<CheckOutcome,
       CheckError> where F: FnOnce(&str, &str) -> Result<HttpAnswer, CheckError>`, in this
       order: `current` parsed with `parse_version` (else `BadProgramVersion`); the path from
       `latest_release_path` (else `BadRepository`); `fetch(API_HOST, &path)` (its error passed
       on as it is); a status other than 200 gives `Status`; `tag_from_answer`; `parse_tag`
       (else `BadTag`); then `Newer` with `release_page(repository, latest)` when `latest >
       current`, otherwise `UpToDate` (also when the program's version is the higher, a local
       build, UC-Q6).
     - `pub fn check_now() -> Result<CheckOutcome, CheckError>`: `check_with(fetch_https,
       crate::shell::VERSION, crate::shell::REPOSITORY)`. It blocks for up to about 40 s; it is
       never called on the drawing thread (UC2 uses `start_check`).
     - `pub fn start_check() -> std::io::Result<std::sync::mpsc::Receiver<Result<CheckOutcome,
       CheckError>>>`: `start_check_with(fetch_https, …VERSION…, …REPOSITORY…)`.
     - `pub fn start_check_with<F>(fetch: F, current: String, repository: String) ->
       std::io::Result<Receiver<Result<CheckOutcome, CheckError>>> where F: FnOnce(&str, &str)
       -> Result<HttpAnswer, CheckError> + Send + 'static`: one thread started with
       `std::thread::Builder::new().name("pw-update-check".into()).spawn(…)` (as `histogram.rs`
       starts its thread, with the same `pw-` prefix), which sends the one result of `check_with` and ends; a send
       to a dropped receiver is ignored. A thread that cannot be started gives the `io::Error`.
       Nothing joins the thread; at exit the process ends it.
  8. **The HTTPS call** (UC-Q4, UC-Q5), a private
     `fn fetch_https(host: &str, path: &str) -> Result<HttpAnswer, CheckError>`:
     - under `#[cfg(not(windows))]` it returns `Err(CheckError::Unsupported)`; its parameters are
       named `_host` and `_path` (otherwise `unused_variables` warns on other systems, which
       `check.ps1` on Windows would not see);
     - under `#[cfg(windows)]`, synchronous WinHTTP from
       `windows_sys::Win32::Networking::WinHttp`, in this order: `WinHttpOpen` with the
       User-Agent `RawStride` (nothing else: no version, no identifier, UC-Q5),
       `WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY` (Windows' proxy settings), no proxy name or bypass,
       flags 0; `WinHttpSetTimeouts` with 10 000 ms for resolve, connect, send and receive;
       `WinHttpConnect` to `host` on `INTERNET_DEFAULT_HTTPS_PORT`; `WinHttpOpenRequest` with
       `GET`, `path`, the default HTTP version, no referrer, no accept types and
       `WINHTTP_FLAG_SECURE`; `WinHttpSendRequest` with the one extra header
       `Accept: application/vnd.github+json` (its exact length in UTF-16 units, not `-1`), no
       body; `WinHttpReceiveResponse`; `WinHttpQueryHeaders` with `WINHTTP_QUERY_STATUS_CODE |
       WINHTTP_QUERY_FLAG_NUMBER` into a `u32` (a status above `u16::MAX` is `BadAnswer`); then
       `WinHttpReadData` into a 16 KiB buffer until it reads 0 bytes, stopping with `TooLarge`
       as soon as the body would pass `MAX_ANSWER_BYTES`. The body is read whatever the status,
       so the size limit holds for every answer. No option is set: WinHTTP follows GitHub's
       redirects and by default never from HTTPS to HTTP; Windows checks the certificate.
     - **The types in `windows-sys` 0.61.2** (checked at the cold read): the handles are
       `*mut core::ffi::c_void` (there is no `HINTERNET` alias); the crate has no
       `WINHTTP_NO_PROXY_NAME`, `WINHTTP_NO_REFERER`, `WINHTTP_DEFAULT_ACCEPT_TYPES`,
       `WINHTTP_NO_HEADER_INDEX` or `WINHTTP_HEADER_NAME_BY_INDEX`, so `std::ptr::null()` or
       `null_mut()` is passed in their place; `WinHttpSetTimeouts` takes four `i32`;
       `WinHttpConnect` takes the port as `u16` and a reserved `u32` 0; `WinHttpSendRequest`
       takes the headers' length as `u32`, a null body pointer, body and total lengths 0 and a
       context `usize` 0; `WinHttpReceiveResponse` takes a reserved null pointer;
       `WinHttpQueryHeaders` takes a null name, a pointer to the `u32`, a length `u32` set to 4
       before the call, and a null index; `WinHttpReadData` takes its buffer length as `u32`.
     - The headers' length and the buffer's length are made with `u32::try_from`; a failure
       gives `CheckError::BadAnswer` (it cannot happen with these constants, but it is not
       `unwrap`ped). The bytes read are taken with `buffer.get(..n)` (no unchecked indexing),
       and the size limit is tested with `checked_add` (an overflow is `TooLarge`).
     - Each call that fails gives `CheckError::Network { code: unsafe { GetLastError() } }`.
     - Each handle (session, connection, request) is held by a small private guard whose `Drop`
       calls `WinHttpCloseHandle`, so every path closes them, the request first (declare them in
       the order session, connection, request). A null handle is never kept in a guard.
     - The strings are null-terminated UTF-16 (`OsStr::encode_wide` and a trailing 0), each kept
       in a variable that lives past the call that uses it.
     - Every `unsafe` block is as small as the one call and has a `// SAFETY:` comment saying why
       its pointers are valid (as `monitor_profile.rs` does); no `unwrap`, `expect` or unchecked
       indexing (`AGENTS.md` §3).
  9. **Once a day** (UC-Q3):
     - `pub const CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;`
     - `pub fn startup_check_due(last: Option<u64>, now: u64) -> bool`: `true` when `last` is
       `None`, when `now < last` (the clock was set back or the file holds a later time; never
       wait for it), or when `now - last >= CHECK_INTERVAL_SECS`; otherwise `false`.
     - `pub fn unix_now() -> Option<u64>`: seconds since 1970 from `SystemTime::now()`; `None`
       when the clock is before 1970.
     - `pub const LAST_CHECK_FILE: &str = "update-check.txt";` kept beside `settings.txt` in
       `%LOCALAPPDATA%\RawStride\`, apart from `settings.txt` so its time is written at once,
       when a check begins, and not only when the settings are saved.
     - `pub fn last_check_path() -> Option<PathBuf>`: `%LOCALAPPDATA%\RawStride\update-check.txt`,
       `None` without `LOCALAPPDATA` or when it is empty (the same rule as
       `settings::settings_path`, written here, not by changing `settings.rs`).
     - `pub fn save_last_check(path: &Path, secs: u64) -> std::io::Result<()>`: creates the
       folder if missing, writes `# RawStride\nlast_check = <secs>\n` to `<file name>.tmp` beside
       it, syncs it, renames it onto `path`, and removes the temporary file if the write or
       rename failed (as `settings::save_settings_with_library` does; not shared with it). A
       `path` without a file name gives `io::ErrorKind::InvalidInput`, as there.
     - `pub fn load_last_check(path: &Path) -> Option<u64>`: each line is trimmed first; empty
       lines and lines that then start with `#` are skipped; the rest must be exactly one
       `last_check = <ASCII digits>` line (spaces around `=` optional, the value fitting in
       `u64`). A missing or unreadable file, no such line, the line twice, a bad value or any
       other line gives `None`, so the next start checks and writes the file anew.
     - The doc comment of `startup_check_due` says how UC2 uses these: at start, when the
       setting is on and `startup_check_due(load_last_check(..), now)`, it first saves `now` with
       `save_last_check` and then calls `start_check`, so a check that fails counts too; a check
       from the menu neither reads nor writes the file.
- **Tests to add** (in a `#[cfg(test)] mod tests` at the end of `update_check.rs`; none uses the
  network; a fake `fetch` closure stands in for `fetch_https`):
  1. `parse_tag` accepts `v0.9.0` and `v10.20.30` with the right numbers, and refuses each of
     `""`, `v`, `0.9.0`, `V0.9.0`, `v0.9`, `v0.9.0.1`, `v0.9.0-rc.1`, `v0.9.0+build`, `v 0.9.0`,
     ` v0.9.0`, `v0.9.0 `, `v0..0`, `v+1.0.0`, `v-1.0.0`, `v0.9.x`,
     `v99999999999999999999.0.0` (does not fit in `u64`).
  2. The order: `0.10.0 > 0.9.0`, `1.0.0 > 0.99.99`, `0.9.1 > 0.9.0`, `0.9.0 == 0.9.0`.
  3. `parse_version(crate::shell::VERSION)` is `Some` (the real version parses) and
     `latest_release_path(crate::shell::REPOSITORY)` is `Some`.
  4. `latest_release_path`: `https://github.com/Owner/Repo` and `https://github.com/Owner/Repo/`
     give `/repos/Owner/Repo/releases/latest`; `None` for `http://github.com/a/b`,
     `https://gitlab.com/a/b`, `https://github.com/a`, `https://github.com/a/b/c`,
     `https://github.com//b`, `https://github.com/a/b?x=1`, `https://github.com/a b/c` and `""`.
  5. `release_page("https://github.com/Owner/Repo", 0.10.0)` is
     `https://github.com/Owner/Repo/releases/tag/v0.10.0`, also with a trailing `/` on the
     repository.
  6. `tag_from_answer`: a GitHub-like answer written in the test (an object with `tag_name`
     `v0.10.0`, `html_url` `https://other.example.com/x`, `draft` false, `prerelease` false,
     `body` text and an `assets` array) gives `v0.10.0`; `BadAnswer` for an empty body, `not
     json`, `[]`, `{}`, `{"tag_name": 10}` and `{"tag_name": null}`.
  7. `check_with` with a fake fetch:
     - the fetch is called with `api.github.com` and `/repos/Owner/Repo/releases/latest`
       (checked inside the closure and recorded, so the test also sees that it ran once);
     - status 200 and `v0.10.0` against `0.9.0` gives `Newer` with both versions and the page
       `https://github.com/Owner/Repo/releases/tag/v0.10.0`, also when the answer's `html_url`
       points elsewhere;
     - `v0.9.0` against `0.9.0`, and `v0.8.0` against `0.9.0`, give `UpToDate`;
     - status 404 gives `Status(404)`, and 403 `Status(403)`;
     - a fetch that returns `Network { code: 12007 }` gives exactly that error;
     - tag `v1.0.0-beta` gives `BadTag("v1.0.0-beta")`, and a tag of 100 characters gives a
       `BadTag` of its first 64;
     - `current` `0.9` gives `BadProgramVersion` and repository `https://gitlab.com/a/b` gives
       `BadRepository`, both without calling the fetch.
  8. `start_check_with` with a fake fetch answering `v0.10.0` against `0.9.0`: the receiver
     gets `Ok(Newer …)` within 10 s (`recv_timeout`), and nothing more after it (a second
     `recv_timeout` gives `Disconnected` once the thread has ended). That a send to a dropped
     receiver is ignored (`let _ = sender.send(…)`) is seen in the review, not by a test: no
     handle to the thread is kept, so a test could not see its end.
  9. `startup_check_due`: `None` → true; `last == now` → false; `now = last + 86 399` → false;
     `now = last + 86 400` → true; `now < last` → true.
  10. The file, in a folder of its own under `std::env::temp_dir()` that the test removes (a
      small guard in the test module, as `settings.rs`'s tests have): save then load gives the
      same time; save creates a missing folder and leaves no `.tmp` file; the saved text is
      exactly `# RawStride\nlast_check = 1764806400\n`; a missing file, an empty file,
      `last_check = soon`, `last_check = -5`, `other = 5` and a file with `last_check` twice
      each load as `None`; `  last_check=42  ` with a comment line before it loads as `42`.

  No test calls `fetch_https`, `check_now` or `start_check`: they would use the network (ADR 0031
  §9, UC1). The real call is first seen in UC2's hand check.
- **Not in this task:** the menu item Help ▸ "Check for Updates…", the setting "Check for updates
  at startup" in `settings.txt` and the Settings window, the status line, the window, every text
  the user sees, the call at start and `docs/distribution.md` (all UC2); any change to
  `settings.rs`, `shell.rs`, `main.rs` or another file not listed above; download or
  installation of anything (UC-Q1); "skip this version" (UC-Q9). No `CHANGELOG.md` line (nothing
  a user sees changes).
- **Rules:** `docs/tasks/README.md`; `AGENTS.md` §3 (no panic paths, no clippy warnings; the two
  `Cargo.toml` changes of point 1 are approved, nothing else). If WinHTTP needs a feature of
  `windows-sys` beyond `Win32_Networking_WinHttp` (and the `Win32_Foundation` already there),
  stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  (with `update_check.rs` as an untracked new file).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-04 | Open | Added (ADR 0031 §9, UC1); `serde_json` in `pw-loupe` approved by the owner 2026-12-04 |
| 2026-12-04 | Open | Cold read: doable with the named files; `Cargo.lock` gains only `"serde_json",` in `pw-loupe`'s list, as stated; every WinHTTP name and constant exists. Fixed: the `windows-sys` types and the missing `WINHTTP_NO_*` constants (null pointers) written out; `u32::try_from`, `buffer.get(..n)` and `checked_add` named; `BadTag` cut with `chars().take(64)`; the non-Windows stub's parameters `_host`, `_path`; the thread named `pw-update-check` as the others; `save_last_check` without a file name gives `InvalidInput`; `load_last_check` trims each line and refuses the line twice (test 10 matched); test 8's half on a dropped receiver removed (it could prove nothing without a thread handle), seen in the review instead |
| 2026-12-04 | Ready for review | Added the WinHTTP transport, release parsing and comparison, background check and daily timestamp storage. The existing pinned serde_json package is now used by pw-loupe. The workspace build passed, and Cargo.lock gained only its dependency entry. Ten new offline tests passed and the test inventory records them. The real HTTPS request is for UC2's hand check. Ran the project check outside the sandbox with process-local LC_ALL, LC_CTYPE and LANG set to C. 3,437 tests passed and 123 were ignored. Clippy emitted no lint diagnostics. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Start<br>Tested state: HEAD 9abe19d1f84b55ef588e40ebb4669d65c86ab9e6<br>Tested state: files aa0542bc6a041c3f8acf323e5c9e5a6fff6c5aa1ba717319eef80387305bb114<br>End<br>Tested state: HEAD 9abe19d1f84b55ef588e40ebb4669d65c86ab9e6<br>Tested state: files aa0542bc6a041c3f8acf323e5c9e5a6fff6c5aa1ba717319eef80387305bb114<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK |
| 2026-12-04 | Done | Reviewed: every point of What and all ten tests as written; `Cargo.toml` only the two approved changes, `Cargo.lock` only `"serde_json",`; no panic path in non-test code, each `unsafe` block one call with a `// SAFETY:` comment, the handles closed by guards in the order request, connection, session; a send to a dropped receiver ignored (`let _ = sender.send(…)`), as test 8 left to the review. `docs/test-inventory.md` checked (3,437, `pw-loupe` 1,948). The reviewer's `.\tools\check.ps1`: all OK, 3,437 passed, 0 failed, 123 ignored, no clippy warning; tested state the same as the agent's (`files aa0542bc…`). Minor, accepted as they are: the header length is `header.len() - 1` (cannot underflow, `wide` always appends the terminator); `check_now`'s doc comment names the 10 s phase timeouts, not the "about 40 s" in total. Leftover: the first real HTTPS call is seen in UC2's hand check (UC2's row in `plans/adr-0018-0025-steps.md`). No `CHANGELOG.md` line (nothing a user sees) |
