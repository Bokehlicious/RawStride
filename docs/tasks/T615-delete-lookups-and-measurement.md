# T615. ADR 0030 K9: the delete's lookups on the window thread, and its measurement — Blocked: waits for its cold read

- **Why:** ADR 0030 K-Q153 and K-Q154 (owner, 2026-12-18): Delete over every marked image has no
  cap, and Delete Rejected in All Photos acts on the whole archive. Split from T612 (owner,
  2026-12-19, K-Q161): T612 makes the worker read each folder once; this task makes the window
  thread's lookups of a delete linear in their inputs (K-Q165 for the pending-write check),
  shortens the confirmation's list of partners (K-Q168), and measures the delete (K-Q169,
  K-Q170). Chain: T602 → … → T607 → T612 → T615 (this task) → T608 → … → T613.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:**
  `crates/rawstride-metadata/src/recycle.rs` (the stand-in, point 5),
  `crates/rawstride/src/deletes.rs`, `crates/rawstride/src/deletes_text.rs`,
  `crates/rawstride/src/moves.rs`, `crates/rawstride/src/metadata.rs`,
  `crates/rawstride/src/ratings.rs`, `crates/rawstride/src/orientations.rs`,
  `crates/rawstride/src/lib.rs` (exports only), `crates/rawstride/src/main.rs`, `tools/check.ps1`
  (the skipped list), `docs/test-inventory.md`.
