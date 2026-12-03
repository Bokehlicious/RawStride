# T418. Editor profiles: reading the export's `xmpMM:PreservedFileName` — Done

- **Why:** ADR 0029 step P4 (`docs/adr/0029-editor-profiles.md` §2.2, §2.3.2, P-Q26). An
  export is confirmed by its `xmpMM:PreservedFileName`. The value of an export in the image's
  folder is read with the folder's ordinary metadata read (it is a tab file, so it is in that
  read already); an export in a subfolder gets a small read of its own. This task reads the value
  in `pw-metadata`'s folder read and keeps it in the shell's metadata cache, with the read for
  the subfolder exports. Nothing uses it yet: T420 asks for it. Second of T417 → T418 → T419 →
  T420 → T421.
- **Crates:** `pw-metadata`, `pw-loupe`. **Files:** `crates/pw-metadata/src/lib.rs`,
  `crates/pw-metadata/src/worker.rs`, `crates/pw-metadata/tests/sidecar.rs`,
  `crates/pw-loupe/src/metadata.rs`, `crates/pw-loupe/src/main.rs` (its tests only: the
  `WorkerEvent::RatingsRead` literals, about lines 21752 and 21854), `docs/test-inventory.md`
  (the `pw-metadata` and `pw-loupe` rows and the task list at the top; changed by a script).
- **Model:** Opus — two crates, and the metadata worker's answers routed by request id (the
  README's "more than one crate" case).
