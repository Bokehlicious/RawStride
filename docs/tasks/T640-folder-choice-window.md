# T640. The folder choice window — Open

- **Why:** ADR 0035 FO4a, §2.3 (FO-Q4, FO-Q5, FO-Q6, FO-Q34–FO-Q36), §2.5; task 6 of `plans/fo4a-chain.md`, the
  first of part FO4a2. "Move Folder To…" chooses its target in a window that offers the favourites
  and recent folders and a button for the folder dialog. ADR 0021's Copy To… and Move To… for images
  (N-Q11, step N5) will use the same window with their own check, so the window knows nothing of
  folders being moved: the caller gives it what is moved, the check of a target and its texts.
  Task 7 puts "Move Folder To…" in the menus and runs the move (T638's run); here the window is
  only built.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/folder_choice.rs` (new, plain Rust),
  `crates/rawstride/src/folder_choice_text.rs` (new), `crates/rawstride/src/lib.rs` (`mod`,
  `pub use`), `crates/rawstride/src/main.rs` (the window's drawing and state),
  `docs/glossary.md`, `docs/test-inventory.md`.
- **Looks like:** the Rename Folder window (`draw_rename`: `egui::Modal`, heading, lines, button
  row, a reason in the error colour); its target rows as the library's favourite and recent rows,
  in a row function of its own built from `draw_folder_list`'s parts (`paint_folder_row` with
  selection, `icon_and_name_x`, the folder icon, `colours.selection_text` for a selected row as
  `draw_tree` uses it, the list's name, the full path as tooltip, a missing folder greyed with
  `LibraryText::FolderNotFound`); no right-click menu. `draw_folder_list` itself is not changed
  (it is tied to the library's actions and paints no selection).
- **What the user will notice:** nothing yet: the window is opened only by task 7's menu item. When
  it is: a window "Move Folder" naming the folder, the favourites, then the recent folders, a
  button that opens the Windows folder dialog, "Move" and "Cancel". A target that is not allowed is
  greyed with a short reason on a wrapped line under it, and cannot be chosen (FO-Q34).
- **What:**
  1. **The list** (`folder_choice.rs`): the favourites in their order, then the recent folders not
     already among them (compared as Windows compares paths, as `at_or_under` does), each with its
     list name, whether it exists, and the reason it is not allowed (`None` when allowed). Plain
     Rust without I/O: the existence and the reasons come from functions the caller gives.
  2. **The reasons for a folder move** come from `rawstride_metadata::folder::check(source,
     Change::MoveTo(target))`'s `Refusal`, each shown as a short reason of its own about the target
     (FO-Q34, in `folder_choice_text.rs`, not `refusal_text`'s sentences, which start with the
     moved folder's path and say "could not be"): the folder itself; a folder inside it; it is
     already there (its current parent); a memory card; already holds a folder of that name;
     another drive, which comes in a later version (until FO4b); and one reason for a target that
     cannot be read (any other refusal). The check opens the disk, so it runs only for targets that
     exist, when the window opens and once for a folder picked in the dialog, never every frame
     (FO-Q36). A folder not found is greyed as in the library, without a reason of its own.
     **A folder that cannot be moved at all** (a memory card, a drive's root, a link, gone; the
     refusals about the source): the window does not open and the status line says why with
     `refusal_text`, as Rename Folder does (FO-Q35); the window's opener reports this to its caller.
  3. **The window** (`main.rs`): a click on an allowed row selects it (marked as a selected row);
     "Move" is greyed until an allowed target is selected; the folder dialog (`pick_folder`,
     starting in the folder's parent) adds its folder as the selected target, with its reason if it
     is not allowed; "Move" closes the window and leaves the chosen target for the caller (task 7);
     "Cancel", Esc and a click outside close it with nothing chosen. The window counts as a dialog
     (`dialog_open`), so keys and other windows wait while it is open, as for Rename Folder; it is
     not opened while another dialog is open (as `open_rename`), and it is drawn each frame beside
     `draw_rename` (`main.rs`, the frame's dialogs).
     **The folder dialog in tests:** the button only asks for the dialog; its answer reaches the
     window through one function ("a folder was picked") that the button's code and the tests both
     call, so no test opens the real, blocking Windows dialog.
  4. **Texts** (`README.md` rule 13, in `folder_choice_text.rs`): the window's title and its line
     naming the folder, the section headings (or `LibraryText`'s "Favorites" and "Recent"), the
     dialog button and its dialog title, "Move", "Cancel", the targets' short reasons (point 2);
     new glossary rows if needed. The window's
     title and line come from the caller, so N5 can give its own.
  5. Until task 7 opens it, the function that opens the window is used only by the tests; an
     `allow(dead_code)` on it says so and is removed in task 7.
- **Tests to add:**
  - `folder_choice.rs`: favourites first, recent folders after them without a folder already in
    the favourites (another letter case too), a missing folder marked, the reasons as the given
    check gives them;
  - on Windows, through the drawing (the window opened directly, the folders on temporary disk):
    favourites holding the folder itself, a folder inside it, its parent, a folder already holding
    one of its name and an allowed folder: each disallowed row shows its sentence and cannot be
    selected, "Move" greyed; the allowed row selected, "Move" chooses it and the window closes;
    "Cancel" chooses nothing; a folder given through the "a folder was picked" function (point 3)
    shown and selected, or shown with its reason; the window not opened while another dialog is
    open; a folder removed before the window opens: no window, the status line;
  - `folder_choice_text.rs`: each text, a placeholder filled; each target reason different.
- **Not in this task:** the menu items and the move itself (task 7); dragging (tasks 8–9);
  another drive (FO4b); ADR 0021's Copy To… and Move To… (N5).
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–14.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-21 | Blocked | Added (ADR 0035 FO4a, chain task 6). Reviewer's choices: a click selects a row and "Move" confirms (no move on a single click); the reasons are `refusal_text`'s sentences; the check runs at the window's opening and once for a picked folder. Waits for its cold read |
| 2026-12-21 | Blocked | Cold read (fresh agent; the reviewer checked its cited lines: `main.rs:26944`, `main.rs:28111`, `rawstride-metadata/src/folder.rs:183-210`): the rows get a row function of their own from `draw_folder_list`'s parts, with selection and no menu; the window drawn beside `draw_rename` and not opened over another dialog; the folder dialog's answer through one function the tests call, so no test opens the real dialog. Nothing found that could harm the files (`folder::apply` checks again just before the move). Waits for the owner: how a reason is shown on a row (the `refusal_text` sentences start with the moved folder's full path, are cut off on a one-line row, and some read wrongly for a target); what happens when the moved folder itself cannot be moved (a card, a drive's root, a link, gone); whether a slow opening with a sleeping network drive in the lists is accepted |
| 2026-12-21 | Open | The owner approved the three proposals (ADR 0035 §2.3, §4): FO-Q34 a short reason of its own on a wrapped line under the target; FO-Q35 no window for a folder that cannot be moved at all, the status line says why; FO-Q36 only targets that exist are checked, a slow opening accepted (`known-limits-accepted.md`). Written into points 2 and 4, the notice and the tests |
