# T612. ADR 0030 K9: the delete's worker reads each folder once — Done

- **Why:** ADR 0030 K-Q153, K-Q154: a delete over the whole archive. Today the metadata worker
  reads the image's whole folder for every image (`relocate::companions`), both when it prepares
  the confirmation (`Request::PrepareDelete`) and when it deletes (`Request::Delete`): 20,000
  images in one folder cost about 20,000 listings of it. This task makes the worker read each
  folder once (K-Q158, K-Q162–K-Q164, K-Q166, K-Q167). The window's lookups are T615, the
  measurement T616 (K-Q161). Chain: … → T607 → T612 (this task) → T615 → T616 → T608 → … → T613.
- **Crates:** `rawstride-metadata`. **Files:** `crates/rawstride-metadata/src/relocate.rs`,
  `crates/rawstride-metadata/src/worker.rs` (also its module doc), 
  `crates/rawstride-metadata/src/fileops.rs` (the NTFS check), `docs/test-inventory.md`.
- **Model:** Opus — the metadata worker and the files a delete puts in the Recycle Bin.
- **What:** (the design, names and signatures are the agent's; these are the requirements)
  1. **Same groups as today.** An image's companions found in a folder listing already read are
     exactly what `relocate::companions` finds today: the same files in the same order, every
     entry whose lower-cased name is the image's left out, the image's own path as given.
     `companions` keeps its answer.
  2. **Same errors as today.** The image is checked on its own first, per image (`Missing`,
     `NotAFile`, `Failed` as `delete_companions` maps them); its existence is never taken from a
     listing. Each image's error names its own path. A folder that cannot be read while the
     confirmation is prepared gives each of its images that pass their own check the same refusal
     (K-Q164).
  3. **The preparation** reads each folder once, holds one folder's listing at a time, and answers
     one entry per image in the order sent, also when the folders' images come interleaved.
  4. **The delete** (still one request per image, K-Q159) keeps the listing of the folder it last
     deleted in, read at delete time, never the preparation's (K-Q158):
     - only on NTFS (K-Q166), checked as `fileops::is_read_only_volume` checks its volume, with no
       new `windows-sys` feature; elsewhere, or when the check fails, each image reads its folder
       as today;
     - dropped, where the worker's loops take a request (`run_serial`, `run_pooled`, also a write
       given to the pool or held), by every request that changes files: the five writes, `Move`,
       `MoveBack` and `PrepareDelete`; kept by the reads, `Delete` and `SetOptions` (K-Q162); the
       classification is an exhaustive `match` with no `_` arm, so a new request must be classified;
     - read again for an image in another folder, and when the folder's modified time differs from
       the one read before its listing (K-Q163); after each of its own deletes the worker reads the
       time again and keeps it, since the delete itself changes it (K-Q167's known limit follows);
     - the files of a group that went to the Recycle Bin, and a failed group's `deleted`, are taken
       out of it; a failed group's `left` stay;
     - **one retry, only before the Windows call:** `delete_group` refuses with `Missing` or
       `NotAFile` only in its check before the call. When a companion (not the image) is refused so
       and nothing was deleted, the folder is read again and the image's group looked up, released
       and deleted once more. No retry for any other refusal, after the call, or for the image.
- **Tests to add:** direct calls, no worker thread (`docs/TESTING.md` §4.8), and nothing reaches
  the Recycle Bin (ADR 0018 B-Q15): the listing, the folder's time, the file system and the
  delete are given by the test, not read from the clock or the disk.
  - `relocate.rs`: the companions from a listing equal `companions` for each existing companion
    case; a second entry differing only in case is left out (on a listing built by hand);
  - `worker.rs`: the preparation of images in two folders, interleaved, reads each once and answers
    as today in the order sent (`#[cfg(windows)]`, as the existing `mod deletes`); an unreadable
    folder: a missing image `Missing`, the others the folder's refusal, each with its own path;
    the classification of every request; the delete: one listing for two images of one folder,
    read again for another folder, a changed time or a file system other than NTFS, not again
    after its own delete; a taken-out file is no companion; the retry for a companion gone, none
    after a failed call or for the image;
  - every existing delete test passes with its assertions unchanged.
- **Not in this task:** the window's lookups and the partner list (T615); the measurement (T616);
  several images per request (K-Q159); the Recycle Bin's capacity for the whole delete (T613).
- **Rules:** `docs/tasks/README.md`, `AGENTS.md` §3. No new dependencies. No change a user can see
  except K-Q164 and K-Q167.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added from the cold read of T613 (then T612): one folder listing per image and the window thread's quadratic lookups; waits for T611 |
| 2026-12-18 | Blocked | Chain review: moved before T608, so T608's measurements run on the scaled delete; waits for T607; Undo by path |
| 2026-12-19 | Blocked | T607 Done; waits for its own cold read (`reviewing.md` §7) before Open: it was written from T613's |
| 2026-12-19 | Blocked | Cold reads 1–3 (owner's decisions K-Q158–K-Q167): the task split (T615, T616), the worker only; the delete's listing read again at delete time, kept on NTFS only, dropped by requests that change files, read again on a changed modified time; errors and order as today; one retry before the Windows call; tests by direct calls without the Recycle Bin. The earlier texts are in `git log -p` of this file |
| 2026-12-19 | Blocked | Made smaller (owner, 2026-12-19, `reviewing.md` §12 "Cold reads that end"): requirements only, the design the agent's; checked against the code by the reviewer (the 17 `Request` variants, `run_serial`/`run_pooled` and `held`, `delete_group`'s check before `recycle`, `is_read_only_volume`). Needs one cold read (the last of two under the rule) |
| 2026-12-19 | Open | No further cold read (owner, 2026-12-19): three were done, and the reviewer's check against the code found nothing that stops it. What is unclear is asked (README rule 10) |
| 2026-12-19 | Ready for review | One folder listing for confirmation, NTFS reuse during delete, and one pre-call retry for a missing or non-file companion. All seven checks in `check.ps1` OK. 4772 passed, 146 ignored, 0 failed. Mode: ordinary<br>PW_TESTDATA: set<br>Tested state: HEAD 27b89b8174dc72f89c0ebf773bd16c0576cc2cf0<br>Tested state: files 881dc2291c44ac8e19a83e3bb65f070b51a95eaf9f11c2eacc72d3a7908ae872<br>Tested state: unchanged during the run |
| 2026-12-19 | Done | Reviewed against every point of What and Tests to add: the groups as `companions` finds them (two relocate tests), the image checked on its own before any listing, one listing per folder in the preparation and answers in the order sent, the listing kept only on NTFS and dropped by the eight requests that change files (an exhaustive `match`, all 17 requests tested), read again on another folder or another modified time, recycled files taken out, the one retry only for a companion's `Missing`/`NotAFile` with nothing deleted (`recycle.rs` gives those only before the Windows call); existing delete tests unchanged. No extra code review (`reviewing.md` §8.3: one crate, three code files, not the safe write). Reviewer's `.\tools\check.ps1`: all seven OK, 4772 passed, 146 ignored, 0 failed, same tested state as above; no clippy warnings. Left: nothing a user notices; K-Q167's limit is already in `known-limits.md`. In the log only (theoretical): two spellings of one folder in a preparation's paths give two listings; `is_ntfs_volume` has no test of its own on a real drive. `CHANGELOG.md`: one Changed line. T615 waits for its last cold read |
