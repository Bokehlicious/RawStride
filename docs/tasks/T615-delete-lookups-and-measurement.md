# T615. ADR 0030 K9: the delete's lookups on the window thread, and its measurement — Blocked: waits for its cold read

- **Why:** ADR 0030 K-Q153 and K-Q154 (owner, 2026-12-18): Delete over every marked image has no
  cap, and Delete Rejected in All Photos acts on the whole archive. Split from T612 (owner,
  2026-12-19, K-Q161): T612 makes the worker read each folder once; this task makes the window
  thread's lookups of a delete linear in their inputs, shortens the confirmation's list of
  partners, and measures the delete. Chain: T602 → … → T607 → T612 → T615 (this task) → T608 → … →
  T613.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:**
  `crates/rawstride-metadata/src/recycle.rs` (the stand-in, point 6), `crates/rawstride/src/deletes.rs`,
  `crates/rawstride/src/deletes_text.rs`, `crates/rawstride/src/moves.rs`,
  `crates/rawstride/src/metadata.rs`, `crates/rawstride/src/main.rs`, `tools/check.ps1` (the
  skipped list), `docs/test-inventory.md`.
- **Model:** Opus — more than one crate, the delete's state machine, and a measurement.
- **What:** (find functions by name; line numbers move)
  1. **Two kinds of key, said per lookup.** Today some lookups compare paths exactly
     (`entry.image == image`) and some with `deletes::same_path` (component by component, each
     lower-cased, so separators are normalised). Each rewritten lookup keeps the comparison it has
     today: an exact one becomes a map or set keyed by the path as it is; a `same_path` one by a key
     built once per path from its components, lower-cased, exactly as `same_path` compares (one
     helper in `deletes.rs`, with a test that two paths have equal keys exactly when `same_path`
     says they are the same). Where a lookup takes the first entry that also passes a state test
     (`sent`, `skip`, `answered`), the map keeps every entry of a path in order, so the same entry
     is found as today.
  2. **Linear lookups**, each linear in its inputs, keyed as point 1 says:
     - `deletes.rs`: `plan_delete` (today every file against every kept file); `DeleteBatch`'s
       `contains`, `to_send`, `sent`, `skip`, `answered`, `done` and `finish` (`finish` keeps its two
       rules: a failed image that another group took along is dropped, and a failed group's
       `deleted` files still count as gone);
     - `moves.rs`: `UndoMoves::forget_deleted`, both passes (the second drops partner entries with
       no moves left); Undo keeps naming the images by path, not by an index into a tab's list;
     - `metadata.rs`: `MetadataCache::forget_deleted` (today `files.iter().any` inside each
       `retain` over the cache) and `is_pending` (a scan of the capture batch's rows per call);
     - `main.rs`: `still_rejected`, `partners_of`, the filter of the tabs' files in `deletes_done`,
       `image_folders`, and on the failure path `mark_missing` and `is_catalog_offline` (one scan
       per `Missing` or failed answer). T607's `positions_in` (`main.rs`) is the way to find many
       paths' indexes in one pass.
  3. **No full list of paths where only some are needed:** `still_rejected`, `deletes_done` and the
     undo after a delete resolve only the paths they look up, not the tab's whole list
     (`resolve_paths(tab.files.paths())`). `delete_rejected` keeps reading each image's rating (it
     needs them all); it resolves each path once.
  4. **The partner list.** `delete_partners_text(names, total)` in `deletes_text.rs`: the caller
     passes at most the first 10 names and the number of partners, so the confirmation does not
     build every partner's name each frame. Up to 10 the text is as today; over 10 it is one
     template inside the function: "These image files of the same name go along: {the 10 names
     joined with ", "} and {total − 10} more." (README rule 13). The existing test stays unchanged; a
     new test covers 1, 10 and 11 names. This is the only change a user sees.
  5. **Not changed:** one `Request::Delete` per image, sent while the worker's queue takes them
     (`REQUEST_CAPACITY`) and paced by `MOVE_POLL_INTERVAL` (K-Q159): the measurement shows what
     that costs.
  6. **The stand-in for the measurement.** `recycle.rs` gets a function hidden from the docs,
     `measure_without_recycle_bin()`, that sets a process-wide switch; with it set, `delete_group`
     runs the same checks as today (`inspect(files, true)`) and then removes the files with
     `std::fs::remove_file` instead of the Windows call. Only the measurement of point 7 sets it,
     and it is run alone by name.
  7. **The measurement:** an `#[ignore]` test in `main.rs` built on one function
     `delete_timing(images, folders)` (so T613 can run it on 20,000), and one test
     `timing_of_a_delete_of_10000_images_in_1000_folders`: a made-up tree on the temporary drive,
     1,000 folders of 50 images each with a JPEG partner and an XMP; the catalog rows written as
     `timing_of_the_map_view_with_10000_hits` writes them; a catalog tab whose search finds 10 images
     in each folder (10,000, the cap); all marked by the test; `Command::DeleteToRecycleBin`, with
     the stand-in set. Timed, five runs, median and spread printed (`docs/TESTING.md` §4.6): from
     the command to `DeleteStep::Confirming`, and from the confirmation's Delete to
     `DeleteStep::Idle`; the number of frames or polls each took; the working set's peak (the
     helper `working_set()` of `tests/catalog_tab_measure.rs` copied into the test module). The
     tree's making is not timed and the tree is removed at the end. Each wait names its step and
     prints the step and the answers counted when its stop limit (generous, it only stops a hang)
     runs out (§4.8). Printed, not asserted; `$skippedIgnoredTests` gets the name; run by hand with
     `cargo test --workspace --release -- --ignored --nocapture timing_of_a_delete`, and the lines,
     CPU, memory and Windows' version go in the log row. The limits are the owner's after the
     measurement.
- **Tests to add:**
  - in `deletes.rs`: the key helper against `same_path`; the existing tests of `plan_delete` and
    `DeleteBatch` pass unchanged; a `DeleteBatch` with a path twice in different states finds the
    same entry as before;
  - in `moves.rs`: the existing `forget_deleted` tests pass unchanged;
  - in `metadata.rs`: `forget_deleted` with deleted files among cached images, waiting reads and
    capture rereads drops exactly what it drops today;
  - in `deletes_text.rs`: the partner list with 1, 10 and 11 names (a new test);
  - in `main.rs`: the confirmation's partner text in a folder tab and in a catalog tab, from the
    contact sheet and the preview, with more than 10 partners;
  - every existing delete test passes with its assertions unchanged.
- **Not in this task:** the worker's listings (T612); sending several images in one request
  (K-Q159); the Recycle Bin's capacity for the whole delete (T613, K-Q160); Delete Rejected in a
  catalog tab (T613); a delete in the Map view's strip (as the contact sheet; not tested here).
- **Rules:** `docs/tasks/README.md` (rule 13 for the text), `AGENTS.md` §3. No new dependencies. No
  user-visible change except the shortened list of partners.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement is in the log, and `git diff --stat`
  shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Added from T612's cold read (owner, 2026-12-19, ADR 0030 K-Q158–K-Q161): T612's window-thread lookups, partner list and measurement moved here, with what the cold read found (the lookups in `metadata.rs`, `deletes_done`, `image_folders`, `mark_missing`; the two kinds of key; no stand-in existed; no command reaches 20,000 targets before T608, so 10,000 here and 20,000 in T613). Waits for its cold read |
