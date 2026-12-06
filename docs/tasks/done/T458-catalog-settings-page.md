# T458. Catalog: the Settings page Catalog (ADR 0030 K2d) — Done

- **Why:** ADR 0030 §5.2: the owner turns the catalog on and off and chooses the catalog folders on
  a page **Catalog** of the Settings window (K-Q22), a folder inside another is refused and one
  above others replaces them (K-Q23), a removed folder leaves the catalog at Save (K-Q24), and a
  damaged catalog can be set aside with **Start a New Catalog…** (K-Q27). Last of four tasks:
  T455 → T456 → T457 → T458; the owner's hand check of K2 (K-Q28, also K1's) follows it.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/catalog_shell.rs` (point 1: the page's draft);
  - `crates/rawstride/src/catalog_text.rs` (the page's texts);
  - `crates/rawstride/src/shell.rs` (`SettingsPage::Catalog`, `ALL` and its test);
  - `crates/rawstride/src/shell_text.rs` (the page's name in `settings_text`'s page match and its
    test: the name and the warning title are `&'static str`, as the other pages' names);
  - `crates/rawstride/src/lib.rs` (`pub use` of the new items);
  - `crates/rawstride/src/main.rs` (the page, its dialogs and Save);
  - `docs/glossary.md`;
  - `docs/test-inventory.md`.
- **Model:** Opus — more than four files, and Save changes a writer's state and queues its batch in
  one step. The fix after the review (log, 2026-12-06): Sonnet.
