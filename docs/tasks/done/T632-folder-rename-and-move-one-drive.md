# T632. A folder renamed or moved within one drive: checks, the move, undo — Done

- **Why:** ADR 0035 step FO1. Renaming and moving a folder from RawStride needs a file part that
  checks the new name and place before anything happens, renames or moves the folder in one
  Windows call (nothing is ever half done), moves it back for Ctrl+Z, and says why when Windows
  refuses. The shell (FO4a) and the catalog (FO3a) build on it; this task changes nothing the user
  sees yet.
- **Crates:** `rawstride-metadata`. **Files:** a new module beside
  `crates/rawstride-metadata/src/relocate.rs` (the name is the agent's), `src/lib.rs`, and only if
  needed `src/fileops.rs` (a folder move by the same call as `move_new`) and `src/recycle.rs`
  (sharing its drive check without changing what a delete does); `docs/test-inventory.md`.
- **What:**
  1. **The name check** (ADR 0035 §2.2), without touching the disk: a new folder name is refused,
     never changed, when it is empty, `.` or `..`; holds `\ / : * ? " < > |` or a control
     character; is a reserved Windows name (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`,
     `LPT1`–`LPT9`, in any case, also followed by an extension such as `con.txt`); or ends in a
     space or a dot. Each kind of refusal is a value of its own, so the shell can name it.
  2. **The checks before a rename or a move** (ADR 0035 §2.2, §2.3, §2.5), each a refusal of its
     own, with nothing changed on disk:
     - the source does not exist or is not a folder; the source is a drive's root;
     - the source is itself a link: a junction or a folder symbolic link (ADR 0035 FO-Q22). It is
       checked before any path is resolved, so neither the link nor the folder it points to is
       changed;
     - the source or the target is on a memory card: a removable drive, or a fixed drive with
       `DCIM` at its root (the same rule as a delete, ADR 0018 §2.6). A network share is allowed.
       `recycle.rs`'s drive decision refuses every drive that is not fixed, so the card part is
       taken out of it for both uses; a delete's results stay exactly as they are (its tests
       today must pass unchanged);
     - the target is on another drive (another volume, or another network share; volume roots
       compared without regard to case): refused until
       ADR 0035 FO2, as a refusal of its own so the shell can say that it comes later;
     - the move target is the folder itself or a folder inside it, or is the folder it already
       lies in;
     - the place already holds a file or folder of the new name, compared without regard to case.
       A rename that changes only the case of the folder's own name (`summer` → `Summer`) is
       allowed: the folder itself does not count as taking the name;
     - paths are compared after they are made absolute and resolved, so a junction or a different
       spelling of the same folder is judged by where it really is.
  3. **The operation:** one call renames or moves the folder with everything in it (subfolders and
     files RawStride does not show), without `MOVEFILE_COPY_ALLOWED` and never replacing anything.
     It returns the old and the new path.
  4. **Undo:** given that result, the folder is moved back by the same checks and the same single
     call. When the old name has been taken since, or Windows refuses, the folder stays where it is
     and the refusal or cause is returned.
  5. **Windows' reasons** (ADR 0035 §2.8): a refused call returns, as values the shell can tell
     apart, at least: a file in the folder is open in another program, no permission, the folder no
     longer exists, the drive is gone, not the same drive; anything else carries the system's text.
     Find out with a test which error Windows gives for a folder with a file held open in it. If it
     gives the same code as "no permission", return one value for both and say so in the report.
  6. Sentences for the user are not made here; FO4a writes them in the shell's text module.

- **Tests to add** (on temporary folders; those that call Windows run on Windows):
  - every refused name of point 1, and allowed names beside them (`Summer 2026`, `con-trip`,
    `a.b`, a name with `é` or `å`);
  - each refusal of point 2 (a junction made in the test for the link), with the folder and its files unchanged afterwards; the card rule by
    its decision without a real card, as `recycle.rs` tests its drive decision;
  - a rename and a move of a folder with a subfolder, an image, a sidecar and a hidden file: all
    present at the new path with the same contents, nothing left at the old one;
  - a change of case only;
  - undo after a rename and after a move; undo refused when the old name has been taken, with both
    folders unchanged;
  - a file held open in a subfolder without delete sharing (as the open-file tests in
    `relocate.rs` and `recycle.rs` hold it; Rust's plain `File::open` allows a rename and would
    give a false result): the call is refused with the cause of point 5 and nothing is
    moved.
- **Not in this task:** the shell, its menus, windows and texts; the watches, view cores and the
  metadata worker's request; tabs, favourites, recent folders; the catalog (FO3a); the refusals that
  need the shell's state (a running import's destination, a running catalog check: FO4a); a move to
  another drive (FO2).
- **Rules:** `AGENTS.md` §3; nothing is ever overwritten or deleted; a refusal changes nothing on
  disk. No new dependency and no new `windows-sys` feature.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-20 | Open | Added (ADR 0035 FO1; FO-Q14 checked by the owner 2026-12-20) |
| 2026-12-20 | Open | Cold read: can be done with the named files. Changed: the open-file test holds the file without delete sharing (a plain `File::open` lets the rename through); the card part taken out of `recycle.rs`'s drive decision, which refuses network shares, with a delete's results unchanged; volume roots compared without regard to case; the folder itself does not take its new name in a change of case. The owner decided that a folder that is a link is refused (FO-Q22, ADR 0035 §2.5), added to point 2 |
| 2026-12-20 | Ready for review | Added folder checks, same-volume rename and move, undo and ten tests. A held file in a subfolder gave ERROR_ACCESS_DENIED (5), shared with permission failures. Ordinary check OK, 4909 passed, 161 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 7a5af28863b271f1fc7a5a310d6658df1b850004<br>Tested state: files f3464ad2bceefb48390a6a0eddc843386056b596ecbfeed03b6137e248f2890d<br>Tested state at end:<br>Tested state: HEAD 7a5af28863b271f1fc7a5a310d6658df1b850004<br>Tested state: files f3464ad2bceefb48390a6a0eddc843386056b596ecbfeed03b6137e248f2890d<br>Tested state: unchanged during the run |
| 2026-12-20 | Open | Review: sent back for one point. `folder.rs` refuses every folder with `FILE_ATTRIBUTE_REPARSE_POINT` as a link, but FO-Q22 refuses only a junction or a folder symbolic link (a name-surrogate reparse point). Other reparse points, such as a folder kept by a cloud sync program (OneDrive, Dropbox), are ordinary folders and must not be refused. Left: refuse only junctions and folder symbolic links, with a test that a junction is still refused. The rest was read against the task and is accepted as it is: the name check, the refusals, the case-only rename, the single call, undo, the causes (Windows gave 5 for a held file, reported), the open-file test without delete sharing, and `recycle.rs`'s card part with a delete's results unchanged. The reviewer's `check.ps1` runs after the fix |
| 2026-12-20 | Ready for review | FO-Q22 now checks directory name surrogates with is_symlink_dir before resolution. The junction test verifies refusal of both rename and move. Ordinary check OK.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 7a5af28863b271f1fc7a5a310d6658df1b850004<br>Tested state: files 8f16c7100bca380993399bea99e4001d48947cc9e4a8c3bc43d53ff60b8452bc<br>Tested state at end:<br>Tested state: HEAD 7a5af28863b271f1fc7a5a310d6658df1b850004<br>Tested state: files 8f16c7100bca380993399bea99e4001d48947cc9e4a8c3bc43d53ff60b8452bc<br>Tested state: unchanged during the run |
| 2026-12-20 | Done | Review: the fix refuses only junctions and folder symbolic links (`is_symlink_dir` before any path is resolved); the junction test refuses both a rename and a move. The reviewer's `.\tools\check.ps1`: all OK, 4909 passed, 0 failed, 161 ignored, no clippy warnings; same tested state as the agent's run. No change-log line (nothing a user sees). Leftovers: Windows gives one cause for a file held open and for missing permission, so FO4a's text names both, and the refusals that need the shell's state (an import's destination, a running catalog check) are FO4a's; both in `plans/adr-0018-0025-steps.md`, "Taken up when a step is written". Checked by hand with FO4a |
