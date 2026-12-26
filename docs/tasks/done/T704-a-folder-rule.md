# T704. K10a2: the Folder rule of a smart collection — Done

- **Why:** ADR 0030 §5.10, K-Q180, K-Q207, K-Q211, K-Q214 and K-Q218–K-Q220. The rules, their file and their search have a
  Folder rule since T669; the window can only show and remove one.
- **The user notices:** Folder among the fields of a rule, chosen among the catalog's folders and disks. The rule
  follows a folder that RawStride renames or moves. A folder that is gone is said to be not found.
- **What must never happen:** a rule that silently stays at a folder's old place after RawStride moved it, while the
  catalog can follow; a rule moved although the catalog refused the change; a rule or collection lost, or another program's version of the
  file written over; an image or folder changed.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `main.rs`, `collection_window.rs`,
  `filter_window.rs`, `smart_collections.rs`, `library_catalog.rs`, `library_view.rs`, `catalog_shell.rs`, `library_text.rs`, `filter_text.rs`, `lib.rs`;
  `docs/glossary.md`; `docs/test-inventory.md`.
- **Looks like:** the rule's row as the others (`draw_rule_row`); the list of folders as the chooser of Move Folder
  To… (`draw_folder_choice`), with the catalog's disks and folders under each other as in the library
  (`catalog_rows`).
- **What:**
  1. **Choosing.** Folder stands beside Any Text, Rating and Label. The list holds every disk and folder of the
     catalog, also on disks not connected; a disk means everything on it. The rule covers the subfolders. It is
     kept by the disk's identity and the path on it, never the drive letter. Until a folder is chosen the rule is
     incomplete and Save is greyed. A Folder rule can now also be changed: its folder, or to another field.
     Escape in the list closes the list only: the window's own Escape looks for open popups today, and a modal is
     not one. The list is usable from the keyboard. Its state belongs to the collection's window; the one of Move
     Folder To… is tied to that command. A folder on a disk not connected can be chosen, which
     `draw_folder_target` greys today.
  2. **Not found.** The row says that the folder was not found when the catalog no longer has it, or when the
     library shows it as not found. A folder on a disk that is not connected is not "not found". The rule can be
     saved all the same, and then finds what the catalog has there. It is a text of its own beside the path, kept
     up to date while the window is open. Under a catalog folder that is not found the subfolders are not found
     either (`mark_missing_folders` skips them). A folder that only has catalog folders under it has no row, but
     its rule finds their images: it is not "not found". While the library's rows are not loaded nothing is said.
  3. **Following.** When the catalog answers that a rename, a move or the undo of either is done
     (`FollowFolderMove`), or Locate Folder… (`MoveFolder`) or This Volume Moved to… (`MoveVolume`), every Folder
     rule on that folder or under it gets the new place, in every collection. `Sommar 2` does not follow `Sommar`.
     The rule follows also when the catalog had nothing to move or dropped the rows. If the catalog refuses, the
     rule stays. A change made while the catalog was off or opening follows when the catalog has made it
     (`deferred_folder_changes`). A folder that RawStride deletes keeps its rule.
  4. **Saving the new place** at once. If that fails, the user is told once for that change, the rule keeps its new
     place in this session, and the place is saved with the next save and tried again at closing. The file's
     protection against another program's change stays as it is. Nothing is written when no rule changed.
     When the last try, at closing, fails too, a dialog names the collections, as the one for image changes that
     were not saved does in `on_exit` (K-Q218). When another program has changed the file, the message names the
     collections and says that their folder must be chosen again once the file has been read again (K-Q219).
  5. **Letting go of the catalog.** Today `close_collections` runs before the catalog's last answers are taken, at
     `on_exit`, when the catalog is turned off in Settings, and in `poll_catalog` when the writer has ended. The
     rules of every change that the catalog has made are saved first, in all three. The answers can be missing
     still, and `turn_off` gets them only after the writer has let go of the catalog: so the answers to folder
     changes in flight, and only those, are waited for before that, and kept for the usual poll with their errors.
     The file is written while this window holds the catalog; only when the writer has ended by itself is that
     impossible. At exit this comes after the image writes and the settings, so that the waits run side by side.
     Closing must not wait longer than it does today for the catalog's writer.
  6. **An open window** follows too: what is typed is kept, Save neither brings the old place back nor is refused
     because the collection was changed in this way. The same for the question of Remove…. Both hold copies (the
     collection as opened, each rule as opened, the shown path), and all of them follow, also when the save failed.
     **An old list:** the library's rows come later than the catalog's answer, so a list open then could bring the
     old place back. A followed change closes the list, and it opens again only with rows asked for after it.
  7. **Tabs and numbers.** The collection's open tabs, in both sets, are searched as after a user's own search,
     and its number is counted again. An answer to the old rule is never shown.