- **What:**
  1. **The page's draft** (`catalog_shell.rs`, plain Rust): `pub struct CatalogDraft` with `pub
     enabled: bool` and the rows (`pub struct DraftRoot { pub volume_key: String, pub label:
     Option<String>, pub letter: Option<char>, pub path: String }`), made by `pub fn
     CatalogDraft::new(enabled: bool, roots: &[RootRow]) -> CatalogDraft` (the rows in
     `RootRow`'s order) and kept apart from the stored rows, so Cancel changes nothing.
     - `pub fn add(&mut self, place: CatalogPlace) -> AddOutcome` with `pub enum AddOutcome {
       Added, AlreadyThere, Inside(String), Above(Vec<String>) }`, from T456's `nesting` over the
       rows: `Same` is `AlreadyThere` (nothing changes), `Inside(root)` is refused (nothing
       changes), `Above(paths)` changes nothing yet and is answered with the paths, `Separate`
       adds the row (sorted in as `roots()` sorts).
     - `pub fn replace(&mut self, place: CatalogPlace)`: removes the rows of the same key that lie
       under the place, then adds it (after the question of point 3).
     - `pub fn remove(&mut self, index: usize)` (an index out of range does nothing).
     - `pub fn changes(&self, stored: &[RootRow]) -> Vec<Change>`, rows compared by `(volume_key,
       path)`, in three groups: first a `RemoveRoot` for each stored row not in the draft that lies
       under **no** added row (so a narrowed or moved folder, stored `A` and added `A\x`, does not
       fail T455's `NestedRoot`); then an `AddRoot` (with label and letter) for each row not in
       `stored`; then a `RemoveRoot` for each remaining removed row (those under an added row, so
       a replaced child's images stay, T455 point 2, K-Q23).
  2. **The page** (`shell.rs`, `shell_text.rs`, `main.rs`): `SettingsPage::Catalog`, last in
     `ALL` (the page menu is built from `ALL`, so that is how the user reaches the page), named
     "Catalog" in `shell_text.rs`'s page match. Every `match` on the page in `main.rs` gets its arm:
     the bottom panel's Restore Defaults, the scroll ids (a new id), and the page bodies. The page's
     state lives in new `Loupe` fields beside `settings_keys`: the draft, the rows it was made from,
     the drives read at opening, and the line of point 4; they are cleared where `close_key_page`
     clears the page Keyboard Shortcuts' state (Save and Cancel). When the Settings window opens, the draft is made from
     `settings.catalog` and `CatalogShell::roots()` (T457: in `Open`, and in `Off` from an
     existing file, and in `InUse`; an error there: an empty list, and the error's text on the page
     only when no state line is shown, so one fault is not said twice); the drives are read (`read_drives()`), and in `Open`
     `see_volumes` is called with them (K-Q20). The page shows, top to bottom:
     - the check box **Use the Catalog** (`draft.enabled`);
     - one line for the catalog's state when it is not `Open` or `Off`: `catalog_error_text` of
       T457 (`InUse`, `Failed`) or `catalog_no_folder_text`; in `Failed` with `can_start_new`, the
       button **Start a New Catalog…** (point 4);
     - the heading **Catalog Folders**, and one row per draft row: the disk (its label, or the key
       when it has none) and its state from T456's `root_state` with the drives read at opening
       and `Path::is_dir` (`Connected(X)`: "on X:"; `NotConnected`: "not connected"; `Conflict`:
       "two disks have this disk's number: {letters}"; `NotFound(X)`: "not found on X:"), the path
       (`folder_on_letter` when connected, else the path from the volume's root), and a
       **Remove** button; "No catalog folders yet." when there are none;
     - the button **Add Folder…** (point 3);
     - the line "Catalog file: {path}, {size}" (`CatalogShell::path` and `file_size`, the size in
       MB of 1,048,576 bytes with one decimal), or "Catalog file: {path} (not made yet)" when it does not exist, or
       nothing without a path.
     While **Use the Catalog** is not ticked, or the state is `InUse`, `NoFolder` or `Failed`
     (where no change could be stored; K-Q26's second window included), the list's Remove
     buttons and Add Folder… are greyed (`add_enabled(false, …)`). Restore Defaults on this page (its own flag, as the other pages
     have, applied after the window) unticks Use the Catalog in the draft and leaves the list as
     it is.
     **Dialogs** follow the Settings window's own pattern for Add… (`pick_program`): a click sets a
     flag, and the folder dialog and the questions run after the window's closure, not inside it.
     The questions use a new helper in `main.rs` like `template_question` (Yes and Cancel, a
     Windows message box) with the title "Catalog" from `shell_text.rs`, and the button texts
     from `catalog_text.rs` ("Replace", "Start a New Catalog" and "Cancel"). The warnings use
     `show_warning` with that title.
  3. **Add Folder…:** the folder dialog (`pick_folder`, titled "Add a Catalog Folder"), then T456's
     `catalog_place`. A refusal shows a warning (`show_warning`, the title "Catalog") with one
     sentence per `PlaceRefusal`: `Network`: "{folder} is on a network drive. A catalog folder must
     be on a disk of this computer."; `NoKey`: "{folder} is on a disk without a serial number, so
     RawStride cannot recognise it again."; `NoLetter`: "{folder} is on a disk without a drive
     letter. Give the disk a letter in Windows' Disk Management first."; `Unreadable`: "{folder}
     could not be read: {detail}." A place whose key two of the drives read at opening share is
     refused too (K-Q21): "{folder} is on a disk that has the same number as another connected
     disk ({letters}). Disconnect one of them first." Then `draft.add`: `AlreadyThere`: nothing; `Inside(root)`:
     "{folder} lies inside the catalog folder {root} already."; `Above(paths)`: a question (Replace
     and Cancel) "{folder} holds {count} catalog folders. Replace them
     with {folder}?" with the count formatted in the same function (one: "holds the catalog folder
     {path}"), and Replace calls `draft.replace`. Folder texts in the messages are the full path the
     dialog gave.
  4. **Start a New Catalog…:** a question (Start a New Catalog and Cancel) "The catalog file is
     damaged. Keep it under a new name and start a new, empty catalog? The catalog folders were kept
     in the damaged file, so add them again; filling the new catalog reads every image again and
     can take hours." Its yes calls
     `CatalogShell::start_new` with today's local date, at once, not at Save. The date comes from
     a new `pub fn local_date_text(unix_seconds: i64, offset_seconds: i64) -> String` in
     `catalog_shell.rs` (`YYYY-MM-DD` of the day, the days since 1970 turned into a date with the
     usual civil-from-days arithmetic, no new dependency), called with the time now and
     `tasks::local_offset_seconds`, the offset the Tasks list uses; its answer is shown on the page: "The old catalog was kept as {file name}." or, when the
     rename failed, a sentence of its own: "The old catalog file could not be renamed: {detail}."
     (`{detail}` as T457 makes it, without its last `.`). The draft is made again from the new state.
  5. **Save:** `chosen.catalog` is set to `draft.enabled` before `save_settings_window(chosen)`,
     so it is saved as the other settings. After `save_settings_window`, in this order:
     - Draft on and state not `Open` (turned on now, or on but `InUse`, `NoFolder` or `Failed`
       since start or since a `poll`, so Save is how the owner tries again): `turn_on`; a state
       other than `Open` shows its text in a warning and in the Tasks list, and the folder changes are not queued (they are lost; the warning's text
       is enough, since the page shows the state when opened again).
     - Then, if the state is `Open` and the draft is on (just turned on, or on before):
       `write(draft.changes(&stored))` when there are changes, `stored` being the rows the draft
       was made from.
     - Turned off (on before): if the state is `Open`, the folder changes are queued first (so a
       removal made on the page is not lost); then `turn_off` in any state; its errors (T457:
       those of the batches answered while it closed, this one included) go to the Tasks list
       with `catalog_write_error_text`.
     The catalog steps run even when `settings.txt` could not be saved: the settings then apply
     until RawStride closes, as today, and `save_settings_window`'s warning says so.
     A `write` error goes to the Tasks list with `catalog_write_error_text`. Cancel throws the
     draft away. The answers of the queued batch come through T457's `poll`.
  6. **The texts** (`catalog_text.rs`, `docs/tasks/README.md` rule 13): every sentence above, each
     from one function with placeholders. **Glossary** (`docs/glossary.md`, section 6, "Metadata
     window, info and settings"): rows for Catalog (the Settings page), Use the Catalog, Catalog
     Folders, Add Folder… (on the page Catalog; the existing meaning of "Add…" is not changed),
     Start a New Catalog…, and "catalog folder" (a folder the owner chose whose images the catalog
     keeps; "root" in the code and the ADR).
- **Tests to add** (in `catalog_shell.rs`'s and `catalog_text.rs`'s test modules):
  1. `CatalogDraft::add`: each `AddOutcome`, with made-up `CatalogPlace`s; a row of another key is
     never `Inside` or `Above`.
  2. `replace` removes only the rows under the place of the same key and adds it.
  3. `changes`: an added row gives `AddRoot`, a removed one `RemoveRoot`, unchanged rows nothing;
     after a `replace`, the `AddRoot` comes before the `RemoveRoot`s; stored `A` removed and `A\x`
     added gives `RemoveRoot(A)` before `AddRoot(A\x)`.
  4. Through a `CatalogShell` on a temporary folder: a draft with two added folders on one made-up
     key, `write(changes)`, `poll` until answered; a new draft from `roots()` has both; removing
     one and writing again leaves one; then removing the stored `A` and adding `A\x` in one draft and
     writing gives no error and `roots()` shows `A\x`.
  5. The texts: each sentence of points 2–4 with its placeholders filled (checked with
     `contains`); the count of point 3 for one and for three folders.
  6. `local_date_text`: 0 gives `1970-01-01`; 951,782,400 (2000-02-29 00:00 UTC) gives
     `2000-02-29`; 1,798,761,599 with offset 0 gives `2026-12-31` and with offset 3,600 gives
     `2027-01-01`; a negative time gives a date before 1970 without a panic.
  7. The page list: `shell.rs`'s and `shell_text.rs`'s existing tests of `ALL` and the page names
     are extended with Catalog (the only change to existing tests).
  8. The refusal of a folder whose key two drives share (point 3) through a plain function in
     `catalog_shell.rs` over the drives and the place, tested with made-up `Drive`s. The page's
     greying is drawing; the hand check's point 6 shows it.
- **Not in this task:** the first index of a new catalog folder and the change check (K3, whose
  progress goes to the status line); a notice when a disk is connected (K3); the library's Catalog
  section, Locate Folder… and This Volume Moved to… (K6); deleting the catalog file (not in K2,
  K-Q25).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No string literal the user sees in drawing code (`docs/tasks/README.md` rule 13). No new
  dependency. `docs/tasks/README.md` rules 1–13.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
- **The owner's hand check after Done** (K-Q28, also K1's; the reviewer gives the steps):
  1. With no `%LOCALAPPDATA%\RawStride\catalog.sqlite`: RawStride started and closed, still no
     file.
  2. Settings ▸ Catalog: Use the Catalog ticked, two catalog folders added (one on a USB disk),
     Save; RawStride restarted: both kept, the file's size shown.
  3. The USB disk given another letter in Disk Management: after the library's Refresh, or when
     the page opens again, its row shows the new letter.
  4. Turned off, Save, turned on, Save: the folders are still there.
  5. A damaged copy: RawStride closed; `catalog.sqlite` (and any `-wal`, `-shm`) copied
     elsewhere as a backup; `catalog.sqlite` replaced by a text file renamed to that name;
     RawStride started: the Tasks list says the file is damaged and the folder tabs work; on the
     page, Start a New Catalog… keeps the text file as `catalog-damaged-<date>.sqlite`. The
     backup is put back afterwards if wanted.
  6. Two RawStride windows: the second's page says the catalog is in use, and its list is greyed.
  7. A network drive's folder and a folder inside a catalog folder are refused with their
     messages; a folder above one asks to replace it.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-06 | Blocked | Added (ADR 0030 K2, K-Q20–K-Q28 decided by the owner 2026-12-06) |
| 2026-12-06 | Blocked | Cold read: `shell_text.rs` was missing (`settings_text`'s page match has no wildcard; the page name and the warning title are `&'static str`): added to the files. Changed: every `match` on the page named; Restore Defaults' own flag; the draft's fields on `Loupe`, cleared with `close_key_page`; dialogs after the window's closure as `pick_program`; a new question helper with catalog buttons; `chosen.catalog` set before `save_settings_window` and the catalog steps after it, with each case of Save; a roots error not shown twice; `local_date_text` in `catalog_shell.rs` with tests; MB of 1,048,576 bytes; existing page-list tests extended |
| 2026-12-06 | Blocked | T457 done. Now waits for T459: catalog folders compared as Windows compares paths, before the page lets the user add them (owner, 2026-12-06). |
| 2026-12-06 | Open | T459 done: `catalog_place` now returns the folder with the disk's spelling, so the page adds each folder under one path. |
| 2026-12-06 | Ready for review | Added the Catalog settings page, folder draft and write ordering, and damaged-file recovery. All five checks passed, with 3608 tests passed, 135 ignored and 0 failed. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 5fbc8772c773a0bfbdcb5226a0bd74c93062b631`<br>`Tested state: files 7aa5c33ec6c32e242a1a19e7e1b6efea60055ebbb536200027442eced2864a76`<br>`Tested state at end:`<br>`Tested state: HEAD 5fbc8772c773a0bfbdcb5226a0bd74c93062b631`<br>`Tested state: files 7aa5c33ec6c32e242a1a19e7e1b6efea60055ebbb536200027442eced2864a76`<br>`Tested state: unchanged during the run` |
| 2026-12-06 | Open | Review: the reviewer's `.\tools\check.ps1` all OK (3608 passed, 135 ignored, 0 failed; `files 7aa5c33e…`, unchanged). An independent code review (one fresh agent, `reviewing.md` §6) found no bugs in the draft, its batches, Save or the window's lifecycle. **Sent back** (owner, 2026-12-06) for two points, the review's examples word for word:<br>**1. Rule 13:** "`_ if root.path.is_empty() => PathBuf::from(r"\")` puts a literal the user sees into drawing code. It is also inconsistent: a non-empty path on a disk that is not connected shows `Photos\2024` with no leading `\`, while the whole disk shows `\`. Example: a whole-disk folder on an unplugged USB disk shows "\", and a sub-folder on the same disk shows "Photos"." Fix: a new `pub fn catalog_folder_text(state: &RootState, path: &str) -> String` in `catalog_text.rs` (re-exported in `lib.rs`): `Connected(X)` gives `folder_on_letter`'s path; every other state the path from the volume's root with a leading `\` (`\Photos\2024`; the whole disk `\`). `draw_catalog_page` uses it and keeps no path literal. Sibling places checked: no other literal in the page's drawing code.<br>**2. Disk access per frame:** "Every frame calls `Path::is_dir` for each connected row and two `fs::metadata` calls in `file_size`. On a sleeping external hard disk the first call can stall the UI while the disk spins up." Fix: each row's `RootState` and the file text are worked out outside drawing and kept in new `Loupe` fields beside the page's other state (cleared in `close_key_page`): when the Settings window opens, after Add Folder… (`add` or `replace`), after Remove, and after Start a New Catalog…; `draw_catalog_page` only reads them. Sibling places checked: `root_state` with `Path::is_dir` and `CatalogShell::file_size` are the only disk reads in the page's drawing.<br>**Tests to add:** in `catalog_text.rs`'s test module, `catalog_folder_text` for `Connected('E')` (`E:\Photos\2024`), `NotConnected` (`\Photos\2024`) and the whole disk `""` with `NotConnected` (`\`). Point 2 is drawing; no new test, the hand check shows it. The files stay those of the task. **Model for the fix:** Sonnet (two points in named files, the functions and the test named, no design choice left).<br>Kept for Done, not to be fixed: (a) in `Off` a roots read error (only an older schema, none exists yet) leaves an empty, editable list → `known-limits.md`; (b) `see_volumes` only at opening, not after Start a New Catalog… or a Save that turns the catalog on → `known-limits.md`; (c) a narrowed folder (`A` to `A\x`) reads its images again, as point 1 requires → said at the hand check; (d) the one-folder question says "Replace it with" → accepted. |
| 2026-12-06 | Ready for review | The page now formats folder paths from the volume root when disconnected and refreshes the cached folder states and file text outside drawing. Added the folder path test. All five checks passed, with 3609 tests passed, 135 ignored and 0 failed. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 5fbc8772c773a0bfbdcb5226a0bd74c93062b631`<br>`Tested state: files e582e6615340438034eb5ec92930eb8d3e6356188ecf3ef55d174b6a4ec22f58`<br>`Tested state at end:`<br>`Tested state: HEAD 5fbc8772c773a0bfbdcb5226a0bd74c93062b631`<br>`Tested state: files e582e6615340438034eb5ec92930eb8d3e6356188ecf3ef55d174b6a4ec22f58`<br>`Tested state: unchanged during the run` |
| 2026-12-06 | Done | Reviewed: both points of the send-back fixed (`catalog_folder_text` in `catalog_text.rs` with its test; the rows' states and the file text worked out at opening, Add, Remove and Start a New Catalog…, read only by the drawing). The reviewer's `.\tools\check.ps1` all OK, 3609 passed, 135 ignored, 0 failed (`files e582e661…`, unchanged during the run). Leftovers: (a) and (b) of the review row in `known-limits.md`, "The catalog's folders (ADR 0030 K2)"; (c) in the K2 row of `plans/adr-0018-0025-steps.md`, for the hand check; (d) accepted. `CHANGELOG.md`: one line under Added. K2 awaits the owner's hand check. |
| 2026-12-06 | Done | The owner's hand check of K2 (and K1): points 1–6 and point 7's folder inside a catalog folder and folder above one OK; point 7's network drive not checked (no network drive at hand), in `known-limits.md` "The catalog's folders". |
