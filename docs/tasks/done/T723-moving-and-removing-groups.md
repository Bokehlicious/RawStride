# T723. K10e: moving and removing groups — Done

- **Why:** ADR 0030 §5.10, K-Q185, K-Q190, K-Q192, K-Q224 and K-Q227. T717 made `move_collection`, `move_group` and `remove_group`;
  T722 made the windows and the list of groups. Task 4b, the last, of [`plans/k10e-chain.md`](../plans/k10e-chain.md).
- **The user notices:** Move to Group… in the right-click menu of a collection and of a group, and Remove… in a group's.
- **What must never happen:** a collection, a group or rules lost, by a move or by removing a group; anything put in another
  group than the one chosen; a save over another program's change; an image touched.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `collection_window.rs`, `smart_collections.rs`,
  `library_view.rs`, `library_text.rs`, `main.rs`; `docs/glossary.md`, `CHANGELOG.md`, `docs/test-inventory.md`.
- **Looks like:** T722's list Choose Group (`draw_window_list`, `draw_group_list`); the question of Remove… on a collection.
- **What:**
  1. **Move to Group…** opens a window that names what is moved, with T722's list, opened at where it is now, and the buttons Move
     and Cancel. The list is the window itself, so Escape closes the whole window, as Cancel.
     - Only the button Move is greyed: every row can be selected, and the checks are made for the selected row alone, in this
       order: where it is now, in itself, the name taken.
     - Move is greyed without a text where it is now. It is greyed with the reason where the name is taken (K-Q224; a group and a
       collection may share one, K-Q229), and for a group itself and those in it.
     - It works for a collection that cannot be opened; its rules stay as they are in the file.
     - After a move the rows, tabs and numbers follow, and the row is seen, as after T722's saves.
  2. **Remove…** on a group asks first, also for an empty one. The question names the group and says that the collections and groups in
     it are kept and move up one level, and that no image is removed; for an empty group it says only the last. The focus is on
     Cancel. Afterwards the group's tab is closed (K-Q227), the names stay as they are (K-Q224), and what moved up keeps its folding.
  3. **Every refusal says why** and changes nothing (K-Q208, K-Q210, K-Q217): the file changed by another program, the catalog closed,
     and what is moved or removed, or the group chosen with those above it, gone or another than when the window opened or the row was
     selected. The window's reasons are in the window; those of the question in a message, as for a collection. For a removed
     group, "another" is itself or any group above it, compared as T722 compares the chosen group; what it holds may have changed.
     - The path of the selected group is kept as it was when its row was clicked, never made from the list at Move. When the file is
       read again or the catalog comes back, the window's list is made again. A choice that is gone or another stays refused with its
       reason until a row is clicked, also the same row.
     - The move and the removal have texts of their own where today's speak of saving, typing, Edit… or Rename….
  4. **Names in the texts:** a collection as `collection_names` gives it, a group with those above it when another group has the
     name.
  5. **The program is held** wherever `collection_window` and `remove_collection_question` do it. They stay the only two fields: the
     move is a kind of `WindowDraft`, and the question is of a collection or of a group. A held collection follows
     folders that move (`follow_folder_move`).
- **Tests to add:**
  - through the menus, the drawing and the clicks: a collection and a group moved in, out and to Top Level, the row deep down
    seen, the tabs' images and the numbers afterwards; a collection that cannot be opened, its rules in the file as they were;
  - Remove… on a group in a group that holds collections, groups and a collection that cannot be opened, with a name that the
    level above has already: everything left, one level up, with its rules; its tab closed, other tabs kept; Cancel and Escape change nothing;
  - every refusal of points 1 and 3, the file byte for byte as before, with another group under the same identity among them;
  - through the key loop, as T722's: shortcuts and dropped files do nothing under the window and the question; Escape as there;
  - two groups of one name in the texts; a folder that moves while either is open;
  - 10,000 groups in each other, all unfolded: Move greyed with its reason for the top one itself, one in the middle and the
    deepest; the top one removed, without a crash.
- **Not in this task:** dragging rows; several at once; an undo; removing a group with what it holds.
- **Rules:** `AGENTS.md` §3, §5 and §7; `README.md` rules 13 and 14; `docs/TESTING.md` §4.8. Existing tests keep their assertions;
  those that build the question's state may follow its new form. `name_mut` may give an
  `Option`, since a move has no name; the tests that call it only unwrap it. Two windows in one test need folders of their own names.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this task's file. The reviewer
  writes the hand check's list before Done.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Added, task 4b of the chain. Waits for its cold read |
| 2026-12-30 | Open | Cold read (a fresh agent; the reviewer checked its findings in the code). Written in: the chosen path kept from the click; the list made again when the file is read again; only the button greyed, for the selected row alone; the removed group compared with those above it; texts of its own; Escape. No question to the owner |
| 2026-12-30 | Ready for review | Points 1–5 built. **How the choice is kept and compared:** Move to Group… is the kind `Move` of `WindowDraft`. Its `MoveDraft` holds the collection or the group as it was when the window opened, and a `GroupField` of T722: the whole path from the top, taken from the list when a row is clicked, also the row that was selected already. Move is greyed unless the list as last read has the moved one unchanged and gives the same path; then come where it is now, itself or below, and the name. When the file is read again the list is made anew and opens at the choice, but the choice stays as it was until a row is clicked. **How the question's state is made:** `RemoveCollectionQuestion` holds `AskedToRemove`, a collection as before, or a group with its identity, its path as a `GroupField`, and whether it was empty; what it holds is not compared. `smart_collections.rs` needed no change.<br>Run on Linux: `cargo fmt --all --check`; clippy for the Windows target with the tests, no warning but the known one about rc.exe; the crate's library tests, 2135 passed and 35 failed, the 35 known on Linux; the program's tests that Linux builds, 819 passed and 60 failed, all 60 as in T720. The tests of connected catalog folders were run in the scratch copy with the stand-in drive: the 17 new ones pass, and in two runs the collection, group, window and library tests failed only where they also fail in the build of T721. The new tests with those of T722, `collection_window.rs`, `smart_collections.rs` and `library_text.rs` 24 times, at least 8 of them beside eight busy loops: no failure. 37 faults put in one at a time: each made a test fail. Two passed at first: keys under the question, which its focused Cancel also stops, so the test now presses them without a focus too; and a held collection of the question not following its folder, which a test from before catches. The menus, the window and the question were drawn to pictures and looked at in both themes. `check.ps1` not run (Windows).<br>For the review: a test that built the question's state follows its new form, and two places in the tests of T722 unwrap `name_mut`; the check of the moved one comes before that of the chosen group, so a moved one that is gone or another gives its own reason whatever is selected; for the chosen group the window uses the texts of T722; after a removal two groups or two collections beside each other can have one name, as the decision says, and the glossary says so for groups |
| 2026-12-30 | Done | Review: approved. The reviewer read the program code and the new tests against points 1 to 5, looked at eight of the pictures of the menus, the window and the question, and found no fault. The hand check's list is in the chain. `check.ps1` on GitHub (Windows, run 52764654433) all OK, the new tests among them: 6206 passed, 0 failed, 176 ignored.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD b6b183f380389b1dcb79151132c255517bae47a2<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run |