- **What** (the line numbers are as of 2026-12-03 and only a guide):
  1. **The read** (`pw-metadata/src/lib.rs`):
     - `FolderValues` (about line 226) gets `pub preserved_names: HashMap<PathBuf, String>`, doc
       comment: "`XMP-xmpMM:PreservedFileName` from the image's rating file, when it has a
       value; other images are absent (ADR 0029 §2.3.2, P-Q26, T418)."
     - `read_folder_values` (about line 318) asks for one more column,
       `"-XMP-xmpMM:PreservedFileName"`, after `"-XMP-exif:DateTimeOriginal"`; column 5 (`cols.get(5)`)
       is taken with `trim()`, and kept when it is not empty and not `-` (the `-f` mark of a
       missing value). Its doc comment names the new value.
     - `read_ratings` is unchanged (it still returns only the ratings).
  2. **The event** (`pw-metadata/src/worker.rs`): `Event::RatingsRead` (about line 174) gets
     `preserved_names: HashMap<PathBuf, String>` after `capture_times`, doc comment as
     `capture_times`' ("… read in the same call (ADR 0029 §2.3.2, T418); empty when the read
     failed"). `Request::Read`'s answer (about line 1124) fills it from `values.preserved_names`,
     and the error answer with `HashMap::new()`. Every other construction or full destructuring
     of `Event::RatingsRead` in `pw-metadata` (the tests about lines 1581, 1742, 1751, 1787 and
     2868 use `..` or list the fields) gets the field only where it lists every field; the test
     `a_failed_read_gives_no_orientations` (about line 1785) also asserts
     `preserved_names.is_empty()` (the test starts about line 1781).
  3. **The cache** (`pw-loupe/src/metadata.rs`, `MetadataCache`), new fields with doc comments
     naming ADR 0029 §2.3.2 and T418:
     - `preserved: HashMap<PathBuf, Preserved>` (T417's type, which derives `Clone, Debug,
       PartialEq, Eq`; added to the `use pw_loupe::{…}` at the top of `metadata.rs`), by
       absolute path as the cache keys its files; a path not in it is `Unread`;
     - `export_reads: HashMap<RequestId, Vec<PathBuf>>`: the reads of subfolder exports in
       flight, each with its paths;
     - `pending_exports: Vec<PathBuf>`: the paths of `request_export_values` that wait for room in
       the worker's queue;
     - `preserved_changed: bool`: an entry of `preserved` was added, removed or given a
       different value since the last `take_preserved_changed` (writing the same value again
       does not set it).
  4. **Filled from the folder's reads** (`MetadataCache::apply`, about line 1922): the arm of
     the folder read (`load_request`) and the arm of `add_files`' reads (`added_reads`) take
     `preserved_names` too and give it to `mark_ready` (a new parameter): every path
     `mark_ready` makes `Ready` (the `added_reads` arm passes only its paths still `Loading`)
     gets `Preserved::Name(value)` when it has one, otherwise `Preserved::Absent`. The failures
     make every path they turn to `Error` `Absent`: `fail_loading` (about line 1041, called by
     `fail_read` and by `drain`) and `fail_added` (about line 715). A file made `Unsupported` in
     `begin` or `add_files` (its kind has no metadata support, so it is never read) gets
     `Absent` at once. The `capture_rereads` arm (about line 2022, with `..`) stays as it is and
     does not touch `preserved`.
  5. **Kept and forgotten:** a reload does **not** remove the entries (chain review: an export
     turned back to `Unread` would be hidden until the answer and the current image would
     move); `begin` marks every file `Loading` and reads it again, and its answer or failure
     overwrites the entry. When `absolute_files` fails in `begin` or `add_files` (no current
     folder), the paths it gives up get `Absent`, so no export stays hidden for want of a read.
     `prune` (about line 813)
     keeps only the entries whose path `keep` keeps, so the entries of subfolder exports (never
     tab files) are dropped too and become `Unread` (T420 asks for them again), and it removes
     the paths not kept from `pending_exports`; `forget_deleted` goes through `prune` already.
     A folder load without `reload` keeps the entries (the read answers again and overwrites
     them). `begin` (load or reload) leaves `export_reads` and `pending_exports` as they are.
  6. **The read of subfolder exports:**
     `pub fn request_export_values(&mut self, paths: Vec<PathBuf>, worker: &mut impl MetadataSubmit)`:
     the paths (already absolute: the caller makes them so; they are not made absolute here)
     that have an entry in `preserved`, wait in `pending_exports`, are in an `export_reads`
     entry, or are in the cache's `images` while still `Loading` (the folder read answers them)
     are left out, and so are repeats; a path whose kind has no metadata support
     (`!supports_rating`) gets `Absent` at once. The rest are sent with **one
     `worker.read_ratings(…)` per parent folder** (`read_folder_values` keys its answer by the
     file name, so two exports of the same name in two subfolders must not share a request):
     `Ok(id)` → `export_reads.insert(id, paths)`; `QueueFull` → appended to `pending_exports`;
     another error → each gets `Absent`. `poll` sends `pending_exports` the same way, per
     parent folder, when the queue has room (where it retries `pending_added`,
     `retry_pending_added`, about line 735). The answer, a new arm
     `if self.export_reads.contains_key(&id)` before the catch-all
     `WorkerEvent::RatingsRead { .. } => {}` (about line 2033), removes the entry; each of its
     paths gets `Name` or `Absent` from `preserved_names`, and a failed read makes every one of
     its paths `Absent` (also a path `prune` dropped meanwhile: the answer still sets it); the
     ratings, orientations and capture times of the answer are not used (these files are not
     tab files). A disconnected worker (`drain`, about line 943) makes the `export_reads` and
     `pending_exports` paths `Absent`. Doc comment: ADR 0029 §2.3.2
     ("an export in a subfolder gets a small read of its own"), T418.
  6a. **A read again:** `pub fn read_values_again(&mut self, paths: Vec<PathBuf>, worker: &mut
     impl MetadataSubmit)`: as `request_export_values`, but a path that has an entry is sent
     too (it is still left out when it waits, is in flight, or is a tab file still `Loading`);
     the entry is kept until the answer overwrites it, so nothing is hidden meanwhile. Doc
     comment: an export listed while its program was still writing it, or written again, is
     read again (chain review of T417–T421).
  7. **Two queries:** `pub fn preserved(&self, path: &Path) -> Preserved` (`Unread` when there
     is no entry) and `pub fn take_preserved_changed(&mut self) -> bool` (returns the flag and
     clears it).
- **Tests to add:**
  - `pw-metadata/tests/sidecar.rs` (Windows, ExifTool, as the T230 tests): an image whose sidecar
    holds `xmlns:xmpMM='http://ns.adobe.com/xap/1.0/mm/' xmpMM:PreservedFileName='IMG_1.ARW'`
    (given in `image_with_sidecar`'s `attributes`) is in `preserved_names` with `IMG_1.ARW`; an
    image whose sidecar has no such value and one without a sidecar are absent; the ratings of
    the same read are as before (one image rated in the same call).
  - `pw-metadata/src/worker.rs`: `a_failed_read_gives_no_orientations` extended as point 2 says.
  - `pw-loupe/src/metadata.rs` (with the module's `FakeSubmit`):
    - a folder read whose answer has a value for one path and none for another gives `Name` and
      `Absent`, and `take_preserved_changed` is true once, then false;
    - a path not read is `Unread`; an unsupported file (`a.png`) loaded is `Absent`;
    - a failed folder read makes its paths `Absent`;
    - `begin_reload` keeps the entries until its answer overwrites them; a load of another
      folder keeps them; `prune` drops the entries not kept; `read_values_again` sends a path
      that already has a value, keeps the value until the answer, and leaves out one in flight;
    - `request_export_values` (with absolute paths): sends one request with the paths not yet
      known, leaves out a path already `Name`, a repeat, a path in flight and a tab file still
      `Loading`; two paths of the same name in two folders go in two requests; its answer sets
      `Name`/`Absent`; a failed answer sets `Absent`; a full queue keeps the paths and `poll`
      sends them; a disconnected worker (`cache.drain(|| Err(TryRecvError::Disconnected), …)`,
      since `FakeSubmit::try_recv` only gives `Empty`) sets `Absent`; the answer changes no
      rating of the cache (`shown_rating` of the path stays `None`);
    - `prune` drops a subfolder export's entry (it becomes `Unread`) and its path in
      `pending_exports`; the same value written again does not set `preserved_changed`.
  Existing tests change only by the new field in their `WorkerEvent::RatingsRead` literals
  (`preserved_names: HashMap::new()`, in `metadata.rs` and `main.rs`), and the one assertion of
  point 2; stop and report if another existing test would have to change.
  `docs/test-inventory.md`: the `pw-metadata` integration-test and unit-test rows and the
  `pw-loupe` unit-test row (descriptions and counts), and T418 added to the task list at the top.
- **Accepted:** one unreadable file fails the whole folder read, as it does for the ratings
  today; then every file is `Absent` and the folder's exports are shown as their own images.
- **Not in this task:** using the value (T420); the commands (T419); the preview (T421). The
  ExifTool survey `docs/analyses/2026-12-02-exiftool-calls.md` is not changed: at Done the
  reviewer notes in the plan's ADR 0032 H1 row that `read_folder_values` has a sixth column, so
  H1's golden files cover it.
- **Rules:** `docs/tasks/README.md` rules 1–12. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. No new dependency. No write path changes; the safe write is not
  touched.
- **Done when:** `.\tools\check.ps1` is all OK (its ExifTool tests run the new sidecar test) and
  `git diff --stat` shows only the files above (and this task's file).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (ADR 0029 P4, second of T417 → T418 → T419 → T420 → T421). Waits for T417, its cold read and the chain review |
| 2026-12-03 | Blocked | Cold read: doable with the named files; every anchor checked (14 test literals in `metadata.rs`, two in `main.rs`, one full destructuring in `worker.rs`'s tests). Fixed: the failure hook is `fail_loading` (also reached from `drain`), not `fail_read`; `prune` drops subfolder exports' entries and their pending paths (asked again by T420); one request per parent folder, since the answer is keyed by file name; `begin` leaves the export reads alone; a tab file still `Loading` is not read twice; `preserved_changed` only on a real change; the answer arm and a late answer after `prune` defined; absolute paths from the caller; the disconnect test through `drain`; `Preserved`'s derives and import. Opus kept |
| 2026-12-03 | Open | T417 Done (35adf9a); `Preserved` is in `pw_loupe`'s re-export list. Anchors rechecked: the line numbers in **What** and the two `main.rs` literals are unchanged; `image_with_sidecar` is at `sidecar.rs` line 75. Cold read and chain review done (T417's log) |
| 2026-12-03 | Ready for review | Added the preserved file name to folder reads and worker answers, and cached the results for folder files and subfolder exports. Added ten cache tests and one Windows ExifTool integration test. `check.ps1` all OK on the rerun outside the sandbox with `LC_ALL`, `LC_CTYPE` and `LANG` set to `C` for the process. 3372 passed, 0 failed, 122 ignored. `Mode: ordinary`. `PW_TESTDATA: set`. At start and end, `Tested state: HEAD d6e16d3b586adbe352820a56407ffd081a19e536` and `Tested state: files 2b0280bba70abcb41baedddaceb63c935a9f96ca1d8575d41c0d23699b8512dd`. `Tested state: unchanged during the run`. |
| 2026-12-03 | Done | Reviewed: points 1–7 and every listed test as written; the answer routing in `apply` (each arm guarded by its own request id, the export arm before the catch-all), every way out of `Unread` (answer, `drain`, a refused send, `prune`), and one request per parent folder against `read_folder_values`' match by file name. `docs/test-inventory.md` (by the agent, checked): `pw-loupe` 1903 → 1913, `sidecar.rs` 9 → 10, total 3361 → 3372. Reviewer's `.\tools\check.ps1` (ordinary, `PW_TESTDATA` set, same `files` state as the agent's run): all five steps OK, 3372 passed, 122 ignored, 0 failed; warning lines only the incremental cache's hard-link notice. Independent review (one fresh agent, owner's yes): no bugs; four notes, none changed: `absolute_files`' failure keys `Absent` by the path as given (as the task says; the callers pass absolute paths), `poll` resends waiting exports without the filters again (harmless, the last answer wins), the doc comment of `read_values_again` names T418 rather than the chain review, and no test of `add_files` with a failed `absolute_files` (not asked for). Left over: none; the plan's H1 row (order 10a) notes `read_folder_values`' sixth column. No change-log line (nothing a user sees yet) |
