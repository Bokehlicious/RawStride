# T645. How Windows sends a whole folder to the Recycle Bin: a trial — Done

- **Why:** ADR 0035 step FO5 (§2.10), the first task of `docs/tasks/plans/fo5-chain.md`. Delete
  Folder… will send a whole folder to the Recycle Bin in one Windows call. Whether Windows takes a
  folder whole or not at all, and what makes it stop halfway, is not known (FO-Q45). The next task,
  which writes the delete, is built on what this one shows.
- **Crates:** `rawstride-metadata`. **Files:** `crates/rawstride-metadata/src/recycle.rs` (its tests
  only) or a new test module beside it (then also `src/lib.rs`); `tools/check.ps1` (the list of
  skipped ignored tests); `docs/test-inventory.md`.
- **What the user notices:** nothing. No production code changes.
- **What:**
  1. **The trials**, each an `#[ignore]` test of its own on a new folder the test makes in the
     system's temporary folder. The folder holds an image, a sidecar and a text file, and a
     subfolder in a subfolder with files of its own. Each trial makes **one** `SHFileOperationW`
     call on the folder itself, with the flags today's image delete uses unless the trial says
     otherwise:
     - a. nothing held: an ordinary folder, with a hidden file, a read-only file and an empty
       subfolder in it;
     - b. a file in the innermost subfolder held open without delete sharing, as the open-file tests
       in `recycle.rs` hold it;
     - c. no file open, but the innermost subfolder held open as a folder watch holds it: list
       access, with read, write and delete sharing;
     - d. no file open, but the innermost subfolder is the working folder of another running
       program, which the test starts. The program writes a line once it runs (for example
       `cmd /D /K echo ready`, its input and output piped); the test reads that line before point 3's
       check and the call, and a guard ends the program and waits for it, also when the test fails;
     - e. a junction in the folder, pointing to a second folder made by the same test, outside the
       deleted one;
     - f. a file in the folder whose full path is 260 UTF-16 units or longer, which the Recycle Bin
       may not be able to hold: once with today's flags and once with `FOF_WANTNUKEWARNING` added.
       Only this trial may lose files for good; they are the test's own.
  2. **What each trial prints**, one short line per fact, so the lines can be put in the log:
     - the call's code, and whether Windows says it was aborted;
     - which files and folders are left, and which are gone;
     - for what is gone: whether it is **in the Recycle Bin**, found by its old path with its
       contents intact, not only that it is gone from its place. It is found with `std::fs` only:
       the drive's `$Recycle.Bin\<user>\$I…` entry (version 2: the old path in UTF-16, its length
       in units at byte 24) whose old path is the item or its nearest deleted parent folder,
       **and** its `$R…` partner, whose contents are compared with what the test wrote. An `$I…`
       entry alone proves nothing. Bin folders that cannot be read are skipped; an unknown version
       or a missing partner is "not shown", never "in the Recycle Bin". Nothing is printed about
       entries that are not the test's;
     - "no answer in 30 seconds" when the call has not returned by then. The 30 seconds are only a
       limit: a window may be open, or Windows may still be working, so the lines about what is
       left or in the bin then say "while the call was still running", and the test's folder is
       not cleaned up (as the held-file test in `recycle.rs` leaves its own).
  3. **What finds a held folder beforehand:** in b, c and d, before the call, whether opening each
     file and each subfolder without any sharing fails for the held one. The line says which check
     found which case, and whether the check wrongly stops a folder nothing holds (a).
     Each handle is closed before the next is opened, and all before the call, or the check itself
     would hold the folder.
  4. A trial reports Windows' answer, it does not judge it: a folder deleted in part is a result, not
     a failed test. A test fails only when the trial itself could not be made, or when e's second
     folder has lost anything.
- **What must never happen:**
  - a path from anywhere else than the folder the test just made is given to the call: right before
    it, each test checks that the list holds exactly one absolute path, ended by **two** NULs (with
    one, Windows reads on in memory and could take another path), without `*` or `?`, and that it
    is the very folder this test created directly in the temporary folder, with the test's own name
    prefix;
  - the Recycle Bin is emptied, or anything in it changed or removed: it is only read;
  - a Windows setting or a file's permissions are changed (`AGENTS.md` §5). A file the user may not
    delete is therefore not tried.
- **Tests to add:** the trials a–f, with names that say what is held or what lies in the folder.
  All of them are added to the list of skipped ignored tests in `tools/check.ps1`
  (`docs/TESTING.md` §5).