- **Tests to add:**
  - Plain Rust: the rule's move for the folder itself, a folder above, `Sommar 2`, another disk, a whole disk's
    rule, several rules in one collection, All, Any and None; a failed save that keeps the new place and is saved
    by the next one; a file changed by another program stays as that program wrote it.
  - Through the drawing: a Folder rule made with a connected and a not connected disk, by mouse and keyboard;
    changed; Escape in the list; Save greyed without a folder; the text for a folder not found.
  - With the catalog's worker: rename, move, undo, a parent renamed, Locate Folder…, This Volume Moved to…, a
    refusal, a change made while the catalog was off; tabs in both sets and the number afterwards.
  - Point 5, each of the three ways, with the answer still untaken: the file, opened again, has the new place. A
    writer that ended by itself: `turn_off` on the catalog with the collections still open, then the poll.
  - A list open while a rename is answered cannot choose the old place.
  - The texts of K-Q218 and K-Q219, with one and with several collections; the dialog itself is not opened by a
    test, so whether it is due is decided in a function a test can call.
  - An open Edit window and an open question of Remove… across a rename.
- **Not in this task:** Save as Smart Collection… (the chain's task 7); groups (K10e); any change of "Filter…", of
  the catalog's crate or of how folders are renamed and moved;
  closing in the moment of a rename (K-Q220, accepted).
- **Rules:** `AGENTS.md` §3, §5 and §7; `README.md` rules 13 and 14; `docs/TESTING.md` §4.8. The branch is
  `k10a2/folder-rule-and-save`. The existing tests stay, except the one that says that a Folder rule can only be
  removed: it is rewritten to what point 1 says.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only files named above and
  this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-25 | Blocked | Added, task 6 of [`plans/k10a-chain.md`](../plans/k10a-chain.md). The owner lets K10a2 be built before K10a1's hand check, on a branch of its own (2026-12-25). Waits for its cold read |
| 2026-12-25 | Blocked | Cold read (a fresh agent; the reviewer checked its findings in the code): it can be done with two more files, `filter_window.rs` and `library_view.rs`. Written in: how the last answers are had before the catalog is let go of; an old list that could bring the old place back; the copies in the window and the question; Escape in the list; what "not found" means under a missing catalog folder. Waits for the owner on three cases: the new place cannot be saved while RawStride closes; another program has changed the file of collections; RawStride is closed in the moment a folder is renamed |
| 2026-12-25 | Open | The owner approved all three proposals: K-Q218, K-Q219 and K-Q220 (ADR 0030 §5.10). Written into point 4, the tests and "Not in this task" |
| 2026-12-25 | Ready for review | Points 1 to 7 and every test under "Tests to add" are written, 35 more tests. A Folder rule is chosen in a list of the catalog's disks and folders; the rules, the open window and the question of Remove… follow in the poll that takes the catalog's answer, and are saved at once. Letting go of the catalog waits for the folder changes in flight alone, whose answers stay for the usual poll. When the last save fails, a dialog names the collections as RawStride closes; the status line and Tasks do when the catalog is turned off or lost. Checked on Linux only: the format, clippy for the Windows target, and the tests in a patched copy, where 19 deliberate breaks were each found by a test. The test that renames a real folder, and the older tests of the collections' window, need Windows and have not been run |
| 2026-12-25 | Done | Review: approved. Read against each point of What: which answers move a rule, and that a refusal and a deleted folder move none; the wait for the answers in flight before the catalog is let go of, at exit, in Settings and when the writer has ended, with the other answers left for the poll; the copies in the window and the question; a list from before a move; Escape, which the keys take before the list is drawn. The tests that follow the catalog's worker were read against `docs/TESTING.md` §4.8. `check.ps1` on GitHub (Windows, run 51814009123) all OK: 5835 passed, 0 failed, 173 ignored; among them the test that renames a real folder.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD ad78888390fe3164ca701fbd49d3358633ca7f15<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Not tried: the list and the dialog on a screen; the owner's hand check of K10a2 shows the list. The independent code review comes after the chain's task 7 and covers both parts |
