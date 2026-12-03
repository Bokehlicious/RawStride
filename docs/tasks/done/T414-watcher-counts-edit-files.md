# T414. Editor profiles: the folder watcher counts the edit files — Done

- **Why:** ADR 0029 step P3 (`docs/adr/0029-editor-profiles.md` §2.3.1, P-Q23). The folder
  watcher (ADR 0026) counts only a change to a file `is_listed` lists, so a new or changed `.dop`
  starts no listing and an image's "edited" mark would wait for Reload Folder. DxO PhotoLab
  writes its `.dop` about 2 s after its export (ADR 0029 §1.1 row 6), so the export would show
  without the edit. With this task a file whose name ends in an active profile's edit file
  suffix counts as a change too; T415 reads the names again at each watch event.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/watcher.rs`,
  `crates/pw-loupe/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the watcher's thread: a value shared between the owner's side and the
  thread (the README's concurrency case).
- **What:**
  1. **`counts_as_change(buffer: &[u8], byte_count: usize, suffixes: &[String]) -> bool`**
     (`watcher.rs`, about line 314): a record's name counts when `crate::is_listed` lists it, as
     today, **or** when its extension (`Path::extension`, compared without regard to ASCII case)
     is one of `suffixes` (lower case, as T413's `watched_suffixes` gives them). Everything
     else (0 bytes, an unreadable record, the walk over the records) is unchanged. The doc
     comment names ADR 0029 §2.3.1, P-Q23 and T414. A RawStride temporary name
     (`.pwtmp-`, `.pwbak-`) never ends in a suffix the companion rule allows, so nothing more
     is needed for them.
     The comments that say only listed files count are brought in line: the module comment
     (line 7) and `start_read`'s (about lines 736–737).
  2. **The shared suffixes.** A type alias beside `Wake` (about line 60):
     `type Suffixes = Arc<Mutex<Vec<String>>>;`, added to both `sys` modules' `use super::{…}`
     lists (about lines 477 and 1189). `FolderWatcher` gets a field `suffixes: Suffixes` (empty
     at `start`), and
     **`pub fn set_suffixes(&mut self, suffixes: Vec<String>)`**: replaces the list (the lock
     taken with `unwrap_or_else(PoisonError::into_inner)`, as `call_wake` does). It does not
     block on the thread, sends nothing and starts no listing: it applies to the notifications
     read after it. Without a thread it is stored and has no effect.
     `sys::Running::start` takes a `Suffixes` clone as a fourth argument (the non-Windows `start`
     too, as `_suffixes`), which `WatchThread` keeps in a new field `suffixes: Suffixes` (its
     struct about lines 840–863, its literal about lines 631–645); where the completion is
     counted (about line 1149, `None => Ok(counts_as_change(…))`), the guard is bound to a
     variable of its own just before that call and dropped right after it, and the list passed
     as a slice. The lock is never held across a Windows call, a send or `wake`.
  3. **`main.rs`:**
     - where the watcher is started (about line 17094,
       `let folder_watcher = FolderWatcher::start(…)`): `let mut folder_watcher`, then
       `folder_watcher.set_suffixes(watched_suffixes(&settings.external_programs));` (T413's
       function, imported in the `use pw_loupe::{…}` list) before it is put into the app;
     - after Save in the Settings window (about line 2920, right after
       `self.save_settings_window(chosen);`):
       `self.folder_watcher.set_suffixes(watched_suffixes(&self.settings.external_programs));`.
     Nothing else in `main.rs` changes; a watch event for a `.dop` arrives as any `Changed` does
     and is handled as today (T415 makes the names follow it).
- **Tests to add** (`watcher.rs` tests, beside the `counts_as_change` tests about line 1340, with
  the module's own `records(&[…])` helper that builds `FILE_NOTIFY_INFORMATION` records):
  - a record named `IMG_1.ARW.dop` counts with `suffixes = ["dop"]` and does not with `[]`;
  - `IMG_1.ARW.DOP` counts with `["dop"]` (case);
  - `IMG_1.dop.txt` and `dop` (no extension) do not count with `["dop"]`;
  - a record list of `notes.txt` then `IMG_1.ARW.dop` counts with `["dop"]` (the second record);
  - every existing `counts_as_change` call in the tests gets `&[]` as its third argument and
    keeps its assertion (no existing test changes otherwise);
  - `set_suffixes` on a watcher started with a no-op wake (`FolderWatcher::start(Box::new(||
    ()))`) stores the list: a test reads it back through a `#[cfg(test)]` accessor
    (`fn suffixes(&self) -> Vec<String>`) after two calls, the second replacing the first.
  `docs/test-inventory.md`: the `pw-loupe` unit-test row (about line 21: the description and the
  count) and T414 added to the task list at the top (line 3).
- **Not in this task:** reading the names again on a watch event, the marks and the View
  setting (T415); the inspector (T416). An export subfolder is not watched (ADR 0029 §2.3.1).
  The quiet moment and the rest of the watcher are unchanged.
- **Rules:** `docs/tasks/README.md` rules 1–12. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (ADR 0029 P3, second of T413 → T414 → T415 → T416). Waits for T413 |
| 2026-12-03 | Blocked | Cold read: doable with the named files; every anchor matched the code. Added: the `Suffixes` alias and its imports in both `sys` modules, `WatchThread`'s field and literal, the guard bound and dropped around the one call, the two comments that say only listed files count. Opus kept (the watcher's thread). Waits for T413 |
| 2026-12-03 | Open | T413 Done (4509978); `watched_suffixes(&[ExternalProgram]) -> Vec<String>` as this task uses it. Cold read above, chain review in T413's log; the anchors checked again (`watcher.rs` lines 60, 314, 1149; `main.rs` lines 2920, 17094) |
| 2026-12-03 | Ready for review | The watcher counts active editor profiles' edit file suffixes. The shell sets the suffixes at startup and after Settings Save. Five watcher tests added. `check.ps1`: all OK (3335 passed, 122 ignored, 0 failed). `Mode: ordinary`, `PW_TESTDATA: set`. Start and end: `Tested state: HEAD fe5d9addab7666f74d492fb09f309940ce9cd921`, `Tested state: files 910c645afbfb5ca514e18723519bc0735acb4d2750accbf164b07f21f955f856`. `Tested state: unchanged during the run`. |
| 2026-12-03 | Done | Review: points 1–3 and every test as written; `counts_as_change` takes `is_listed` or an extension equal to a suffix without ASCII case; the lock is bound and dropped around that one call only, never across a Windows call, send or wake; `set_suffixes` sends nothing and starts no listing; both `sys` modules take the fourth argument; `main.rs` sets the suffixes at startup and after Save (the only place `external_programs` changes; `self.settings` is replaced before the file is written, so a failed save still applies the list); no panic path outside tests; `git diff --stat` only the named files; `docs/test-inventory.md` 3330 → 3335 and the `pw-loupe` row 1872 → 1877. Not blocking: the `Suffixes` alias has no doc comment of its own, unlike `Wake`. Reviewer's `.\tools\check.ps1`: Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD fe5d9ad, files 910c645a…, unchanged during the run; fmt, personal data, audit, test, clippy all OK, no `^warning` lines. Leftovers: none (T415 reads the names again on a watch event). No change log line: nothing a user sees changes until T415 shows the marks |