- **Who runs them:** not the task agent. They use the owner's real Recycle Bin and can open a
  window, so the reviewer runs them during the review, by name, while the owner is at the computer
  (ADR 0018 B-Q15). The report names the command, with `--nocapture --test-threads=1`
  so the lines are shown and the trials run one at a time. The task agent reports that the trials compile
  and were not run.
- **After the run (the reviewer):** the lines and the Windows version go in the log. The owner
  restores trial a's folder from the Recycle Bin and says whether everything came back, the hidden
  and the read-only file too. A result that breaks FO-Q40, FO-Q42 or ADR 0018 §2.3 (Windows shows no
  window) goes to the owner before the next task is written. The trials' folders stay in the Recycle
  Bin, and trial a's restored folder in the temporary folder; each name shows its trial, and the
  owner may delete them.
- **Not in this task:** any function for deleting a folder; the count of a folder's contents; the
  protected folders; files only in the cloud (FO-Q49 refuses them); a folder larger than the
  Recycle Bin (FO-Q42 refuses it).
- **Rules:** `AGENTS.md` §3 and §5; no new dependency and no new `windows-sys` feature. If a trial
  needs one, stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK, `git diff --stat` shows only the files above, and the
  reviewer's run has answered a–f in the log.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added (ADR 0035 FO5, chain task 1). Waits for its cold read |
| 2026-12-22 | Open | Cold read (a fresh agent): how a deleted folder is found in the Recycle Bin by reading only; the child program's line before the call; what the 30 seconds do and do not show; `--nocapture --test-threads=1`; the exact check of the path list with its two NULs; the held-folder check's handles closed before the call; what is left afterwards. All written in; nothing that needs the owner |
| 2026-12-22 | Ready for review | Seven Windows trials compiled and ignored. Reviewer to run `cargo test --workspace -- --ignored recycle_folder::folder_trial_ --nocapture --test-threads=1` with the owner present. Ordinary check all OK (5033 passed, 168 ignored, 0 failed).<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 142b9e3c9886b8f9895e9f1abc0b4b1782b45d62<br>Tested state: files a7a50de42a94da40c735a496dfb15d5d8cd3ae28bedc06fabad6f5db56940b79<br>Tested state at end:<br>Tested state: HEAD 142b9e3c9886b8f9895e9f1abc0b4b1782b45d62<br>Tested state: files a7a50de42a94da40c735a496dfb15d5d8cd3ae28bedc06fabad6f5db56940b79<br>Tested state: unchanged during the run |
| 2026-12-22 | Ready for review | Reviewer: diff approved; own ordinary check all OK on the same tested state (5033 passed, 168 ignored, 0 failed; no code warnings). The trials were run one at a time, each in a process of its own (`--exact`), so that a call without an answer could not overlap the next; all seven passed as tests. Windows 11 Home, 10.0.26300.10251. No call was aborted, and each trial finished in under 0.2 s.<br>**a** (nothing held): code 0; the folder and everything in it in the Recycle Bin, contents intact, the hidden and the read-only file and the empty subfolder too. The exclusive opens stopped nothing.<br>**b** (file held): code 124 (0x7C); everything left. Found beforehand by the exclusive read of the file.<br>**c** (subfolder held as a watch): code 120 (0x78); everything left. Found by the exclusive list of the subfolder.<br>**d** (a program's working folder): code 124 (0x7C); everything left. Found by the exclusive list of the subfolder.<br>In b, c and d the check blocked only the held item.<br>**e** (junction): code 0; the junction went as a link, its target intact.<br>**f** (a path of 260 units or more inside), with and without `FOF_WANTNUKEWARNING`: code 0; everything in the Recycle Bin, contents intact. Nothing was about to be deleted for good, so what `FOF_WANTNUKEWARNING` does in that case is **not answered**.<br>In these runs, one per case, Windows took the folder whole or not at all. Left: the owner's restore of trial a's folder, and whether a window was seen |
| 2026-12-22 | Done | The owner restored trial a's folder with Windows' "Restore"; the reviewer read it afterwards: every file with its contents, the hidden file still hidden, the read-only one still read-only, the empty subfolder too. The owner saw no window during the trials. Nothing breaks FO-Q40, FO-Q42 or ADR 0018 §2.3; no new decision. Only the named files changed. What the trials showed, and that `FOF_WANTNUKEWARNING` is not answered, is in `plans/fo5-chain.md` as "T645 showed". Restoring a folder with a too long path was not tried; FO-Q42 refuses it. CHANGELOG: none (tests only) |