- **Model:** Opus — more than one crate, the delete's state machine, and a measurement.
- **What:** (find functions by name; line numbers move)
  1. **Each lookup keeps the comparison it has today.** A rewritten lookup is keyed by the kind
     it compares with now:
     - **exact** (`Path` equality), keyed by `PathBuf`/`&Path` (never a `String` from `display()`
       or `to_string_lossy()`): `DeleteBatch::sent`, `skip`, `answered`; `partners_of`;
       `image_folders`; `MetadataCache::forget_deleted`; the capture batch's rows in
       `MetadataCache::is_pending`;
     - **`same_path`** (each component, the prefix and root included, as
       `to_string_lossy().to_lowercase()`), keyed by one helper in `deletes.rs`,
       `same_path_key(path) -> Vec<String>` holding exactly the strings `same_path` compares,
       exported in `lib.rs`: `plan_delete`; `DeleteBatch::finish` (`contains_path`);
       `UndoMoves::forget_deleted`, both passes; the filter of the tabs' files in `deletes_done`;
       `still_rejected`. `same_path` itself is not changed.
     Where a lookup takes the first entry that also passes a state test (`sent`, `skip`,
     `answered`), or the first match (`partners_of`, `still_rejected`'s `tab_path`), the map keeps
     every entry of a path in order (a list of indexes), so the same entry is found as today.
  2. **Linear lookups:**
     - `deletes.rs`: `plan_delete` (today every file against every kept file); `sent`, `skip`,
       `answered`; `finish`, keeping its two rules with a list of entry indexes per key ("taken
       along" means in the files of an entry with another index, so a failed group whose
       `deleted` holds its own image is not taken along; a failed group's `deleted` still count as
       gone). **`to_send`** today clones every unsent path and asks `is_pending` of each on every
       poll while the queue takes 8. It becomes a cursor over the batch that advances only over
       entries sent, skipped or answered (never over entries it returned and the caller did not
       send, so those left at `QueueFull` are returned again on the next poll); entries waiting for
       a write go into a side list that is looked at first, so the batch's order is kept; it
       returns at most `DELETE_SEND_LIMIT` entries, a constant in `deletes.rs` equal to the worker's
       queue (8); an entry once `sent` is never returned again (a second delete of an image would
       come back `Missing` and mark it gone).
     - `moves.rs`: `UndoMoves::forget_deleted`: a set of the deleted keys; each step keeps its own
       set of `from`s for the second pass, as it builds today (never one set shared across steps);
       Undo keeps naming the images by path.
     - `metadata.rs`: `MetadataCache::forget_deleted` (a `HashSet<&Path>` in each `retain` and in
       `prune`'s closure). `is_pending`: the capture batch's unanswered rows counted per path, the
       count kept in `CaptureBatch` (so it goes when `finish_capture_batch` takes the batch) and
       updated at each of the three places a row's outcome is set (`send_capture_batch`'s error
       branch, `stop_capture_batch`, `capture_written`). `orientations.is_waiting` is already a
       map lookup and stays.
     - `ratings.rs` and `orientations.rs` (K-Q165): `is_pending` without scanning `queued` and
       `sent`: a count per path (`sent` can hold several writes of one path), updated at every
       push, pop, insert and remove of `queued` and `sent`; `prune`'s `pending.contains` through a
       set; `pending_paths` keeps its order (sent by id, then queued) and drops repeats through a
       set.
     - `main.rs`: `still_rejected`: a map from each resolved tab file's `same_path_key` to its first
       file in tab order (first wins), used for the images and the partners; `partners_of` (first
       entry kept); `image_folders` (first-met order kept with a list and a set); the filter in
       `deletes_done` (each tab path resolved once, as today, and looked up in a set of the deleted
       keys instead of `deleted.iter().any`).
     `DeleteBatch::contains` (no caller outside tests), `done` (already linear) and `is_queued`
     (tests only) stay as they are. `mark_missing` and `is_catalog_offline` on the failure path stay
     one scan per answer (K-Q165, a known limit), and so does `replace_tab_files`' `without_folder`
     per folder.
  3. **The partner list** (K-Q168). `delete_partners_text(names, total)` in `deletes_text.rs`: the
     caller (the confirmation in `draw_delete_window`) passes the first `min(10, total)` names and
     the number of partners, so the confirmation does not build every partner's name each frame.
     The text is as today (one name in the singular, several in the plural), and when `total` is
     more than the names given, one template inside the function adds the others' number: "These
     image files of the same name go along: {the names joined with ", "} and {total − names} more."
     (README rule 13). The existing test's two calls change to the two-argument form with the same
     expected texts; a new test covers a total of 1, of 10, and of 11 with 10 names given.
  4. **Not changed:** one `Request::Delete` per image, sent while the worker's queue takes them,
     and paced by `MOVE_POLL_INTERVAL` (K-Q159); the measurement shows it. If the metadata worker
     stops after it took a delete request, no answer comes and the delete stays busy, as
     `known-limits.md` ("Delete to the Recycle Bin") already says.
  5. **The stand-in for the measurement** (`recycle.rs`, K-Q169; ADR 0018 §2.6 names it).
     - `#[cfg(windows)] #[doc(hidden)] pub fn measure_without_recycle_bin() -> MeasureGuard` at
       module level sets a process-wide switch, and the guard turns it off when dropped, so a later
       test in the same process uses the Recycle Bin again.
     - With the switch on, `imp::delete_group` (Windows only) runs the same checks as today
       (`inspect(files, true)`) and then removes the files with `std::fs::remove_file` instead of
       the Windows call, building `left`, `deleted` and `file` on a failure exactly as `recycle()`
       does (one shared piece of code: both empty when nothing is gone, `file` the first file still
       there).
     - A group any of whose canonical paths (`Prepared`'s normal path) does not start, by
       `same_path` on its leading components, with `canonicalize(std::env::temp_dir())` is refused
       with `Failed`, so the switch can never delete a user's files.
     - The module's doc line "RawStride never deletes permanently" names this exception. Only the
       measurement of point 6 sets it; `check.ps1` never runs it (skipped by name). Checked against
       T612's `delete_with`, which calls `recycle::delete_group`.
  6. **The measurement:** `#[cfg(windows)]` `#[ignore]` tests in `main.rs`, built on one function
     `delete_timing(found_per_folder, folders, stand_in)` (so T613 can run it on 20,000):
     `timing_of_a_delete_of_10000_images_in_1000_folders` (the stand-in) and
     `timing_of_a_delete_of_100_images_in_the_recycle_bin` (10 folders, 10 found each, the real
     Recycle Bin, K-Q170; run by hand, ADR 0018 B-Q15).
     - **The tree:** on the temporary drive (a fixed drive with the Recycle Bin turned on, which
       `inspect` checks), under the catalog's stored root `Photos` as `SearchWindow::fixture` makes
       it: per folder 50 RAW stubs (a few bytes each), each with a JPEG partner and an XMP; catalog
       rows only for the RAW images, made as the fixture makes them (`place.volume_key`,
       `catalog_place`, `stamp_file`'s size and time), written with `write_changes` in chunks of
       1,000. `found_per_folder` RAWs in each folder carry a title without a hyphen that no other
       row and none of the fixture's own three images has (for example `deletetarget`); the tab's
       search is that title, and the test asserts the hit count (10,000 with the cap kept at
       10,000).
     - **Before the command:** frames drawn so far (`open_hits`, `click_label`) asked for
       thumbnails, and a file another reader holds open is refused (`OpenElsewhere`); so the test
       waits until no visible cell is loading (ready or failed both count; stubs fail).
     - **The run:** all marked (`Command::SelectAll`, Grid mode), the stand-in's guard held,
       `Command::DeleteToRecycleBin`. Each poll does what the app's frame does around the delete:
       `metadata.poll`, `follow_moves`, `follow_deletes`, taking `own_writes` into
       `catalog_after_write`, and `poll_catalog`; the polls are paced by `MOVE_POLL_INTERVAL`, as
       the app repaints. The confirmation's Delete is clicked with
       `click_label(delete_button_text())`; no other frames are drawn while it runs. After `Idle`,
       the test waits until `!catalog.has_pending_writes()`, timed on its own. It asserts that every
       found image was deleted and none failed (a check that the run is valid, not a limit).
     - **Five runs**, each with the tree, the catalog rows and the search made again (the delete
       removes them), the making not timed, the tree removed at the end.
     - **What is printed** (`docs/TESTING.md` §4.6): for each run the time from the command to the
       confirmation, from Delete to `Idle`, and until the catalog's writes are done; all five values
       with the median, the least and the most; the number of polls of each step; the work time
       inside the polls without the pacing (median, most, sum) and the time of `deletes_done`; the
       working set before the delete and its largest value sampled at each poll of each step (the
       helper `working_set()` of `tests/catalog_tab_measure.rs` copied into the test module); a
       note that the stand-in leaves out the Recycle Bin's cost, which the run of 100 shows.
     - **The waits** (§4.8), each in the test's own loop with a stop limit well over the expected
       time (the 10,000 need at least about 62 s of pacing; `until` and `until_named` stop at
       10 s): for "no longer `Preparing`", then an assertion that the step is `Confirming` that
       prints the status line when it is not; for `Idle` after Delete, which every answer
       guarantees while the worker runs (if it stops after taking requests no answer comes, point
       4, and only the stop limit ends the wait). When a limit runs out, the wait prints the step
       and the answers counted, through a new `DeleteBatch` accessor for the number answered.
     - Printed, not asserted; `$skippedIgnoredTests` gets both names; run by hand with
       `cargo test --workspace --release -- --ignored --nocapture --test-threads=1
       timing_of_a_delete`, and the lines, CPU, memory, the disk (SSD or HDD) and Windows' version
       go in the log row. The limits are the owner's after the measurement.
- **Tests to add:**
  - in `deletes.rs`: `same_path_key`'s equality agrees with `same_path` for a set of paths (case,
    `/` against `\` in a folder, a `\\server\share` prefix), with no fixed expectation of its own;
    a `DeleteBatch` with a path twice in different states: `sent`, `skip` and `answered` find the
    same entry as before; `finish` with a failed group whose `deleted` holds its own image keeps
    its failure and counts its deleted files as gone; `to_send` over 10,000 entries returns at most
    `DELETE_SEND_LIMIT`, returns again what was not sent, never returns a sent entry, keeps the
    order with a waiting entry, and asks `is_waiting` of no more than it returns plus those
    waiting; the existing tests of `plan_delete` and `DeleteBatch` pass unchanged;
  - in `moves.rs`: `forget_deleted` with the same `from` in two steps keeps the other step's
    partner entries; the existing tests pass unchanged;
  - in `metadata.rs`: `MetadataCache::forget_deleted` with deleted files among cached images,
    waiting reads and capture rereads drops exactly what it drops today; `is_pending` agrees with
    today's answer for queued, sent, answered and capture-batch paths;
  - in `ratings.rs` and `orientations.rs`: `is_pending`, `prune` and `pending_paths` agree with
    today's answers, also with two sent writes of one path;
  - in `deletes_text.rs`: the partner list with a total of 1, 10 and 11 (10 names given);
  - in `main.rs`: `still_rejected` and `partners_of` give today's answers for a target that is no
    longer rejected and a partner that is not; the confirmation's partner text with more than 10
    partners in a folder tab (drawing `draw_delete_window` and polling, as that harness does not)
    and in a catalog tab (`SearchWindow`), from the contact sheet (11 marked RAWs whose JPEGs are
    not marked); the preview's case needs one image with 11 or more same-name image files (at most
    12), and is tested in a folder tab;
  - every existing delete test passes with its assertions unchanged, except the two calls named in
    point 3.
- **Not in this task:** the worker's listings (T612); several images in one request (K-Q159); the
  Recycle Bin's capacity for the whole delete (T613, K-Q160); Delete Rejected in a catalog tab
  (T613); `mark_missing` on the failure path (K-Q165); a delete from the Map view's strip (it uses
  the contact sheet's targets; not tested here).
- **Rules:** `docs/tasks/README.md` (rule 13 for the text), `AGENTS.md` §3. No new dependencies. No
  user-visible change except the shortened list of partners (K-Q168).
- **Done when:** `.\tools\check.ps1` is all OK, both measurements are in the log, and
  `git diff --stat` shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Added from T612's cold read (owner, 2026-12-19, ADR 0030 K-Q158–K-Q161): T612's window-thread lookups, partner list and measurement moved here, with what the cold read found (the lookups in `metadata.rs`, `deletes_done`, `image_folders`, `mark_missing`; the two kinds of key; no stand-in existed; no command reaches 20,000 targets before T608, so 10,000 here and 20,000 in T613). Waits for its cold read |
| 2026-12-19 | Blocked | Cold read: the key per lookup listed (`PathBuf` for exact, `same_path_key` as components); `lib.rs`, `ratings.rs` and `orientations.rs` added (owner, K-Q165: the pending-write check linear in the rating and turn queues too; `mark_missing` stays, a known limit); `to_send` with a cursor; `finish` and `forget_deleted`'s rules kept with indexes and per-step sets; `contains`, `done` and "the undo after a delete" taken out; the partner function's existing test calls the two-argument form; the stand-in in the Windows `imp` only, refusing outside the temporary folder; the measurement's tree as the fixture makes it, a title finding 10 per folder, driven by `poll_moves_and_deletes` paced by `MOVE_POLL_INTERVAL`, the working set sampled, waits for "not `Preparing`", `--test-threads=1`; tests for the entry found, `finish`, `forget_deleted` over two steps, `still_rejected` and `partners_of`. Rewritten; needs a cold read before Open |
| 2026-12-19 | Blocked | Second cold read: `same_path_key` holds exactly `same_path`'s strings, its test without fixed expectations; `to_send`'s cursor rules and `DELETE_SEND_LIMIT` (the worker's 8 is private); counts per path in `ratings.rs` and `orientations.rs`; the capture batch's count and its three places; `still_rejected` as a first-wins map; `delete_partners_text`'s rule when names are fewer than the total; the stand-in a module-level function with a guard that turns it off, the temporary-folder check on canonical paths, `left`/`deleted` as `recycle()` builds them; the tree's rows for RAWs only, a title without a hyphen, thumbnails settled first, every image asserted deleted; each poll as the app's frame (`poll_catalog`, `catalog_after_write`), the catalog's writes timed after `Idle`; the waits in the test's own loop over 62 s; five runs each with rows and search made again; the work time inside the polls and the disk type printed; the worker-stop case pointed to the existing known limit. Owner, 2026-12-19: the partner list's text (K-Q168), the stand-in as ADR 0018 §2.6's one exception (K-Q169), a run of 100 with the real Recycle Bin (K-Q170). Rewritten; needs a cold read before Open |
