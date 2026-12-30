# T722. K10e: making and renaming groups — Done

- **Why:** ADR 0030 §5.10, K-Q184, K-Q190, K-Q223, K-Q224, K-Q228 and K-Q229. T717 made the file's functions, T720 and T721
  show the groups. Task 4a of [`plans/k10e-chain.md`](../plans/k10e-chain.md).
- **The user notices:** groups can be made and renamed, and a collection gets its group in its window.
- **What must never happen:** a collection or its rules lost, or put in another group than the one chosen; a save over another
  program's change; an image touched.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `collection_window.rs`, `smart_collections.rs`,
  `library_view.rs`, `library_text.rs`, `main.rs`, `lib.rs`; `docs/glossary.md`, `CHANGELOG.md`, `docs/test-inventory.md`.
- **Looks like:** the menu of another heading's "…"; the collection's window; its list of the catalog's folders (`draw_folder_list`,
  `draw_rule_folders`).
- **What:**
  1. **The heading's plus sign** opens a menu with **New Smart Collection…** and **New Group…**, also with the section folded. It is absent
     while the file cannot be read and disabled under a dialog, as today.
  2. **The window of a new group:** Name and Group, Save and Cancel. **Rename…** on a group opens it with the name alone. Save is
     greyed with the reason for an empty name and one that another group in the same place has; a collection may have it (K-Q229).
     No tab opens for a new group.
  3. **The field Group** in the window of a new group and of a collection shows the group with those above it, or Top Level. Its
     button opens a folding list as the Folder rule's: Top Level first, then the groups by name without their numbers, unfolded only
     above the choice, with a folding state of its own. Escape closes the list alone.
     - A new group or collection starts in the group whose tab is shown, otherwise at Top Level (K-Q228). Save as Smart
       Collection… always starts at Top Level.
     - In Edit it shows the collection's group; another one moves the collection in the same write as its name and rules. The name
       is then checked in the chosen group as for a new collection, also when it is unchanged (`checked_name` lets an own name
       pass today).
  4. **After each save** the rows, tabs and numbers follow as after a collection's save. For a new or moved row the section and
     the groups above it are unfolded and the row is scrolled into view.
  5. **Every refusal says why** and changes nothing, as for a collection (K-Q208, K-Q217): the file changed by another program, the
     catalog closed. The window keeps the group it renames, and the chosen group with those above it, as they were when opened or
     chosen, and refuses when any is gone or differs, since a file read again can hold another group with the same identity. A
     starting group that is gone before anything is chosen becomes Top Level. `GroupNameInUse`, `UnknownPlace` and `MoveIntoItself` get
     texts of their own.
  6. **Folders that could not be saved** (`save_followed_folders`, and at closing): collections are counted by identity, also when
     one is moved twice in one poll, and where two have one name both are named with their groups. `follow` and
     `unsaved_names` keep their results; the identities come from a function beside them. The question of Remove… on a
     collection names its group when another collection has the name.
  7. **The windows hold the program** in every place where `collection_window` does today: keys, dropped files, other dialogs. It stays
     the only field: an enum of its kinds, or one state for all, drawn from `draw_collection_window`. Closing the program is
     not held; nothing typed is saved, as today.
- **Tests to add:**
  - through the drawing and the clicks, for each of points 1 to 4: the file, the rows, the tab and the unfolded groups afterwards;
  - Edit into a group that has the name already, untouched and changed: refused, the file byte for byte as before;
  - every refusal of points 2 and 5, the file read again with another group under the chosen identity among them;
  - a folder that the catalog moves while the window is open, with another group chosen;
  - through the key loop, as the collection's window has: shortcuts and dropped files do nothing, Escape as there;
  - two collections of one name, in different groups and in the same, in each text of point 6;
  - 10,000 groups in each other: the list is drawn within a fixed number of frames, without a crash.
- **Not in this task:** Move to Group… and Remove… on a group (4b); dragging; an undo.
- **Rules:** `AGENTS.md` §3, §5 and §7; `README.md` rules 13 and 14; `docs/TESTING.md` §4.8. Existing tests keep their assertions. Those
  that click the plus sign or build the window's state get other steps only; the plus sign's text may change in `library_text.rs`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Added, task 4 of the chain, with moving and removing. Waits for its cold read |
| 2026-12-30 | Open | Cold read (a fresh agent; the reviewer checked its findings in the code). Too large, so cut in two with the owner's yes; this is the first half. Written in: a name checked in the chosen group; groups compared with what they were, not by identity alone; the folding list instead of a combo box; one state for the windows; the section and the row seen; the texts |
| 2026-12-30 | Ready for review | Points 1–7 built. **The window's state:** `collection_window` stays the only field; its draft is the enum `WindowDraft`, a collection's or a group's. Both have a `GroupField`, which holds the chosen group and the open list with its own folding, so that task 4b can use it. **How the chosen group is compared:** the field keeps the whole path from the top as it was when the window opened or the group was chosen, each group with its identity, name, place and unknown fields, and Save is greyed unless the list as last read gives the same path. A renamed group is compared whole too. A starting group that is gone gives way to Top Level when the file is read again. **Edit** saves with `change_in`, one write for the group, the name and the rules. **Point 6:** `follow_ids` and `unsaved_ids` beside the old functions.<br>Run on Linux: `cargo fmt --all --check`; clippy for the Windows target with the tests, no warning but the known one about rc.exe; the crate's library tests, 2130 passed and 35 failed, the 35 known on Linux; the program's tests that Linux builds, 819 passed and 60 failed, all 60 as in T720. The tests of connected catalog folders were run in the scratch copy of T720 and T721 with the stand-in drive: all 21 new ones pass, and the collection, group, window and library tests fail only where they fail without the change; `offline_loupe_does_not_read_file_metadata…` failed once in a wide run and passed three times alone. The new tests with those of `collection_window.rs` and `smart_collections.rs` 24 times, 12 of them beside eight busy loops: no failure. 21 faults put in one at a time: each made a test fail. The menu, the windows and the list were drawn to pictures in both themes, each scene looked at in one of them. `check.ps1` not run (Windows).<br>For the review: the list of folders of a Folder rule shares its rows with the list of groups, and now scrolls to the chosen row's name instead of the middle of the row, which can lie outside what is seen in a deep tree; a path of more than six groups is shortened in the middle; a new collection's window is still titled New Collection, while the menu says New Smart Collection…; two old tests that click the plus sign got the step in the menu, and the body of the test of keys and dropped files became a helper that the new test uses too. `lib.rs` needed no change |
| 2026-12-30 | Ready for review | `check.ps1` on GitHub (Windows, run 52747728341): one new test failed, `two_collections_of_one_name_are_named_as_two_with_their_groups`; 6183 passed, 176 ignored. A fault of the test: it made its next catalog in the folder of one that was still open, which only Windows refuses. The reviewer closes the first one before; the program is unchanged |
| 2026-12-30 | Done | Review: approved. The reviewer read the program code and the new tests against points 1 to 7, looked at the pictures of the menu, the windows and the list, and found no fault in the program. The menu that can open in the first frame after a dialog needs nothing: a choice in it does nothing. `offline_loupe_does_not_read_file_metadata_or_show_exports` failed once on the Linux copy only. `check.ps1` on GitHub (Windows, run 52751143678) all OK, the new tests among them: 6184 passed, 0 failed, 176 ignored.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 3ad24bc5eef30a8aae39938fe38ac9de1477a19a<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run |
