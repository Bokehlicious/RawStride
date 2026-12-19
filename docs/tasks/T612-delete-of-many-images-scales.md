# T612. ADR 0030 K9: a delete of many images across many folders — Blocked: waits for its cold read

- **Why:** ADR 0030 K-Q153 and K-Q154 (owner, 2026-12-18): Delete Rejected in All Photos acts on
  the whole archive, and Delete over every marked image has no cap. The delete of ADR 0018 was
  made for one folder: the cold read of T613 found one folder listing per image on the metadata
  worker (`relocate::companions` reads the image's whole folder each time) and several lookups on
  the window thread that grow with the square of the count. This task makes the delete scale,
  with **no change a user can see** in a folder tab, and measures it, so T613 can offer Delete
  Rejected over the archive. Chain: T602 → … → T607 → T612 (this task) → T614 → T608 → … → T613.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:**
  `crates/rawstride-metadata/src/relocate.rs`, `crates/rawstride-metadata/src/worker.rs`,
  `crates/rawstride/src/deletes.rs`, `crates/rawstride/src/deletes_text.rs`,
  `crates/rawstride/src/moves.rs`,
  `crates/rawstride/src/main.rs`, `tools/check.ps1` (the skipped list), `docs/test-inventory.md`.
- **Model:** Opus — more than one crate, the metadata worker, and the delete's state machine.
- **What:** (find functions by name; line numbers move)
  1. **One listing per folder:** the worker's preparation of a delete (`delete_companions` and the
     code around `relocate::companions` in `worker.rs`) groups the images by folder and reads each
     folder once; a new `relocate::companions_in(folder listing, image, …)` finds an image's
     companions in a listing already read, with the same rules as `companions` (which stays, built
     on it). The answer is the same as today for every image, in the same order.
  2. **Linear lookups on the window thread:** `plan_delete` (`deletes.rs`, today every file
     against every kept file, lower-casing each time), `DeleteBatch::sent`, `answered`, `skip` and
     `finish`, `still_rejected` and `partners_of` (`main.rs`, today a search of the tab's whole list
     per answer or per image per frame), and `MoveUndo::forget_deleted` (`moves.rs`) use maps or
     sets made once (keys lower-cased once), so each is linear in its inputs. Undo keeps naming
     the images by path, not by an index into a tab's list (the list may change under it, T609).
  3. **No full list of paths:** the delete's preparation does not build a full path for every
     image of the tab (`resolve_paths` of the whole list) when only the targets are needed; it
     resolves the targets only.
  4. `delete_partners_text` (`deletes_text.rs`) names at most the first 10 partners, then the
     number of the others, in one template per case inside the function (README rule 13), for
     example "… IMG_0010.JPG and 412 more."; its test covers 1, 10 and 11 names.
  5. **The measurement:** an `#[ignore]` test `timing_of_a_delete_of_20000_images_in_2000_folders`
     in `main.rs` (a made-up folder tree on the temporary drive, 2,000 folders, 20,000 rejected
     images with a JPEG partner and an XMP each among 100,000 images): from the command to the
     confirmation, and from Delete to done with the Recycle Bin call replaced by the fixture's
     stand-in the existing delete tests use (no file goes to the Recycle Bin), the working set's
     peak printed. Printed, not asserted; `$skippedIgnoredTests` gets the name; run by hand with
     `cargo test --workspace --release -- --ignored --nocapture timing_of_a_delete`, and the lines,
     CPU, memory and Windows' version go in the log row (`docs/TESTING.md` §4.6). The limits are
     the owner's after the measurement.
- **Tests to add:**
  - in `relocate.rs`: `companions_in` gives the same as `companions` for each of the existing
    companion cases;
  - in `worker.rs`: a delete preparation of images in two folders reads each folder once (a
    counting listing function given to it) and answers as today;
  - in `deletes.rs` and `moves.rs`: the existing tests of `plan_delete`, `DeleteBatch` and
    `forget_deleted` pass unchanged; one each with 10,000 made-up entries finishes (no timing
    asserted);
  - every existing delete test passes with its assertions unchanged.
- **Not in this task:** Delete Rejected in a catalog tab (T613).
- **Rules:** `docs/tasks/README.md`, `AGENTS.md` §3. No new dependencies. No user-visible change
  except the shortened list of partners.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement is in the log, and `git diff --stat`
  shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added from the cold read of T613 (then T612): one folder listing per image and the window thread's quadratic lookups; waits for T611 |
| 2026-12-18 | Blocked | Chain review: moved before T608, so T608's measurements run on the scaled delete; waits for T607; Undo by path |
| 2026-12-19 | Blocked | T607 Done; waits for its own cold read (`reviewing.md` §7) before Open: it was written from T613's |
