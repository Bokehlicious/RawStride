# T612. ADR 0030 K9: the delete's worker reads each folder once — Blocked: waits for its cold read

- **Why:** ADR 0030 K-Q153 and K-Q154 (owner, 2026-12-18): Delete Rejected in All Photos acts on
  the whole archive, and Delete over every marked image has no cap. The delete of ADR 0018 was
  made for one folder: the metadata worker reads the image's whole folder for every image, both
  when it prepares the confirmation (`Request::PrepareDelete`) and when it deletes
  (`Request::Delete`), so 20,000 images in one folder cost about 20,000 listings of it. This task
  makes the worker read each folder once (K-Q158, K-Q162–K-Q164, K-Q166, K-Q167). The window
  thread's lookups and the measurement are T615 (K-Q161). Chain: T602 → … → T607 → T612 (this
  task) → T615 → T608 → … → T613.
- **Crates:** `rawstride-metadata`. **Files:** `crates/rawstride-metadata/src/relocate.rs`,
  `crates/rawstride-metadata/src/worker.rs` (also its module doc, which says both deletes use
  `relocate::companions`), `crates/rawstride-metadata/src/fileops.rs` (the NTFS check, point 4),
  `docs/test-inventory.md`.
- **Model:** Opus — the metadata worker and the files a delete puts in the Recycle Bin.
- **What:** (find functions by name; line numbers move)
  1. **The listing and `companions_in`** (`relocate.rs`).
     - A new `relocate::folder_listing(folder) -> io::Result<Vec<(String, OsString)>>`: the
       folder's files (`file_type().is_file()`) as each one's lower-cased name and its file name,
       sorted as `(lower-cased name, file name)` pairs; an empty folder path is read as `"."`. It
       is what `companions` reads today, without leaving any file out.
     - A new `relocate::companions_in(image, listing, image_extensions, suffixes) -> Vec<PathBuf>`
       (no `Result`), called only after the image passed its own check; it takes the image's name
       and stem without `?`, `unwrap` or `expect` (an empty name for an empty value). It leaves out
       **every** entry whose lower-cased name is the image's lower-cased name; the image's path in
       the answer is the path as given; every other path is the image's own parent joined with the
       entry's file name. The rules and the order are exactly `companions`'s.
     - `companions` stays: today's checks of the image (`metadata`, not a file, no file name), then
       `folder_listing` of its parent, then `companions_in`; its answer is unchanged.
  2. **Errors as today.** Every error goes through `delete_companions`'s mapping (`NotFound` →
     `Missing`, `InvalidInput` → `NotAFile`, anything else → `Failed(text)`). The image's own check
     comes first, per image. In the preparation, a folder is read at the first of its images that
     passes its check; a folder whose listing fails gives each of its images that pass the same
     refusal (K-Q164): the `io::Error` is mapped once into a `DeleteRefusal`, and each image gets
     its own `DeleteError` with its own `std::path::absolute` path, as today. K-Q164 is the
     preparation only: in the delete, a listing that could not be read is not kept, so the next
     image reads the folder again, as today.
  3. **The preparation** (`Request::PrepareDelete`), as a function the worker calls,
     `prepare_groups(images, image_extensions, suffixes, list) -> Vec<PreparedDelete>`, `list`
     reading a folder (`folder_listing` in the worker): the images are grouped by `image.parent()`
     (exact `Path` equality) in the order each folder first appears, handled group by group, each
     folder read once, each image's group from `companions_in`, `recycle::inspect_group` per image
     as today; the answers are put back in the order sent. An image without a parent fails its own
     check first, as today. A folder's listing is dropped after its last image, so only one is held
     at a time.
  4. **The delete** (`Request::Delete`, still one request per image; K-Q159). The worker keeps the
     listing of the last folder it deleted in, read at delete time, never the preparation's
     (K-Q158), in a type `FolderListing`, a field of `OwnProcess`:
     - **Only on NTFS** (K-Q166): a new `fileops::is_ntfs_volume(path) -> Result<bool>`, built as
       `is_read_only_volume` is (`GetVolumePathNameW`, then `GetVolumeInformationW`'s file system
       name, no new `windows-sys` feature), `false` off Windows. On any other file system, or when
       the check fails, nothing is kept and each image reads its folder, as today.
     - **Dropped by the loops** (K-Q162) where a request is taken from the queue or from `held`,
       in `run_serial` and `run_pooled`, before `Write::from_request`: one function
       `drops_listing(&Request) -> bool`, an exhaustive `match` with no `_` arm, so a new variant
       must be classified. It is `true` for `Write`, `WriteOrientation`, `WriteCaptureTime`,
       `WriteEdits`, `ApplyTemplate`, `Move`, `MoveBack` and `PrepareDelete`; `false` for
       `ReadFilterValues`, `ReadPositions`, `ReadCatalogValues`, `Read`, `ReadMetadata`,
       `ReadFocusPoint`, `ReadEditorCrop`, `ReadCameraData` and `Delete`. `Command::SetOptions`
       keeps it.
     - **Another folder:** `delete_with` compares `image.parent()` with the kept folder (exact
       `Path` equality; another spelling counts as another folder and reads again). A `Delete`
       whose image fails its own check keeps the listing, whichever folder it is in.
     - **The modified time** (K-Q163): the folder's time is read before its listing and kept with
       it; before the listing is used for the next image, the folder's time is read again and
       compared by exact `SystemTime` equality; when it differs, or cannot be read, the folder is
       read again (a time that cannot be read means the listing is not kept). The delete itself
       changes the folder's time, so after a group's files are taken out the time is read again
       and kept; a file another program makes within the same clock tick is not seen (K-Q167,
       a known limit).
     - **Taken out:** on `Ok`, every file of the group, the image included; on a failure, the
       group's `deleted`; a failed group's `left` stay. Taken out by lower-cased file name.
     - **One retry:** `Missing` and `NotAFile` come only from `check_group`, which `delete_group`
       runs before the Windows call; after the call only `Failed` comes. So when a group found in a
       kept listing is refused with `Missing` or `NotAFile` for a file other than the image (the
       error's `file` is not the image as given) and `deleted` is empty, the listing is dropped,
       the folder read again, the group looked up again, its image files released again
       (`release_image_files`), and the delete tried once more; that answer is the one given. No
       retry for any other refusal (`Failed`, `Card`, `NoRecycleBin`, `RecycleBinOff`,
       `RecycleBinUnknown`, `TooLarge`, `OpenElsewhere`, `PathTooLong`, `NotOneFolder`,
       `Unsupported`) or a refusal of the image itself.
     - The image itself is always checked per image, never from the listing.
     - **One function:** `delete_with(kept: &mut FolderListing, checks: &dyn ImageCheck, image,
       image_extensions: &[&str], suffixes: &[&str], folder: &mut dyn FolderAccess, delete: &mut
       dyn FnMut(&[PathBuf]) -> Result<(), DeleteError>) -> Result<Vec<PathBuf>, DeleteError>`,
       where `FolderAccess` (a small trait or struct) gives the listing, the modified time and
       whether the folder is on NTFS; the worker passes the real ones and `recycle::delete_group`.
       It calls `release_image_files(checks, image, &files, image_extensions)` as `delete_image`
       does today. Its rules are tested without a worker thread and without the Recycle Bin.
- **Tests to add:** (direct calls, no worker thread, `docs/TESTING.md` §4.8; nothing reaches the
  Recycle Bin, ADR 0018 B-Q15)
  - in `relocate.rs`: `companions_in` on `folder_listing` gives the same as `companions` for each of
    the existing companion cases (same files, same order); on a listing built by hand (an NTFS
    folder cannot hold two names that differ only in case) it leaves out a second entry whose name
    differs from the image's only in case;
  - in `worker.rs`, `#[cfg(windows)]` as the existing `mod deletes` (`inspect_group` needs a fixed
    drive with the Recycle Bin on): `prepare_groups` over images in two folders, sent interleaved,
    reads each folder once (a counting `list`) and answers as `companions` and `inspect_group` per
    image would, in the order sent; a missing image in an unreadable folder is `Missing`, the
    others of that folder get the folder's refusal, each with its own path;
  - in `worker.rs`: `drops_listing` for every `Request` variant, as point 4 lists;
  - in `worker.rs`, `delete_with` with a `FolderAccess` whose listing, time and file system are
    given by the test (no reliance on the clock) and a recording `delete`: two images of one folder
    read it once; another folder, a changed time, or a file system other than NTFS reads again; the
    time read again after the test's own delete does not read again; a file taken out is not a
    companion any more; a companion gone gives one retry on a fresh listing; no retry after a
    `Failed` from `delete` or for a refusal of the image;
  - every existing delete test in `rawstride-metadata` and `rawstride` passes with its assertions
    unchanged.
- **Not in this task:** the window thread's lookups, the partner list and the measurement (T615);
  several images in one request (K-Q159); the Recycle Bin's capacity for the whole delete (T613,
  K-Q160); Delete Rejected in a catalog tab (T613).
- **Rules:** `docs/tasks/README.md`, `AGENTS.md` §3. No new dependencies. No change a user can see,
  except K-Q164's error for every image of a folder that cannot be read, and K-Q167's limit.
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
| 2026-12-19 | Blocked | Third cold read: the folder's refusal mapped once, each image's own path; the listing's sort order; `companions_in` without `Result`; the case-only test on a hand-built listing; `prepare_groups` grouped by first appearance, answers in the order sent; K-Q164 for the preparation only; `FolderListing` a field of `OwnProcess`; `drops_listing` over all 17 variants with no `_` arm, taken from the queue or `held`; the other-folder check inside `delete_with`; the time read before the listing, exact equality; the retry rule tied to `check_group` running before the call, every other refusal named; `FolderAccess` keeps `delete_with` within clippy's argument limit and its tests off the clock; the module doc. Owner, 2026-12-19: kept only on NTFS (K-Q166, `fileops::is_ntfs_volume`, `fileops.rs` added); a file made in the same clock tick after an own delete accepted (K-Q167, a known limit). Rewritten; needs a cold read before Open |
