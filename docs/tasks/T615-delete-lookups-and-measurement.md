# T615. ADR 0030 K9: the delete's lookups on the window thread, and its measurement — Blocked: waits for its cold read

- **Why:** ADR 0030 K-Q153 and K-Q154 (owner, 2026-12-18): Delete over every marked image has no
  cap, and Delete Rejected in All Photos acts on the whole archive. Split from T612 (owner,
  2026-12-19, K-Q161): T612 makes the worker read each folder once; this task makes the window
  thread's lookups of a delete linear in their inputs (K-Q165 for the pending-write check),
  shortens the confirmation's list of partners, and measures the delete. Chain: T602 → … → T607 →
  T612 → T615 (this task) → T608 → … → T613.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:**
  `crates/rawstride-metadata/src/recycle.rs` (the stand-in, point 6),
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
     - **`same_path`** (component by component, each lower-cased), keyed by one helper in
       `deletes.rs`, `same_path_key(path) -> Vec<String>` (the lower-cased components, so a
       component holding `\`, as a `\\server\share` prefix does, cannot run into the next),
       exported in `lib.rs`: `plan_delete`; `DeleteBatch::finish` (`contains_path`);
       `UndoMoves::forget_deleted`, both passes; the filter of the tabs' files in `deletes_done`;
       `still_rejected`.
     Where a lookup takes the first entry that also passes a state test (`sent`, `skip`,
     `answered`), the map keeps every entry of a path in order (a list of indexes), so the same
     entry is found as today.
  2. **Linear lookups:**
     - `deletes.rs`: `plan_delete` (today every file against every kept file); `sent`, `skip`,
       `answered`; `finish`, keeping its two rules with a list of entry indexes per key ("taken
       along" means in the files of an entry with another index, so a failed group whose
       `deleted` holds its own image is not taken along; a failed group's `deleted` still count as
       gone); `to_send`, which today clones every unsent path and asks `is_pending` of each on
       every poll while the queue takes 8: it keeps a cursor (or takes a limit) so a poll looks
       at no more than it can send plus the ones waiting for a write;
     - `moves.rs`: `UndoMoves::forget_deleted`, a set of the deleted keys, and each step's own
       set of `from`s for the second pass (never one set shared across steps); Undo keeps naming
       the images by path;
     - `metadata.rs`: `MetadataCache::forget_deleted` (a `HashSet<&Path>` in each `retain` and in
       `prune`'s closure); `is_pending`: the capture batch's unanswered rows counted per path,
       kept up to date wherever a row's outcome is set;
     - `ratings.rs` and `orientations.rs` (K-Q165): `is_pending` without scanning `queued` and
       `sent` (a set kept beside them), and `prune`'s `pending.contains` and `pending_paths`
       linear;
     - `main.rs`: `still_rejected` (a set of the targets' `same_path_key`s, each tab path resolved
       once), `partners_of`, `image_folders`, and the filter in `deletes_done` (each tab path
       resolved once, as today, and looked up in a set of the deleted keys instead of
       `deleted.iter().any`).
     `DeleteBatch::contains` (no caller outside tests) and `done` (already linear) stay as they
     are. `mark_missing` and `is_catalog_offline` on the failure path stay one scan per answer
     (K-Q165, a known limit), and so does `replace_tab_files`' `without_folder` per folder.
  3. **The partner list.** `delete_partners_text(names, total)` in `deletes_text.rs`: the caller
     (the confirmation in `draw_delete_window`) passes at most the first 10 names and the number
     of partners, so the confirmation does not build every partner's name each frame. Up to 10
     the text is as today; over 10 it is one template inside the function: "These image files of
     the same name go along: {the names joined with ", "} and {total − names} more." (README
     rule 13); the number of others is `total` minus the names given, whatever their number. The
     existing test's two calls change to the two-argument form with the same expected texts; a new
     test covers 1, 10 and 11 names. This is the only change a user sees.
  4. **Not changed:** one `Request::Delete` per image, sent while the worker's queue takes them
     (`REQUEST_CAPACITY`) and paced by `MOVE_POLL_INTERVAL` (K-Q159); the measurement shows it.
  5. **The stand-in for the measurement** (`recycle.rs`, in the Windows `imp` only). A function
     hidden from the docs, `measure_without_recycle_bin()`, sets a process-wide switch. With it
     set, `delete_group` runs the same checks as today (`inspect(files, true)`) and then removes
     the files with `std::fs::remove_file` instead of the Windows call, building `left` and
     `deleted` on a failure as the Windows call does; a group whose folder is not under
     `std::env::temp_dir()` is refused with `Failed`, so the switch can never delete a user's
     files. Only the measurement of point 6 sets it; `check.ps1` never runs it (skipped by name).
     The module's doc line "RawStride never deletes permanently" names this exception. Checked
     against T612's `delete_with`, which calls `recycle::delete_group`.
  6. **The measurement:** an `#[ignore]` test in `main.rs`, built on one function
     `delete_timing(images_per_folder_found, folders)` (so T613 can run it on 20,000), and one test
     `timing_of_a_delete_of_10000_images_in_1000_folders`:
     - **The tree:** on the temporary drive (a fixed drive with the Recycle Bin turned on, as the
       existing delete tests need, since `inspect` checks it), under the catalog's stored root
       `Photos` as `SearchWindow::fixture` makes it: 1,000 folders of 50 images, each image with a
       JPEG partner and an XMP; the catalog rows made as the fixture makes them
       (`place.volume_key`, `catalog_place`, `stamp_file`'s size and time), written with
       `write_changes` in chunks of 1,000. Ten images in each folder carry a title the others and
       the fixture's own three images lack (for example `delete-target`); the tab's search is that
       title, and the test asserts 10,000 hits (the cap kept at 10,000).
     - **The run:** all marked (`Command::SelectAll`, Grid mode), the stand-in set,
       `Command::DeleteToRecycleBin`; the delete driven with `poll_moves_and_deletes`, the
       confirmation's Delete clicked with `click_label(delete_button_text())`, no other frames
       drawn while it runs (a drawn frame asks for thumbnails, which could hold a file open);
       `catalog_after_write` called as the app's frame calls it, so the catalog's removes are in
       the time. The polls are paced by `MOVE_POLL_INTERVAL`, as the app repaints.
     - **What is printed:** five runs, the tree made again for each (just written, so warm; its
       making not timed; removed at the end); each run's time from the command to the
       confirmation and from Delete to `DeleteStep::Idle`, all five values with the median, the
       least and the most (`docs/TESTING.md` §4.6); the number of polls each step took; the
       working set before the delete and its largest value sampled at each poll of each step (the
       helper `working_set()` of `tests/catalog_tab_measure.rs` copied into the test module).
     - **The waits** (§4.8): for "no longer `Preparing`", then an assertion that the step is
       `Confirming` that prints the status line when it is not; for `Idle` after Delete, which every
       answer or a recorded stop guarantees. Each wait has a generous stop limit (it only stops a
       hang) and prints the step and the answers counted, through a new `DeleteBatch` accessor for
       the number answered.
     - Printed, not asserted; `$skippedIgnoredTests` gets the name; run by hand with
       `cargo test --workspace --release -- --ignored --nocapture --test-threads=1
       timing_of_a_delete`, and the lines, CPU, memory and Windows' version go in the log row. The
       limits are the owner's after the measurement.
- **Tests to add:**
  - in `deletes.rs`: `same_path_key` gives equal keys exactly when `same_path` says the same, also
    for `/` against `\` and a `\\server\share` prefix; a `DeleteBatch` with a path twice in
    different states: `sent`, `skip` and `answered` find the same entry as before; `finish` with a
    failed group whose `deleted` holds its own image keeps its failure and counts its deleted
    files as gone; `to_send` over 10,000 entries looks at no more than it sends plus those waiting;
    the existing tests of `plan_delete` and `DeleteBatch` pass unchanged;
  - in `moves.rs`: `forget_deleted` with the same `from` in two steps keeps the other step's
    partner entries; the existing tests pass unchanged;
  - in `metadata.rs`, `ratings.rs`, `orientations.rs`: `forget_deleted` with deleted files among
    cached images, waiting reads and capture rereads drops exactly what it drops today;
    `is_pending` agrees with today's answer for queued, sent, answered and capture-batch paths;
  - in `deletes_text.rs`: the partner list with 1, 10 and 11 names (a new test);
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
  user-visible change except the shortened list of partners.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement is in the log, and `git diff --stat`
  shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Added from T612's cold read (owner, 2026-12-19, ADR 0030 K-Q158–K-Q161): T612's window-thread lookups, partner list and measurement moved here, with what the cold read found (the lookups in `metadata.rs`, `deletes_done`, `image_folders`, `mark_missing`; the two kinds of key; no stand-in existed; no command reaches 20,000 targets before T608, so 10,000 here and 20,000 in T613). Waits for its cold read |
| 2026-12-19 | Blocked | Cold read: the key per lookup listed (`PathBuf` for exact, `same_path_key` as components); `lib.rs`, `ratings.rs` and `orientations.rs` added (owner, K-Q165: the pending-write check linear in the rating and turn queues too; `mark_missing` stays, a known limit); `to_send` with a cursor; `finish` and `forget_deleted`'s rules kept with indexes and per-step sets; `contains`, `done` and "the undo after a delete" taken out; the partner function's existing test calls the two-argument form; the stand-in in the Windows `imp` only, refusing outside the temporary folder; the measurement's tree as the fixture makes it, a title finding 10 per folder, driven by `poll_moves_and_deletes` paced by `MOVE_POLL_INTERVAL`, the working set sampled, waits for "not `Preparing`", `--test-threads=1`; tests for the entry found, `finish`, `forget_deleted` over two steps, `still_rejected` and `partners_of`. Rewritten; needs a cold read before Open |
