# T432. ADR 0031 UC2: the check for a new version in the program — Done

- **Why:** ADR 0031 §9 (UC-Q1–UC-Q14) lets RawStride tell the user that a newer release exists,
  only when the user asks for it. T431 (UC1) made the call, the comparison and the once-a-day rule
  in `crates/pw-loupe/src/update_check.rs`, called by nothing yet. This task is step UC2: Help ▸
  "Check for Updates…" with its window, the setting "Check for updates at startup" (off), the
  quiet line in the status bar, every text the user sees, and `docs/distribution.md`. The owner's
  hand check follows.
- **Crates:** `pw-loupe`. **Files:**
  - `crates/pw-loupe/src/update_check.rs` (the state of the checks, `CheckError::NoResult`, the
    start decision, opening the link);
  - `crates/pw-loupe/src/shell.rs` (the command and the Help menu);
  - `crates/pw-loupe/src/shell_text.rs` (every text);
  - `crates/pw-loupe/src/settings.rs` (the setting);
  - `crates/pw-loupe/src/lib.rs` (the new texts added to the `pub use shell_text::{…}` list);
  - `crates/pw-loupe/src/main.rs` (the window, the status bar, the setting's check box, the start);
  - `docs/distribution.md`, `docs/glossary.md`, `docs/test-inventory.md` (rule 12).
- **Model:** Opus — a background thread polled by the frame (a small state machine) and more than
  four files across the shell.
- **What:**
  1. **`update_check.rs`, one more error:** `CheckError::NoResult`, with a doc comment: the check
     could not be started (`start_check` gave an `io::Error`) or its thread ended without a
     result (the receiver is `Disconnected`). Nothing else of T431's public items changes.
  2. **`update_check.rs`, the start decision** (UC-Q2, UC-Q3, UC-Q14):
     `pub fn startup_check_time(setting: bool, last: Option<u64>, now: Option<u64>) -> Option<u64>`:
     `Some(now)` when `setting` is on, `now` is `Some` and `startup_check_due(last, now)`;
     otherwise `None`. Its doc comment says the caller then saves that time with
     `save_last_check` before `start_check` (T431's rule: a failed check counts too).
  3. **`update_check.rs`, the state of the checks** (UC-Q7, UC-Q8, UC-Q12, UC-Q13), plain Rust
     with no egui:
     - `pub enum UpdateWindow { Checking, Done(Result<CheckOutcome, CheckError>) }` (`Debug, Clone,
       PartialEq, Eq`): what the window from the menu shows.
     - `pub struct UpdateNotice { pub latest: Version, pub page: String }` (`Debug, Clone,
       PartialEq, Eq`): the status bar's line after a startup check that found a newer version.
     - `pub struct UpdateChecks` (`Debug, Default`), private fields: the running check's
       `Option<Receiver<Result<CheckOutcome, CheckError>>>`, whether that check belongs to the
       window (a `bool`), `window: Option<UpdateWindow>`, `notice: Option<UpdateNotice>`. Methods,
       each with a doc comment:
       - `pub fn start_at_startup(&mut self, receiver: Receiver<…>)`: keeps it as the running
         check, not the window's. Called only when nothing runs (at start nothing does); if a
         check runs already, the new receiver is dropped.
       - `pub fn open_window<F>(&mut self, start: F) where F: FnOnce() -> io::Result<Receiver<…>>`:
         when the window is already open, nothing (no second check). Otherwise the window is
         `Checking`; if a check runs (the startup one), it becomes the window's and `start` is not
         called (UC-Q12); if none runs, `start()` is called once: `Ok` → it runs as the window's,
         `Err` → the window is `Done(Err(CheckError::NoResult))`.
       - `pub fn poll(&mut self) -> bool`: `try_recv` on the running check. `Empty` → `true`
         (still running). A result → nothing runs any more; if the check is the window's and the
         window is still open, the window is `Done(result)`; if it is the startup check's and the
         result is `Ok(CheckOutcome::Newer { latest, page, .. })`, the notice is set; any other
         result is dropped (UC-Q8: at start nothing is shown; UC-Q13: a closed window's result
         is shown nowhere). `Disconnected` → nothing runs; for the window's check an open window is
         `Done(Err(CheckError::NoResult))`, otherwise nothing. Returns `false` when nothing runs.
       - `pub fn close_window(&mut self)`: the window is `None`. A running check of the window's
         goes on; its result is dropped by `poll`.
       - `pub fn close_notice(&mut self)`: the notice is `None` (UC-Q9: until the next start's
         check).
       - `pub fn window(&self) -> Option<&UpdateWindow>`, `pub fn notice(&self) ->
         Option<&UpdateNotice>`.
     - A check from the menu never touches the notice and never reads or writes
       `update-check.txt` (T431).
  4. **`update_check.rs`, the link** (UC-Q7, UC-Q11): `pub fn open_release_page(page: &str) ->
     Result<(), String>`. Under `#[cfg(windows)]`: `explorer.exe` from the folder in `SystemRoot`,
     or plain `explorer.exe` when it is not set (as `external::show_in_explorer`; not shared with
     it), started with `Command::new(explorer).arg(page).spawn()`, not waited for (Explorer's exit
     code is no success signal); `Err` with the system's reason (`error.to_string()`) when the
     start fails. Under `#[cfg(not(windows))]`: parameter `_page`, `Err` with
     `update_text(UpdateText::OpenUnsupported)` from `crate::shell_text` (rule 13: no literal
     here). `page` is
     always made by `release_page` from the repository and the parsed version, never from
     GitHub's answer (UC-Q7). Not called by any test.
  5. **`shell.rs`:** `Command::CheckForUpdates` with a doc comment (Help ▸ "Check for Updates…",
     no key; ADR 0031 UC-Q2, T432). The Help menu becomes `[item(Command::CheckForUpdates, None),
     MenuEntry::Separator, item(Command::About, None)]`, its doc comment and the doc comment of
     `MenuKind::Help` saying so. The test `the_help_menu_is_last_and_holds_only_about_with_no_key`
     states the old requirement (UC-Q2 changes it): rename it
     `the_help_menu_is_last_and_holds_check_for_updates_and_about` and make it expect exactly
     these three entries. The two tests in `shell_text.rs` that list every menu item in order,
     `every_menu_item_text_in_menu_order` and `every_menu_key_text_in_menu_order`, each get the
     new item before About: `"Check for Updates…"` and one more `None` (owner, 2026-12-04). These
     three are the only existing tests the task changes.
  6. **`shell_text.rs`** (rule 13; every text below exactly as written):
     - `command_text`: `Command::CheckForUpdates => "Check for Updates…"`.
     - `pub fn update_window_title() -> &'static str`: `"Check for Updates"` (`&'static` because
       `show_warning` takes its title so).
     - `pub enum UpdateText<'a>` (`Clone, Copy, Debug, PartialEq, Eq`, each variant documented)
       and `pub fn update_text(text: UpdateText<'_>) -> String`:
       - `Checking` → `Checking for updates…`
       - `Newer { latest: &str, current: &str }` → `RawStride {latest} is available. You have
         version {current}.`
       - `UpToDate { current: &str }` → `RawStride is up to date (version {current}).`
       - `Failed` → `Could not check for updates.` (UC-Q8; the window shows the reason from
         `update_error_text` as a label of its own under it, so no sentence is joined from
         pieces)
       - `OpenPage` → `Open the Release Page`
       - `Close` → `Close`
       - `Notice { latest: &str }` → `RawStride {latest} is available.`
       - `NoticePage` → `Release Page`
       - `HideNotice` → `×`, and `HideNoticeHover` → `Hide until the next check`
       - `OpenFailed { error: &str }` → `Could not open the release page: {error}`
       - `OpenUnsupported` → `Opening a web page is possible only on Windows.`
       - `StartupSetting` → `Check for updates at startup`
       - `StartupSettingNote` → `At most once a day, RawStride asks GitHub whether a newer version
         has been published. GitHub sees this PC's IP address. Nothing is downloaded or
         installed.`
       The versions are given as text by the caller (`format!("{}.{}.{}", …)` of a `Version` is
       made by `pub fn version_text(version: Version) -> String` in `shell_text.rs`).
     - All of these are added to `lib.rs`'s `pub use shell_text::{…}` list, as the other texts
       are (`main.rs` uses the library through `pw_loupe::…`).
     - `pub fn update_error_text(error: &CheckError) -> String`, the reason shown under `Failed`:
       - `Unsupported` → `Checking for updates works only on Windows.`
       - `BadRepository` and `BadProgramVersion` → `This copy of RawStride has no valid version or
         address to check.`
       - `Network { code: 12007 }` → `GitHub could not be found. Is the PC connected to the
         internet?`
       - `Network { code: 12002 }` → `GitHub did not answer in time.`
       - `Network { code: 12029 }` → `Could not connect to GitHub.`
       - `Network { code: 12175 }` → `The secure connection to GitHub failed.`
       - any other `Network { code }` → `Network error {code}.`
       - `Status(404)` → `No release has been published yet.`
       - `Status(403)` and `Status(429)` → `GitHub's limit on checks has been reached. Try again
         later.`
       - any other `Status(n)` → `GitHub answered with status {n}.`
       - `TooLarge` and `BadAnswer` → `GitHub's answer could not be read.`
       - `BadTag(tag)` → `The latest release's tag "{tag}" is not a version number.`
       - `NoResult` → `The check could not be run.`
  7. **`settings.rs`** (UC-Q2): `Settings::check_updates_at_startup: bool`, doc comment (ADR
     0031 UC-Q2, T432), default `false`. Key `check_updates_at_startup`, read with `parse_bool`
     like `create_iim` (a bad value keeps `false` and adds a problem naming the key, the same
     sentence form as `create_iim`'s). Written by `save_settings_with_library` as the line
     `check_updates_at_startup = true` right after the `fallback_encoding` line **only when it is
     on**, so a file saved with it off is byte for byte as before and no existing test's expected
     text changes. A test's `Settings { … }` literal that lists every field without
     `..Settings::default()` (if any) gets `check_updates_at_startup: false`; nothing else in an
     existing test changes.
  8. **`main.rs`:**
     - fields `update_checks: UpdateChecks` and `update_startup_done: bool` in `Loupe`, set in
       its constructor to `UpdateChecks::default()` and `false`;
     - `fn poll_update_check(&mut self, ctx: &egui::Context)`, called in `ui` right after
       `self.check_exiftool(&ctx)`: the first time (`update_startup_done` false → true), when
       `startup_check_time(self.settings.check_updates_at_startup, last, unix_now())` with `last`
       from `load_last_check` of `last_check_path()` gives `Some(now)`: `save_last_check(path,
       now)` (an error is written to the log with `eprintln!("pw-loupe: …")` and the check still
       starts), then `start_check()`: `Ok` → `start_at_startup`, `Err` → written to the log, no
       check. Without a `last_check_path()` no startup check runs. Then, every frame:
       `if self.update_checks.poll() { ctx.request_repaint_after(UPDATE_POLL_INTERVAL) }` with a
       new `const UPDATE_POLL_INTERVAL: Duration = Duration::from_millis(250);` beside the other
       poll intervals. A check that was turned on in the Settings window starts nothing until
       the next start (UC-Q14).
     - `run_command`: `Command::CheckForUpdates => self.update_checks.open_window(start_check)`.
     - `fn draw_update_window(&mut self, ctx: &egui::Context)`, called right after
       `self.draw_about_window(&ctx)`, drawn as the About window is (not collapsible, not
       resizable, the same fixed width — `ABOUT_WINDOW_WIDTH` moves out of `draw_about_window`
       to a module-level `const` used by both, its doc comment naming both windows — wrapped
       labels, no ✕, only Close closes it; not part of
       `dialog_open`, as About is not): title `update_window_title()`; `Checking` → the text
       `Checking` and a `ui.spinner()`; `Done(Ok(Newer { current, latest, page }))` → `Newer`,
       then a button `OpenPage`; `Done(Ok(UpToDate { current, .. }))` → `UpToDate`;
       `Done(Err(error))` → the label `Failed` and under it the label
       `update_error_text(&error)`; then `Close`, which calls `close_window`. The window's state
       is cloned before it is drawn, so `close_window` and `open_release_page` are called after
       the drawing, without a borrow of `self.update_checks` held. A startup check taken over by
       the window (UC-Q12) and then closed (UC-Q13) shows nothing, and that day's check is used:
       this is intended. `OpenPage` calls `open_release_page(page)`; an `Err` is shown with
       `show_warning(update_window_title(), update_text(OpenFailed { error }))`. The window stays
       open after `OpenPage`.
     - `draw_status_bar`: inside its `horizontal_wrapped`, after the line's label, when
       `notice()` is `Some`: a label `Notice` (`STATUS_TEXT_SIZE`), then
       `ui.add_enabled(!blocked, egui::Link::new(update_text(NoticePage)))`, then
       `ui.add_enabled(!blocked, egui::Button::new(update_text(HideNotice)).small())` with the
       hover text `HideNoticeHover`. `draw_status_bar` keeps `&self`: it gets one more parameter
       `notice_click: Option<&mut Option<NoticeClick>>`, with a new private `enum NoticeClick {
       OpenPage, Hide }` in `main.rs`. With `None` the notice is not drawn: `draw_preview` (which
       draws the status bar as the preview's title line, main.rs ~8281) passes `None`, so the
       preview shows no notice; the main window's call in `ui` passes `Some(&mut click)` of a
       local `None` and, after the status bar's panel, opens the page (as `OpenPage` above, the
       same warning on an error) or calls `close_notice`.
     - `draw_general_settings`: after the IIM check box's note, `PANEL_ROW_SPACING`, then a check
       box `StartupSetting` on `chosen.check_updates_at_startup` (in `with_field_border`, as the
       IIM box) and its note `StartupSettingNote` as a `draw_settings_note`-like small wrapped
       label made from `update_text`. `save_settings_window` needs no change: the field is not in
       `shell`, so `..chosen` carries it.
     - No user-visible string literal in drawing code (rule 13).
  9. **`docs/distribution.md`:** under "Installing and removing", the zip's list of files in
     `%LOCALAPPDATA%\RawStride` gains `update-check.txt`; a new section `## The network`, after
     "What it writes, and where": RawStride contacts a server only when the user asks for it
     (Help ▸ Check for Updates…, or the setting "Check for updates at startup", off by default,
     at most once a day); it sends one `GET` to `api.github.com` for the repository's latest
     release with the User-Agent `RawStride` and nothing else about the PC or the user; GitHub
     sees the PC's IP address; nothing is downloaded or installed; Windows' proxy settings and
     certificates apply (ADR 0031 §9).
  10. **`docs/glossary.md`, §3:** one row `| – | Check for Updates…; Check for updates at startup;
      Release Page | the Help menu's first item and its window, the General page's setting (off),
      and the link in the window and in the status bar's line "RawStride {version} is
      available." (ADR 0031 UC-Q2, UC-Q7); added by T432 |`, after the row of About RawStride…,
      whose note "the fifth menu and its one item" becomes "the fifth menu and its last item".
- **Tests to add** (none uses the network: no test calls `start_check`, `check_now`,
  `fetch_https` or `open_release_page`; the state tests use `std::sync::mpsc::channel()` made in
  the test, with the results sent by the test itself, so no thread and no wait is needed):
  1. `update_check.rs`, `startup_check_time`: off → `None` (also when due); on, `last` `None` →
     `Some(now)`; on, `now = last + 86 399` → `None`; on, `now = last + 86 400` → `Some(now)`; on,
     `now` `None` → `None`.
  2. `update_check.rs`, `UpdateChecks`:
     - a startup check that sends `Newer` → `poll` gives `false` after it, the notice is that
       version and page, the window `None`;
     - a startup check that sends `UpToDate`, and one that sends `Err(Network { code: 12007 })`
       → no notice, no window;
     - before a result, `poll` gives `true`;
     - `open_window` with nothing running calls `start` once (counted in the closure) and gives
       `Checking`; its `Newer` result gives `Done(Ok(Newer …))` and **no** notice;
     - `open_window` while a startup check runs does not call `start` (a closure that
       records a call, checked afterwards), gives `Checking`, and the startup check's `Newer`
       then gives `Done(Ok(Newer …))` and no notice (UC-Q12);
     - `open_window` while the window is open does not call `start` and leaves the window as it
       was;
     - `close_window` while the window's check runs, then its result → window `None`, no notice,
       `poll` `false`; a new `open_window` then calls `start` again (UC-Q13);
     - `start` giving an `io::Error` → `Done(Err(NoResult))`;
     - a dropped sender before any result → for the window's check `Done(Err(NoResult))`; for a
       startup check no window and no notice;
     - `close_notice` clears the notice.
  3. `shell.rs`: the renamed Help menu test of point 5; `shell_text.rs`: the two menu-order
     tests of point 5.
  4. `shell_text.rs`: `command_text(Command::CheckForUpdates)`, `update_window_title()`, every
     `UpdateText` variant with sample values, `version_text`, and `update_error_text` for every
     case listed in point 6 (the four named codes, one other code, 404, 403, 429, 500, each other
     variant), each compared with the exact text.
  5. `settings.rs`: the default is off; on → the saved file contains
     `\nfallback_encoding = <value>\ncheck_updates_at_startup = true\n` and loads as on; off → the
     saved text contains no `check_updates_at_startup`; a file without the key → off and no
     problem; `check_updates_at_startup = yes` → off and one problem that names the key.
- **Not in this task:** download or installation (UC-Q1); "skip this version" (UC-Q9); any
  change to `Cargo.toml` (UC-Q11: no `Win32_UI_Shell`, no new crate); a check when the setting is
  saved (UC-Q14); a key for the menu item; the line in the preview mode; `CHANGELOG.md` (the
  reviewer adds the line at Done); any file not listed above.
- **Rules:** `docs/tasks/README.md` (rule 13 for every text); `AGENTS.md` §3 (no panic paths, no
  clippy warnings, no `Cargo.toml` change). If a point needs a file not listed, or a text the list
  above lacks, stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
- **The owner's hand check** (after Done; the first real call to GitHub, T431): (1) Help ▸
  Check for Updates… with network: the window shows "Checking for updates…", then the answer (with
  no release newer than the program: "RawStride is up to date (version …)."; with one: both
  versions and "Open the Release Page", which opens the release's page in the browser); (2) the
  same with the network off: "Could not check for updates." and a reason; (3) the setting on,
  Save, restart: no window, and the status line shows the notice only if a newer release exists;
  `%LOCALAPPDATA%\RawStride\update-check.txt` holds the time; a second restart the same day makes
  no check; (4) the setting off: no `update-check.txt` is written at start.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-04 | Open | Added (ADR 0031 §9, UC2); UC-Q11–UC-Q14 decided by the owner the same day (ADR 0031 §9) |
| 2026-12-04 | Open | Cold read: doable; every `Command` match outside `command_text` and `run_command` has a `_` arm, `Loupe` is built once, no `Settings` literal lists every field, `UpdateChecks` can derive `Debug, Default`. Fixed: `lib.rs` added to the files (the texts are re-exported through `pub use shell_text::{…}`); the preview draws the status bar as its title line, so `draw_status_bar` takes `Option<&mut Option<NoticeClick>>` and the preview passes `None`; the link disabled with `add_enabled(…, egui::Link::new(…))`; `ABOUT_WINDOW_WIDTH` moved to module level for both windows; `Failed` without a reason placeholder (the reason is a label of its own, rule 13); the non-Windows stub's text from `UpdateText::OpenUnsupported`; the window's state cloned before `close_window`; a taken-over startup check closed with the window stated as intended; the glossary's About row's "one item" changed |
| 2026-12-04 | Open | Review: the agent left the task without a report or status; its `check.ps1` failed on the two menu-order tests in `shell_text.rs`, which list every menu item and key and so must take the new item (the cold read missed them; point 5 said only the Help test changes). Everything else matches points 1–10 and the tests to add. Owner, 2026-12-04: the two tests get "Check for Updates…" and one more `None`; written into point 5 and test 3. The reviewer made that change, added the missing doc comments (`UpdateWindow`'s variants, `UpdateNotice`'s fields, `open_window`'s start failure, `NoticeClick`, `Loupe`'s two fields, `CHECK_UPDATES_AT_STARTUP`) and set `docs/test-inventory.md` to 3451 passed, 0 failed (pw-loupe 1948 → 1962). No extra code review: one crate, six code files |
| 2026-12-04 | Done | `.\tools\check.ps1` all OK, no clippy warnings; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 4c7c030, files 62d5fb73…, unchanged during the run. Leftovers: the notice not shown in the preview and the taken-over startup check closed with the window → `known-limits.md`, "The check for a new version". `CHANGELOG.md` Added. Plan row UC2: awaiting the owner's hand check (above) |
| 2026-12-04 | Done | Owner's hand check: (1) with network "Checking for updates…" then up to date (0.9.0), (2) without network "Could not check for updates." with a reason, (3) the setting on: `update-check.txt` holds the start's time (1796402637, 17:43:57), unchanged after a second start the same day, no notice (no newer release exists, so the notice itself waits for one), (4) the setting off: no file written. All OK. Fix from the hand check (owner): the window opens in the middle of the program's window, still movable (`draw_update_window`: `pivot(CENTER_CENTER)` at `content_rect().center()`); `check.ps1` all OK, 3451 passed, no clippy warnings. Plan row UC2 done; README: the item moved from Planned to "What it does" |
