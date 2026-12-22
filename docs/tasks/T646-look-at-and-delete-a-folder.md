# T646. The look at a folder's contents, and its delete to the Recycle Bin — Open

- **Why:** ADR 0035 step FO5 (§2.10), the second task of `docs/tasks/plans/fo5-chain.md`. Delete
  Folder… needs to know what a folder holds before it asks, and to send it whole to the Recycle Bin.
- **Crates:** `rawstride-metadata`, `rawstride` (one match only). **Files:** a new module in
  `crates/rawstride-metadata/src/` with its tests; there `recycle.rs`, `folder.rs`, `worker.rs` and
  `lib.rs`; `crates/rawstride/src/metadata.rs` (it matches every worker event: an arm that does
  nothing yet); `tools/check.ps1` (the list of skipped ignored tests); `docs/test-inventory.md`.
- **What the user notices:** nothing yet; a later task shows it.
- **What:**
  1. **The look**, for the question. It gives the number of images (the caller sends the image
     extensions, as for an image's delete), other files and subfolders, the total size and up to
     five of the other files' names; hidden files are counted. It also keeps, for point 4, each
     item's relative path, kind, size and write time. It changes nothing, and does not look for
     files open in other programs. The caller runs it on a thread of its own, **not** in the metadata
     worker's queue, so a large folder does not hold back a rating; a flag cancels it.
  2. **Refused, in the look and again in the delete** (FO-Q42, FO-Q43, FO-Q47, FO-Q49). The answer
     names the reason and, where there is one, the item:
     - a path that is not absolute, has a `..`, or has a part ending in a dot or a space: checked on
       the path as sent, before Windows can turn it into another folder's;
     - a link, a drive's root, a card, something that is not a folder: the checks a rename makes of
       its source, split out of `folder::check` so both use the same; rename and move keep their
       behaviour. Then the drive's Recycle Bin, as for images; and a folder that is or lies in
       `$Recycle.Bin`, where a delete could be permanent;
     - a total size above the bin's capacity; the folder or anything in it with a full path of 260
       UTF-16 units or more, counted on the resolved path without `\\?\`, the form the call gets;
     - a subfolder or file that cannot be read: a refusal, never a lower count;
     - a file or subfolder that is only in the cloud, read from its attributes (offline, recall on
       open, recall on data access) **before** anything opens it, so nothing is downloaded. They are
       read from the listing of the folder it lies in, which alone shows "recall on open"; for the
       folder itself too, before its other checks;
     - a protected folder (point 3).
     A link inside the folder is counted as a link: never entered, its target never opened.
  3. **Protected folders.** Refused when the folder is, holds or lies in Windows, either Program
     Files folder, the folder RawStride runs from or RawStride's data folder (the caller sends that
     path); and when it is or holds the user's profile, Pictures, Documents or Desktop. Folders
     inside those four are allowed. Windows is asked for the places, also when they do not exist
     now: `SHGetFolderPathW` with `CSIDL_FLAG_DONT_VERIFY` is in the feature already used, so no
     new one is needed. A place that cannot be found out refuses the delete. Both the path as sent
     and its resolved form are compared with both forms of each place (a place that does not exist
     has only one; one that cannot be resolved for another reason refuses), part by part and
     without regard to case: `Pictures 2` is not in `Pictures`.
  4. **The delete**, a new request to the metadata worker. Like a folder's rename it runs after
     every write sent before it, with one write process and with several, needs no `WriteSetup`,
     releases nothing itself (the shell does, in a later task) and makes the next image delete
     read its folder anew. It is given the look's result and, in this order:
     - looks again with every check of point 2. Contents that differ from the first look in any
       path, kind or size, or in a file's write time, delete nothing; the answer holds the new look
       (FO-Q46). A subfolder's write time is not compared: Windows can update it late;
     - then opens each file for reading and each subfolder for listing without sharing, one at a
       time, each closed before the next. One that is held refuses the delete and is named. The
       folder itself is checked so too. Links are left out;
     - then makes **one** Windows call on the folder itself, by its resolved path, with the flags an
       image's delete uses.
  5. **What the answer says after the call,** whatever code Windows gave:
     - *gone* only when the parent folder can be read, is on the same volume as before the call (by
       the volume's own name, not its drive letter) and no longer lists the folder. The resolved
       parent and name, kept from before the call, are used: a short name (`PICTUR~1`) is never
       listed and would look gone;
     - *still there:* Windows' reason, and whether anything in it is missing, with what is left;
     - *unknown* in every other case, such as a disk that went away. Never "gone" by a guess.
     Paths in the answer are built from the path as sent, never `\\?\` ones.
- **What must never happen:** a permanent delete; a call with more than the one folder, a
  wildcard, or a list not ended by two NULs; a delete after any failed check; a file changed,
  downloaded or opened for writing by a look or a check. The stand-in for the Recycle Bin is not
  extended to folders: while it is active, the step that makes the call refuses. The check is in that
  step, which the tests replace, since the stand-in holds for the whole process and another test
  may have it on; its refusal is tested in the stand-in's own test.
- **Tests to add,** each on a folder the test makes. None but the last sends anything to the Recycle
  Bin: the step that makes the call is replaced in the tests, and each refusal shows that it was
  not reached and that every file is left.
  - the numbers, sizes and names, with hidden files, an empty subfolder and a junction, whose
    target is not counted; a cancelled look;
  - each refusal of point 2 that can be made without changing permissions or settings; the drive,
    the capacity and the cloud attributes through the decision with made-up values;
  - point 3 with made-up places: equal, holding, inside, another case, `Pictures 2`, one that
    could not be found out; and that Windows gives every place on the test machine;
  - a file added, removed, resized, and one with a new write time after the look: the new look is
    answered;
  - a held file, a subfolder held as a watch holds it, and the folder itself held: refused, named;
  - gone, still there whole, still there in part, and a parent that cannot be read;
  - the order after a rating write with one and with two write processes, through the real worker
    and without reaching the call: the look is taken before the write, the write leaves a new file
    in the folder, and the answer must be "differs" with that file in the new look;
  - `#[ignore]`: one real delete through the worker, the folder gone and the outcome *gone*. It is
    added to the skipped list in `tools/check.ps1`; the reviewer runs it with the owner present
    (ADR 0018 B-Q15). The task agent does not run it.
- **Not in this task:** the window and its texts, the catalog, tabs and undo steps, the readers'
  holds and the watches, an import that uses the folder (all later tasks of the chain).
- **Rules:** `AGENTS.md` §3 and §5; no new dependency and no new `windows-sys` feature. The module
  text of `recycle.rs`, which says RawStride never deletes a folder, is corrected.
- **Done when:** `.\tools\check.ps1` is all OK, `git diff --stat` shows only the files above, and
  the reviewer has run the ignored test.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added (ADR 0035 FO5, chain task 2). Waits for its cold read |
| 2026-12-22 | Open | Cold read (a fresh agent): nothing stops the task, nothing needs the owner. Written in: "gone" judged by the resolved name and the volume's own name; protected places compared in their resolved form too; cloud attributes read from the listing before anything is opened; the length limit and the call on the resolved path; a folder in `$Recycle.Bin` refused; a subfolder's write time not compared; the stand-in's refusal inside the replaced step; the order test through a look that differs |
