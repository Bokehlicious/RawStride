# T612. ADR 0030 K9: the delete's worker reads each folder once — Blocked: waits for its cold read

- **Why:** ADR 0030 K-Q153 and K-Q154 (owner, 2026-12-18): Delete Rejected in All Photos acts on
  the whole archive, and Delete over every marked image has no cap. The delete of ADR 0018 was
  made for one folder: the metadata worker reads the image's whole folder for every image, both
  when it prepares the confirmation (`Request::PrepareDelete`) and when it deletes
  (`Request::Delete`), so 20,000 images in one folder cost about 20,000 listings of it. This task
  makes the worker read each folder once, with **no change a user can see**. The window thread's
  lookups and the measurement are T615 (split from this task, owner, 2026-12-19, K-Q161). Chain:
  T602 → … → T607 → T612 (this task) → T615 → T608 → … → T613.
- **Crates:** `rawstride-metadata`. **Files:** `crates/rawstride-metadata/src/relocate.rs`,
  `crates/rawstride-metadata/src/worker.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the metadata worker and the files a delete puts in the Recycle Bin.
- **What:** (find functions by name; line numbers move)
  1. **Companions from a listing.** A new `relocate::companions_in(image, listing,
     image_extensions, suffixes)` finds an image's companions in a folder listing already read:
     the listing is the folder's files (`file_type().is_file()`), each as its lower-cased name and
     its path, sorted by that name, as `companions` builds it today. The rules and the order of the
     answer are exactly `companions`'s; `companions` stays and becomes "read the listing, then
     `companions_in`". The image itself is still checked per image with `std::fs::metadata` before
     its companions are looked up: `NotFound` → `Missing`, not a file → `NotAFile`, as today
     (`delete_companions`). A listing that cannot be read (`read_dir`, an entry or its
     `file_type`) gives each image of that folder the same `Failed` error it gives today.
  2. **The preparation** (`Request::PrepareDelete`): the images are grouped by folder, each folder
     is read once, and each image's group comes from `companions_in`. `inspect_group` stays per
     image. `Event::DeletePrepared` keeps one entry per image in the order sent.
  3. **The delete** (`Request::Delete`, still one request per image; the pacing is unchanged,
     K-Q159): the worker keeps the listing of the last folder it deleted in, **read again at delete
     time, never the preparation's listing** (K-Q158), under these rules:
     - it is used only while the requests the worker takes one after another are `Delete`s of
       images in the same folder; any other request, or a `Delete` in another folder, drops it,
       and the next `Delete` reads its folder again;
     - the files of a group that went to the Recycle Bin, and the files in a failed group's
       `deleted`, are taken out of it; a failed group's `left` stay in it;
     - when a group found in a kept listing fails before anything was deleted (`deleted` empty),
       the listing is dropped, the folder read again, and the image's group looked up and deleted
       once more; the second answer is the one given. A group that failed part of the way is not
       tried again;
     - the image itself is checked per image (point 1), never from the listing.
     The listing is held in one small type (for example `FolderListing`) with a function to look
     up an image through a listing function given to it, one to take files out, and one to drop
     it, so its rules are tested without a worker thread.
- **Tests to add:**
  - in `relocate.rs`: `companions_in` gives the same as `companions` for each of the existing
    companion cases (same files, same order);
  - in `worker.rs`, by direct calls (no worker thread, `docs/TESTING.md` §4.8): the preparation of
    images in two folders reads each folder once (a counting listing function given to it) and
    answers as `companions` would, in the order sent; a folder whose listing fails gives each of
    its images the error it gives today; the kept listing: two images of one folder read it once,
    another folder or a dropped listing reads again, a file taken out is not a companion any more,
    a group failing with nothing deleted is looked up again in a fresh listing;
  - every existing delete test in `rawstride-metadata` and `rawstride` passes with its assertions
    unchanged.
- **Not in this task:** the window thread's lookups, the partner list and the measurement (T615);
  sending several images in one request (K-Q159); the Recycle Bin's capacity for the whole delete
  (T613, K-Q160); Delete Rejected in a catalog tab (T613).
- **Rules:** `docs/tasks/README.md`, `AGENTS.md` §3. No new dependencies. No change a user can see.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added from the cold read of T613 (then T612): one folder listing per image and the window thread's quadratic lookups; waits for T611 |
| 2026-12-18 | Blocked | Chain review: moved before T608, so T608's measurements run on the scaled delete; waits for T607; Undo by path |
| 2026-12-19 | Blocked | T607 Done; waits for its own cold read (`reviewing.md` §7) before Open: it was written from T613's |
| 2026-12-19 | Blocked | Cold read: as written it could not be done (the delete itself still listed the folder per image; quadratic lookups in files not named; no Recycle Bin stand-in to measure with; no command reaches 20,000 targets before T608). Owner, 2026-12-19 (ADR 0030 K-Q158–K-Q161): the task split; this task is the worker only (the preparation and the delete read each folder once, the delete's listing read again at delete time, `companions_in` with the image still checked per image, errors per folder, the order kept, tests by direct calls); the window's lookups, the partner list and the measurement moved to the new T615. Rewritten; needs a cold read of the new text before Open |
