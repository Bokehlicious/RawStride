# T612. ADR 0030 K9: the delete's worker reads each folder once — Blocked: waits for its cold read

- **Why:** ADR 0030 K-Q153 and K-Q154 (owner, 2026-12-18): Delete Rejected in All Photos acts on
  the whole archive, and Delete over every marked image has no cap. The delete of ADR 0018 was
  made for one folder: the metadata worker reads the image's whole folder for every image, both
  when it prepares the confirmation (`Request::PrepareDelete`) and when it deletes
  (`Request::Delete`), so 20,000 images in one folder cost about 20,000 listings of it. This task
  makes the worker read each folder once (K-Q158, K-Q162–K-Q164). The window thread's lookups and
  the measurement are T615 (K-Q161). Chain: T602 → … → T607 → T612 (this task) → T615 → T608 → … →
  T613.
- **Crates:** `rawstride-metadata`. **Files:** `crates/rawstride-metadata/src/relocate.rs`,
  `crates/rawstride-metadata/src/worker.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the metadata worker and the files a delete puts in the Recycle Bin.
- **What:** (find functions by name; line numbers move)
  1. **The listing and `companions_in`** (`relocate.rs`).
     - A new `relocate::folder_listing(folder) -> io::Result<Vec<(String, OsString)>>`: the
       folder's files (`file_type().is_file()`) as each one's lower-cased name and its file name,
       sorted by the lower-cased name; an empty folder path is read as `"."`. It is what
       `companions` reads today, without leaving any file out.
     - A new `relocate::companions_in(image, listing, image_extensions, suffixes) -> Vec<PathBuf>`,
       called only after the image passed its own check: it leaves out **every** entry whose
       lower-cased name is the image's lower-cased name; the image's path in the answer is the path
       as given; every other path is the image's own parent joined with the entry's file name. The
       rules and the order are exactly `companions`'s.
     - `companions` stays, as today's checks of the image (`metadata`, not a file, no file name),
       then `folder_listing` of its parent, then `companions_in`; its answer is unchanged.
  2. **Errors as today.** Every error goes through `delete_companions`'s mapping (`NotFound` →
     `Missing`, `InvalidInput` → `NotAFile`, anything else → `Failed(text)`), with `DeleteError`'s
     `file` the image's `std::path::absolute` as today. The image's own check comes first, per
     image. A folder is read at the first of its images that passes its check; a folder whose
     listing fails gives each of its images that pass the same mapped refusal (mapped once, then
     cloned: `io::Error` is not `Clone`), K-Q164.
  3. **The preparation** (`Request::PrepareDelete`), as a function the worker calls,
     `prepare_groups(images, image_extensions, suffixes, list: &mut dyn FnMut(&Path) ->
     io::Result<Vec<(String, OsString)>>) -> Vec<PreparedDelete>`: the images are grouped by
     `image.parent()` (exact `Path` equality), each folder read once through `list`, each image's
     group from `companions_in`, `recycle::inspect_group` per image as today, one answer per image
     in the order sent. A folder's listing is dropped after its last image, so a catalog-wide
     preparation does not hold every folder at once.
  4. **The delete** (`Request::Delete`, still one request per image; K-Q159). The worker keeps the
     listing of the last folder it deleted in, read at delete time, never the preparation's
     (K-Q158), in one type, for example `FolderListing`, held per worker thread next to
     `OwnProcess`:
     - **Dropped** (K-Q162) where a `Command::Run` is taken from the queue, in both `run_serial`
       and `run_pooled`, when the request changes files: every write (also one sent to the write
       pool or held for it), `Move`, `MoveBack`, `PrepareDelete`, or a `Delete` in another folder.
       Reads keep it; `Command::SetOptions` neither drops nor keeps it.
     - **Read again** (K-Q163) when the folder's modified time differs from the one read with the
       listing, before the listing is used for the next image. The delete itself changes the
       folder's modified time, so after a group's files are taken out (next point) the time is
       read again and kept with the listing; only a change made between two of RawStride's own
       deletes makes the folder be read again.
     - **Taken out:** the files of a group that went to the Recycle Bin, and a failed group's
       `deleted`, are taken out by lower-cased file name; a failed group's `left` stay.
     - **One retry:** when a group found in a kept listing is refused with `Missing` or `NotAFile`
       for a file other than the image, before the Windows call and with `deleted` empty, the
       listing is dropped, the folder read again, the group looked up again, its image files
       released again (`release_image_files`), and the delete tried once more; that answer is the
       one given. Never after the Windows call failed, and never for a refusal of the image itself
       or another refusal (`check_group`'s Card, NoRecycleBin, RecycleBinOff, TooLarge,
       OpenElsewhere, PathTooLong, NotOneFolder).
     - A listing that could not be read is not kept; a `Delete` whose image fails its own check
       keeps the listing.
     - The image itself is always checked per image, never from the listing.
     The delete's steps are one function, for example `delete_with(kept: &mut FolderListing,
     checks, image, image_extensions, suffixes, list, delete: &mut dyn FnMut(&[PathBuf]) ->
     Result<(), DeleteError>)`, which the worker calls with `folder_listing` and
     `recycle::delete_group`, so its rules are tested without a worker thread and without the
     Recycle Bin.
- **Tests to add:** (direct calls, no worker thread, `docs/TESTING.md` §4.8; nothing reaches the
  Recycle Bin, ADR 0018 B-Q15)
  - in `relocate.rs`: `companions_in` on `folder_listing` gives the same as `companions` for each
    of the existing companion cases (same files, same order), and leaves out a second entry whose
    name differs from the image's only in case;
  - in `worker.rs`, `#[cfg(windows)]` as the existing `mod deletes`: `prepare_groups` over images
    in two folders reads each folder once (a counting `list`) and answers as `companions` and
    `inspect_group` per image would, in the order sent; a missing image in an unreadable folder is
    `Missing`, the others of that folder get the folder's refusal;
  - in `worker.rs`, `delete_with` with a counting `list` and a recording `delete`: two images of
    one folder read it once; a request that changes files, another folder, or a changed modified
    time reads again, a read does not; a file taken out is not a companion any more; a companion
    gone gives one retry on a fresh listing; no retry after a failed `delete` call or for a refusal
    of the image;
  - every existing delete test in `rawstride-metadata` and `rawstride` passes with its assertions
    unchanged.
