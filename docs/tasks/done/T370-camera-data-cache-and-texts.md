# T370. ADR 0023 A2a: the All Camera Data reads, their cache and texts — Done

- **Why:** ADR 0023 §2.2–§2.4 and A-Q2, A-Q7, A-Q11, A1-Q3, A2-Q2–A2-Q5 (answered by the owner,
  ADR 0023 §3, §3.1). T369 reads every tag of a file on the metadata worker
  (`MetadataWorker::read_camera_data`, `WorkerEvent::CameraDataRead`, `pw_metadata::CameraData`).
  This task asks for those reads by T103's rules, keeps the answers and makes the texts and the
  search and copy of the rows, all in `pw-loupe` and tested without drawing anything. T371 draws
  the section. The second task of the chain T369 → **T370** → T371.
- **What the reviewer checked (2026-11-29, a code read):**
  - `crates/pw-loupe/src/focus_point.rs` (T368), **the model**: `FocusPoints` asks for the reads
    of the images shown (`request(paths, now, send)`) after `INSPECTOR_READ_DELAY` (200 ms,
    `inspector.rs` about line 18) with `INSPECTOR_POLL_INTERVAL` (100 ms) while a read is in
    flight, keeps the answers (`answered`), fails the reads in flight when the worker stops
    (`fail_in_flight`), and its tests use a `Reads` fake with queued `send` answers. Unlike it,
    this cache has **one** read in flight at most (A-Q2), keeps **64** answers (A-Q11) and checks
    the file's stamp.
  - `crates/pw-loupe/src/histogram.rs`: `FileStamp` and `file_stamp(path)` (about lines 247–262,
    exported by `pw_loupe`); `HistogramInspector::has_fresh` (about line 568, a kept result whose
    stamp differs from the file's is read again, checked when the image becomes the current one)
    and `folder_loaded` / `folder_reloaded` (about lines 745–772: another folder or a reload
    empties the kept results; a read in flight stays in flight). Unlike the histogram (U7c-Q7),
    the camera data **is** read again after RawStride's own write (A2-Q5: the file's embedded XMP
    rows change).
  - `crates/pw-loupe/src/metadata.rs`: `MetadataSubmit` (about line 27, with
    `read_focus_point`), its `impl` for `MetadataWorker` (about line 82) and the tests'
    `FakeSubmit` (about line 2183); the field `focus_points: FocusPoints` (about line 402);
    `fail_in_flight` called when the worker stops (about line 813, next to the inspector's
    `message`); `focus_point` / `focus_point_request` (about lines 1058–1070), the model of this
    task's two methods; `inspector_written(&path)` (about line 1537, called three times in `apply`,
    after a rating, an orientation and an edit or template write); `begin_load` and
    `begin_reload` (about lines 485–496) call the private `begin(files, worker, reload)` (about
    line 509), where `reload || !files.iter().any(|path| self.inspector.is_image(path))` empties
    the inspector (about line 538); `apply`'s arm `WorkerEvent::CameraDataRead { .. } => {}` added by T369;
    `submit_error(error) -> String` (about line 1897).
  - The texts' model: `info_panel.rs`'s `PanelText` and `panel_text` (about lines 485–515:
    `"Reading metadata …"`, `"The metadata could not be read: {error}"`); `inspector_text.rs`.
    Module declarations of the shell's own modules are in `main.rs` (about lines 160–180,
    `mod focus_point;`).
  - Items that only T371 uses get `#[cfg_attr(not(test), allow(dead_code))]` with the comment
    `// Used by T371.`, as `metadata.rs` does (about line 278); T371 removes them.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/camera_data.rs` (new),
  `crates/pw-loupe/src/camera_data_text.rs` (new), `crates/pw-loupe/src/metadata.rs`,
  `crates/pw-loupe/src/main.rs` (only the two `mod` lines), `docs/glossary.md`,
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — a read cache with a delay, one read in flight, stamps, folder changes and
  writes (a state machine, README "Model").
- **What:**
  1. **The texts** (new module `camera_data_text.rs`, rule 13; `mod camera_data_text;` in
     `main.rs`):
     ```rust
     pub(crate) enum CameraDataText {
         /// The section's title.
         Section,
         /// While a read waits or runs (A2-Q4).
         Reading,
         /// The read failed; holds the reason (A2-Q4, A-Q9).
         ReadError(String),
         /// A search that matches no row (A2-Q2).
         NoMatch,
         /// The search box's hint.
         SearchHint,
         /// The Copy button (A-Q7, A2-Q3).
         Copy,
     }
     pub(crate) fn camera_data_text(text: &CameraDataText) -> String
     ```
     giving `All Camera Data`, `Reading camera data …` (the ellipsis after a space, as `Reading
     metadata …`), `The camera data could not be read: {reason}`, `No tags match the search.`,
     `Search`, `Copy`; and
     - `pub(crate) fn camera_value_text(value: &CameraValue) -> String`: `Text` as it is; `List`
       its parts joined with `, ` (A1-Q3); `Binary(n)` → `(binary data, {n} bytes)` with the
       number's digits as they are (A-Q6);
     - `pub(crate) fn camera_group_heading(name: &str, rows: usize) -> String` →
       `{name} ({rows})`, for example `Sony (110)` (A2-Q1);
     - `pub(crate) fn camera_copy_line(group: &str, name: &str, value: &str) -> String` →
       `{group} {name}: {value}` (A-Q7), with every line break in `value` (`\r\n`, `\n`, `\r`)
       replaced by one space, so each tag stays one line.
     Without ExifTool the worker's answer is its `unavailable()` text, the same reason the
     Metadata section shows (A-Q9, read by the owner on 2026-11-29 as "the same reason"); it is
     shown with `ReadError` (`The camera data could not be read: …`).
  2. **The rows shown** (in `camera_data.rs`, pure functions):
     ```rust
     pub(crate) struct ShownRow { pub name: String, pub value: String }
     pub(crate) struct ShownGroup { pub name: String, pub heading: String, pub rows: Vec<ShownRow> }
     pub(crate) fn shown_groups(data: &CameraData, search: &str) -> Vec<ShownGroup>
     pub(crate) fn copy_text(groups: &[ShownGroup]) -> String
     ```
     `shown_groups` keeps the groups' and rows' order; `value` is `camera_value_text`. The
     search (A2-Q2, A-Q7) is the text trimmed; empty matches every row; otherwise a row matches
     when its name or its value text contains it, compared after `to_lowercase()` on both. A
     group without a matching row is left out; `heading` is `camera_group_heading` with the
     number of its matching rows. `copy_text` is every row of `groups` as `camera_copy_line`,
     joined with `\n`, without a last line end (A2-Q3: collapsing a group in the section does not
     change what is copied; T371 passes every shown group).
  3. **The cache** (new module `camera_data.rs`; `mod camera_data;` in `main.rs`):
     ```rust
     /// What is known of one image's camera data (ADR 0023 A2).
     #[derive(Clone, Debug, PartialEq)]
     pub(crate) enum CameraAnswer {
         Read(std::sync::Arc<pw_metadata::CameraData>),
         Failed(String),
     }
     #[derive(Debug, Default)]
     pub(crate) struct CameraDataCache { … }
     ```
     with
     - `pub(crate) fn answer(&self, path: &Path) -> Option<&CameraAnswer>`: the kept answer of
       `path` (also while it is read again), `None` while there is none (the section says
       "Reading camera data …");
     - `pub(crate) fn request(&mut self, paths: &[&Path], now: Instant, send: impl
       FnMut(PathBuf) -> Result<RequestId, SubmitError>) -> Option<Duration>`: `paths` are the
       images whose section is open and shown in this frame (none, or the inspector's and the
       preview's, A2-Q5; the same path twice counts once). `RequestId` and `SubmitError` are
       `pw_metadata`'s (as `focus_point.rs` line 7 imports them), not the `import_worker` types
       `pw_loupe` also exports under those names. Rules:
       - **A path that was not in the last call's `paths`** (it has just become shown) whose kept
         answer's stamp differs from `file_stamp(path)` now is **due** again (A2-Q5) and **its
         kept answer is dropped**, so the section says "Reading camera data …" instead of
         showing another version of the file (T103: an answer is never shown for another image;
         a file replaced under the same name is another image). Only after `written` (RawStride's
         own write, below) does the old answer stay shown until the new one comes; a kept
         `Failed` answer of a **read error** (the worker's `Err`) is due again too, while one
         kept for a stopped worker (`Stopped`, `fail_in_flight`) is not (as `FocusPoints`'
         `retry_on_return`, `focus_point.rs` about lines 104 and 138). A path without a kept
         answer is due. The stamp of a path that **stays** shown is not checked again: a file
         changed by another program while it is shown keeps its rows until it is shown anew or
         the folder is reloaded, as the histogram (U7c-Q3); a known limit, listed at Done.
       - A due path is sent after it has been shown and due for `INSPECTOR_READ_DELAY` (its
         waiting time starts at the first `request` call in which it is shown and due, also after
         `written`; a path that leaves `paths` before that is forgotten, as `FocusPoints` does),
         **only while no read is in flight** (A-Q2: one at a time, for any path), the paths in
         the order given. The file's stamp is taken just before the send and kept with the answer.
       - `Err(SubmitError::QueueFull)`: no further path is tried in this call, and the call asks
         for a frame after `INSPECTOR_POLL_INTERVAL`; `Err(SubmitError::Stopped)` keeps
         `Failed(submit_error(SubmitError::Stopped))` for the path (`submit_error` in
         `metadata.rs` about line 1897 becomes `pub(crate)`).
       - Returns `Some(Duration::ZERO)` when an answer was kept since the last call (any answer,
         a `Failed` one included, also one kept inside this call; the section was drawn before
         it), else `Some(INSPECTOR_POLL_INTERVAL)` while a read is in flight or after
         `QueueFull`, else the shortest rest of the waiting paths' delays, else `None`.
     - `pub(crate) fn answered(&mut self, id: RequestId, result: Result<CameraData, String>)`:
       an `id` that is not the one in flight is ignored; otherwise the answer is kept for its
       path (`Read(Arc::new(data))` or `Failed(reason)`), replacing that path's older answer,
       **also when the path is no longer shown** (it may be shown again; T103's "old answers
       discarded" means an answer is never shown for another image). At most **64** answers are
       kept (A-Q11), `Failed` ones included; a replaced answer becomes the newest; when there are
       more, the oldest one whose path is not in the last `paths` goes.
     - `pub(crate) fn fail_in_flight(&mut self, reason: &str)`: the worker stopped; the read in
       flight is kept as `Failed(reason)` (not read again, above).
     - `pub(crate) fn written(&mut self, path: &Path)`: RawStride wrote to `path` (A2-Q5; called
       after every write answer, also a failed one: a read too many is harmless): its kept answer
       is due again (read after the delay if it is shown; otherwise when it becomes shown). **When
       a read of `path` is in flight**, its answer is kept when it comes and the path stays due,
       so it is read once more after it (the answer may predate the write). The old answer stays
       shown until the new one comes.
     - `pub(crate) fn folder_loaded(&mut self, files: &[PathBuf], reload: bool)`: another folder
       (no kept or shown path is in `files`) or a reload (ADR 0026 §3.1) empties the kept answers,
       the waiting paths and the last `paths` (so the next call treats every path as newly shown);
       a read in flight stays in flight, so a second one is not sent before it is back (as
       `HistogramInspector::folder_loaded`), but **its answer is not kept** (it was asked before
       the reload or for the other folder). The same folder loaded again without `reload` changes
       nothing.
     - `pub(crate) fn forget(&mut self, keep: impl Fn(&Path) -> bool)`: drops every kept answer
       and waiting path for which `keep` is false, and marks a read in flight for such a path so
       its answer is not kept (a deleted file, or one that leaves the folder; a file that comes
       back under the same name is read anew, as `follow_disk_changes` promises).
  4. **`MetadataCache`** (`metadata.rs`): `MetadataSubmit` gets `fn read_camera_data(&mut self,
     image: PathBuf) -> Result<RequestId, SubmitError>;` (doc: "Every tag of one image (ADR 0023
     A1)"), implemented for `MetadataWorker` with `MetadataWorker::read_camera_data` and for
     `FakeSubmit` as its `read_focus_point` is. A field `camera_data: CameraDataCache`;
     `apply`'s arm becomes `WorkerEvent::CameraDataRead { id, result, .. } =>
     self.camera_data.answered(id, result)`; where the worker's stop calls
     `self.focus_points.fail_in_flight()`, also `self.camera_data.fail_in_flight(&message)` (the
     same text the inspector's read gets there: `message` in `drain`'s `Disconnected` arm, about
     line 774); next to each of the three `self.inspector_written(&path)` (after `RatingWritten`,
     `OrientationWritten` and `EditsWritten`, which also answers template writes),
     `self.camera_data.written(&path)`; in the private `fn begin(files, worker, reload)` (about
     line 509, called by `begin_load` and `begin_reload`), next to the inspector's emptying
     (about line 538), `self.camera_data.folder_loaded(&files, reload)` (the absolute `files`);
     in `prune(keep)` (about line 711) `self.camera_data.forget(&keep)` and in
     `forget_deleted(files)` (about line 1431) `self.camera_data.forget(|path|
     !files.iter().any(|file| file == path))`.
     `FakeSubmit` gets `camera_reads` and `camera_responses` as its `focus_reads` and
     `focus_responses` (about line 2200), also in `FakeSubmit::new`. Two methods:
     ```rust
     /// The camera data answer for a path whose All Camera Data section is shown (ADR 0023 A2).
     pub fn camera_data(&self, path: &Path) -> Option<&CameraAnswer>
     /// Ask for the shown sections' camera data and return when to repaint (ADR 0023 A-Q2).
     pub fn camera_data_request(&mut self, paths: &[&Path], worker: &mut impl MetadataSubmit) -> Option<Duration>
     ```
     (`Instant::now()` as `focus_point_request` does). Nothing in `main.rs` calls them yet
     (T371): mark them, **`MetadataSubmit::read_camera_data`** (only `camera_data_request`
     calls it) and the items of points 1–3 that nothing but the tests uses, as above.
  5. **The glossary** (`docs/glossary.md`, rule 13): a row "All Camera Data, Reading camera
     data …, The camera data could not be read: {reason}, No tags match the search., Copy" (the
     section of the inspector and the preview with every tag ExifTool reads in the image file,
     ADR 0023; added by T370) next to the preview's and inspector's section rows (Histogram,
     Clipping, Focus marking, about lines 265–268); and the existing row "Search" (about line
     132, the command bar's hint) extended with "also the hint of the All Camera Data
     section's search box (ADR 0023 A2-Q2)". The
     search covers names and values only, not the group names (A-Q7: "over name and value").
- **Tests to add:**
  - `camera_data_text.rs`: every `CameraDataText` gives the text of point 1; `camera_value_text`
    of `Text("1/250")`, `List(["derived", "saved"])` → `derived, saved`, `Binary(578292)` →
    `(binary data, 578292 bytes)`; `camera_group_heading("Sony", 110)` → `Sony (110)`;
    `camera_copy_line("Sony", "FocusMode", "AF-C")` → `Sony FocusMode: AF-C`.
  - `camera_data.rs`, rows: an empty or blank search keeps every group and row; `focus` matches
    `FocusMode` (name) and a value `Focus Area` in another group, and the heading counts only the
    matching rows; `AF-C` matches a value in any case (`af-c`); a group without a match is left
    out; no match gives no groups; a `List` value matches on its joined text; `copy_text` of two
    groups gives one `{group} {name}: {value}` line per row, in order, joined with `\n`, no last
    line end.
  - `camera_data.rs`, cache (a `Reads` fake as `focus_point.rs`'s tests, with a real temporary
    file where a stamp matters, as `histogram.rs`'s tests make them): nothing is sent before 200
    ms, one send after; a second shown path is not sent while the first is in flight and is sent
    after `answered`; an answer for another `id` is ignored; a path left before 200 ms is not
    sent; `QueueFull` sends nothing more in that call and tries again in the next, `Stopped`
    keeps `Failed` and returns `Duration::ZERO`; an answer for a path no longer shown is kept and
    shown when it comes back, without a new read; a read error's `Failed` is read again when its
    path comes back, a `Stopped` one is not; **a file changed on disk** (written again with
    another length, as `histogram.rs`' test about line 1797 does) while its path was not shown is
    read again when it is shown again, the old answer shown meanwhile; an unchanged real file is
    not read again; `written` of a shown path gives a new read 200 ms after the next call;
    `written` while that path's read is in flight gives one more read after its answer; the same
    path twice in `paths` is sent once; with two waiting paths the shorter rest is returned;
    `folder_loaded` with other files empties the answers, with the same files keeps them, with
    `reload` empties them, and a read in flight then still blocks a second send until it
    answers, its answer not kept; the 65th answer drops the oldest, but not one of the shown
    paths, and a replaced answer counts as the newest; `fail_in_flight` keeps `Failed` with the
    reason; a changed file's kept answer is gone (`answer` gives `None`) when its path is shown
    again, while after `written` the old answer stays until the new one; `forget` drops the
    answers of the paths it refuses and the answer of such a path's read in flight;
    `camera_copy_line` with a value holding `\n` and `\r\n` gives one line.
  - `metadata.rs` (with `FakeSubmit`, as T368's `focus_point_request_and_answer_use_the_requested_path`
    about line 2037): `camera_data_request` sends `read_camera_data` for the path after the delay,
    and a `CameraDataRead` event through `apply` makes `camera_data(path)` give `Read`; a
    `RatingWritten`, an `OrientationWritten` and an `EditsWritten` event for the path each make it
    due again; `begin_load` with other files and `begin_reload` empty the camera answers;
    `forget_deleted` of the path drops its answer; the worker's stop (`Disconnected` in `drain`)
    keeps `Failed(message)` for the read in flight.
- **Not in this task:** drawing the section, the search box, the group's collapse, the Copy
  button, the settings keys and calling `camera_data_request` from `main.rs` (T371); Info's rows
  (T372).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13 (the texts only in
  `camera_data_text.rs`). No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only
  the files above (the two new files untracked).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Blocked | Added (ADR 0023 A2, A-Q2, A-Q7, A-Q11, A1-Q3, A2-Q2–A2-Q5); waits for T369. |
| 2026-11-29 | Blocked | Cold read: doable with the named files; names and lines checked. Worked in: the folder hook is in the private `begin` (not `begin_load`), the stop message's place, `submit_error` made `pub(crate)`, `pw_metadata`'s `RequestId`/`SubmitError`, `FakeSubmit`'s new fields; only a read error's `Failed` is read again (as `FocusPoints`), not a stopped worker's; `written` during a read in flight reads once more after it; `written`'s delay starts at the next call; `folder_loaded` also forgets the last paths and drops the answer of the read in flight; eviction (replaced = newest, `Failed` counted), `Duration::ZERO` for any kept answer, a path twice counted once, `QueueFull` stops the call; tests for these and a changed file's length; "Copy" and "Search" as new glossary rows; the search covers names and values only (A-Q7). |
| 2026-11-29 | Blocked | Chain review (T369–T372): worked in here: a changed file's kept answer is dropped when it is shown again (only RawStride's own write keeps the old one shown), and a `forget` hook from `prune` and `forget_deleted`, so an old file's rows are never shown for another file under the same name; `read_camera_data` among the dead-code marks; tests of the wiring (loads, reload, the three writes, the worker's stop, deletes); a line break in a value made a space in Copy; the glossary's place and the existing "Search" row. Known limit: a file changed by another program while it stays shown keeps its rows until shown anew (as the histogram). |
| 2026-11-29 | Open | T369 Done; cold read and chain review already in the log. |
| 2026-11-29 | Ready for review | Added delayed camera data reads, the cache, search and copy, English texts, and 23 tests. Followed the A2-Q5 amendment for external changes: drop the old answer when the path returns. All five check steps passed. |
| 2026-11-29 | Done | Reviewed: matches points 1–5 and every test listed (the changed-file test follows point 3, the answer dropped when shown again, not the test list's "old answer shown meanwhile"). `check.ps1` all OK (3082 passed, 0 failed, 118 ignored; no clippy warnings). One crate and seven files, so no extra review. The agent also corrected the test inventory's header total (left at 3053 at T369's Done) and its sentence on `pw-loupe`'s test targets. Leftover: a file changed by another program while shown keeps its rows, in `known-limits.md` (All Camera Data). |
