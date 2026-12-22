# T646. The look at a folder's contents, and its delete to the Recycle Bin — Done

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
| 2026-12-22 | Ready for review | Done as written, in the new module `folder_delete.rs`. `check.ps1` all OK, 5056 passed, 0 failed, 169 ignored. The ignored test `delete_folder_sends_one_folder_whole_to_the_recycle_bin` was not run. Beyond the text: a path sent as `\\?\…`, or with a wildcard or a stream name, is refused as an invalid path; the look opens each file for reading with all sharing, to refuse one that cannot be read. `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state: HEAD 1044a55ea8e6b6e891c97b3dd4f41db26968fb0c`, `Tested state: files a1023b8e99422215c58641b52188e9e5a87585c7496a98e2e1aad2f2d5f9b767`, unchanged during the run |
| 2026-12-22 | Open | Review: sent back for one fault, the rest approved so far. The reviewer's `check.ps1` all OK (5056 passed, 0 failed, 169 ignored), same `Tested state` as the row above, no code warnings. **The fault: the Windows call can get another folder's path.** Only the path as sent is checked for parts ending in a dot or a space (`is_plain_path` in `check_folder`); the call gets the resolved path without `\\?\`, where such a part can come back. Shown for the paths on made folders, with no delete: with `summer holiday.` and `summer holiday` side by side, the short name `SUMMER~1` passes as sent and resolves to `\\?\…\summer holiday.`; without `\\?\` Windows opens `summer holiday`, so every check looks at the first folder and the call would take the second. **To do:** (1) refuse, in the look and in the delete, when the path the call would get has a part ending in a dot or a space, or otherwise fails the rules for the path as sent; (2) let the step that makes the call (`one_folder_list`) refuse such a path too; (3) tests of both, the first without relying on short names being on for the drive. Left for after the fix: the extra code review (`reviewing.md` §8 point 3, two crates; needs the owner's yes) and the ignored test with the owner present. Not run in this review |
| 2026-12-22 | Ready for review | The review's fault fixed. (1) The look and the delete refuse, as an invalid path, when the resolved path the call would get fails the rules for the path as sent. (2) `one_folder_list` refuses such a path too; the rule is one function, now in `recycle.rs`. (3) Tests of both: the first with made-up resolved paths ending in a dot or a space, last and inside the path, and with a real junction to a folder whose name ends in a space (`mklink` cannot make one to a name ending in a dot); neither uses short names. `check.ps1` all OK, 5057 passed, 0 failed, 169 ignored. The ignored test was not run. `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state: HEAD 1044a55ea8e6b6e891c97b3dd4f41db26968fb0c`, `Tested state: files 1e78ab85c32fbc68e860f637f81e326e621a2158e3127318037d89c5ec0c2be6`, unchanged during the run |
| 2026-12-22 | Ready for review | Review of the fix: approved. The path the call would get is held to the rules for the path as sent, in the look, in the delete and in the step that makes the call, with tests of each. The reviewer's `check.ps1` all OK (5057 passed, 0 failed, 169 ignored), same `Tested state` as the row above, no code warnings. Left before Done: the extra code review (`reviewing.md` §8 point 3) and the ignored test with the owner present |
| 2026-12-22 | Open | Extra code review (a fresh agent, the whole change; the reviewer checked its findings in the code by reading): sent back for three points, the rest sound. **To do:** (1) **The root of a `subst` drive is not refused.** `Z:\` standing for `C:\Photos` has no parent, so `check_folder` skips the cloud check and leaves the root to `check_source`, which resolves it to `C:\Photos` and finds no root: the whole folder would go. Refuse a path as sent without a parent or a name as a drive's root in `check_folder`, before anything is opened, and correct the comment there; `check_source` stays as it is, so rename and move do not change. The test must fail without the fix (a real drive's root does not show it) and must not leave a drive letter behind. (2) **The Recycle Bin is not asked again right before the call.** Its settings and capacity are read before the whole folder is listed and every item opened; a bin turned off or made smaller meanwhile could make the delete permanent. Ask again after the last held check and refuse as the look does, the total size included; a test with an answer that changes after the look. (3) **The cloud test does not show the order for the folder itself**, since `check_source`'s opening is not recorded: give it also a cause that a later check refuses (a card) and expect the cloud refusal. Stays in the log: a file added after the last listing goes along unshown and can be restored; a folder holding names that end in a dot or a space was not tried in a real call. Left: the review of these points and the ignored test with the owner present |
| 2026-12-22 | Ready for review | The three points done. (1) `check_folder` refuses a path as sent without a parent or a name as a drive's root, before anything is opened; `check_source` is unchanged. The test uses a real `subst` drive on a free letter, which is taken away also when the test fails. (2) The Recycle Bin's settings and capacity are asked again after the last held check, right before the call, and the total size is compared again; tested with a bin turned off, one made too small and one just large enough. (3) The cloud test also makes the folder's drive a card and expects the cloud refusal. With the three protections taken away for a trial, exactly these three tests of the module failed. `check.ps1` all OK, 5059 passed, 0 failed, 169 ignored. The ignored test was not run. `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state: HEAD 1044a55ea8e6b6e891c97b3dd4f41db26968fb0c`, `Tested state: files 05d0989fad8534f3b92d27980ddef18fc808377ce843df14381c15f199d3cd70`, unchanged during the run |
| 2026-12-22 | Ready for review | Review of the three points: approved, each with a test that shows it. The reviewer's `check.ps1` all OK (5059 passed, 0 failed, 169 ignored), same `Tested state` as the row above. Left before Done: the ignored test with the owner present |
| 2026-12-22 | Done | The ignored test `delete_folder_sends_one_folder_whole_to_the_recycle_bin` run by name by the reviewer, the owner present, on the tested state above: passed, and the folder with its contents was then found in the Recycle Bin. Only the named files changed. No new decision. Left: only the two theoretical cases of the extra code review's row, which stay there. CHANGELOG: none (the user notices nothing yet) |