- **Not in this task:** the window thread's lookups, the partner list and the measurement (T615);
  several images in one request (K-Q159); the Recycle Bin's capacity for the whole delete (T613,
  K-Q160); Delete Rejected in a catalog tab (T613).
- **Rules:** `docs/tasks/README.md`, `AGENTS.md` §3. No new dependencies. No change a user can see,
  except K-Q164's error for every image of a folder that cannot be read.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added from the cold read of T613 (then T612): one folder listing per image and the window thread's quadratic lookups; waits for T611 |
| 2026-12-18 | Blocked | Chain review: moved before T608, so T608's measurements run on the scaled delete; waits for T607; Undo by path |
| 2026-12-19 | Blocked | T607 Done; waits for its own cold read (`reviewing.md` §7) before Open: it was written from T613's |
| 2026-12-19 | Blocked | Cold read: as written it could not be done (the delete itself still listed the folder per image; quadratic lookups in files not named; no Recycle Bin stand-in to measure with; no command reaches 20,000 targets before T608). Owner, 2026-12-19 (ADR 0030 K-Q158–K-Q161): the task split; this task is the worker only (the preparation and the delete read each folder once, the delete's listing read again at delete time, `companions_in` with the image still checked per image, errors per folder, the order kept, tests by direct calls); the window's lookups, the partner list and the measurement moved to the new T615. Rewritten; needs a cold read of the new text before Open |
| 2026-12-19 | Blocked | Second cold read: `folder_listing` and `companions_in` defined (every same-name entry left out, the image's path as given, paths from each image's own parent); errors through today's mapping, the image checked first, a folder read at its first image that passes; `prepare_groups` with a listing function, grouped by `parent()`, a folder dropped after its last image; the kept listing dropped where a request is taken in both loops (pooled writes too) and only by requests that change files (owner, K-Q162), read again on a changed modified time (owner, K-Q163), taken out by lower-cased name; the retry limited to a companion gone before the Windows call; `delete_with` with listing and delete functions so nothing reaches the Recycle Bin; K-Q164 accepted. Rewritten; needs a cold read before Open |
