# T642. Move Folder To… in the menus — Done

- **Why:** ADR 0035 FO4a, §2.1, §2.3, §2.5, §2.6 (FO-Q1, FO-Q4, FO-Q26, FO-Q30, FO-Q35,
  FO-Q37, FO-Q38); task 7 of `plans/fo4a-chain.md`, the last of part FO4a2. T640 built the folder choice window
  (`open_move_folder`, `draw_folder_choice`, `chosen_folder`), which nothing opens yet; T638's run
  (`FolderRun`, `advance_folder`) and T639's Ctrl+Z already take `FolderAction::MoveTo`. This task
  only gives the run its target, so FO4a1's reviewed run is not changed.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/shell.rs` and `shell_text.rs` (the File menu item, no key),
  `crates/rawstride/src/folder_change_text.rs` (the waiting window's title for a move, the
  target's refusal), `crates/rawstride/src/folder_choice_text.rs` (the link reason),
  `docs/glossary.md`, `docs/test-inventory.md`.
- **Looks like:** the menu items as "Rename Folder…" in the same menus (`rename_item`, greyed with
  the reason by `on_disabled_hover_text`); the waiting window as `draw_rename`'s waiting state.
- **What the user will notice:** "Move Folder To…" right under "Rename Folder…" in the right-click
  menu of a tree folder (not a drive), a folder tab, a favourite and a recent folder (greyed when
  not found), a catalog tree folder found on a connected disk (FO-Q26), and in the File menu for
  the active tab's folder; greyed with the same reasons as "Rename Folder…". It opens the "Move
  Folder" window; after "Move", the folder is moved as a rename is: the status line says it is being
  moved, then what was moved where; the tabs, favourites, recent folders, the import's paths, the
  catalog and the tree follow; a tab open on the target folder lists the folder; Ctrl+Z moves it
  back. A folder that cannot be moved at all opens no window and the status line says why (FO-Q35).
- **What:**
  1. **The items** in the six places, each beside its "Rename Folder…" item, with the same
     greying and reasons (`folder_blocked`, `file_rename_reason`, the catalog tree's
     `rename_blocked` and its folder resolved on a connected disk, `FolderText::Missing` for a
     missing favourite or recent folder); a new command for the File menu, no key. Each opens
     T640's window for that folder; T640's `allow(dead_code)` on `open_move_folder` is removed.
     `rename_item` gives only the rename command's text today: the item's command becomes its
     argument (or a sibling function). The new action and command do nothing off Windows, as
     `open_rename` does (`open_move_folder` is `#[cfg(windows)]`).
  2. **The source and the target** (the window itself knows nothing of folders, so N5 can reuse
     it): `open_move_folder` takes the source's spelling on disk first (`folder_spelling`, as
     `open_rename`; a folder not found: `refusal_text(…, Missing)`, no window), so the window's
     line shows it; the shell keeps that source in a field of its own until the window closes;
     Cancel, Esc or a click outside clears it. `chosen_folder` is read where the frame handles the
     folder run, and the run starts as after "Rename" in the rename window (the catalog wait of
     FO-Q30 first), with `FolderAction::MoveTo`. **The target in its spelling on disk** too, read
     at "Move", since the new path is the target joined with the name (`worker.rs:1387`) and
     becomes the tabs', favourites' and catalog's path. The source keeps the spelling read at the
     opening (T636's review: `FollowFolderMove`'s `from` is compared byte for byte).
  3. **A refusal about the target** (gone, not a folder, its drive gone, taken since; from the check
     at "Move" or from `apply`): `refusal_text` names the source and says "the folder no longer
     exists", which is wrong when the target is meant. The status line and the Tasks error list
     get one sentence naming both, in `folder_change_text.rs`: "{source} could not be moved to
     {target}: {the target's short reason}" (T640's `folder_target_reason`), the rest of the run's
     refusal handling unchanged.
  4. **The target's own refusals** (owner, 2026-12-21, ADR 0035 §2.3, §2.5): **a target reached
     through a link** (a junction or folder symbolic link, the target itself or a parent) is not
     allowed in the window, greyed with "This folder is reached through a link." (FO-Q37), in the
     window's check and in the check at "Move", in the shell (`rawstride-metadata` is not
     changed); **the new place counts** in §2.5's wait and refusal (FO-Q38): the run waits as for
     the folder while catalog work runs on a catalog folder holding the new place (the target
     joined with the name) or inside it, and is refused when the new place is, lies in or holds a
     running import's destination or backup folder, with the same texts as for the folder.
  5. **While the catalog wait holds the run** (FO-Q30), its window says "Move Folder", not
     "Rename Folder", with the waiting line and Cancel; nothing else of `draw_rename` changes.
  6. **Texts** (`README.md` rule 13): "Move Folder To…" in `shell_text.rs`; the waiting window's
     title and point 3's sentence in `folder_change_text.rs` (or T640's `move_folder_text`
     title); point 4's link reason in `folder_choice_text.rs`; a glossary row.
- **Protects the files:** the target is checked again by `apply` just before the call (T632);
  everything else is T638's run unchanged: waiting writes sent first, the readers held, the
  watches ended and confirmed, nothing overwritten.
- **Tests to add** (on Windows, through the menus and the drawing, the folders on temporary disk,
  as T638's `rename_folder` tests):
  - the item in each of the six places opens the window for that folder; greyed with its reason
    while an image move or another folder change runs, and for a missing favourite;
  - a move chosen in the window: the folder is at the target, the tab follows with its marking,
    a tab open on the target lists it, a favourite and a recent folder inside it follow, the
    status line says what was moved; Ctrl+Z moves it back;
  - a target given in another letter case than on disk: the tab, favourite and catalog row get
    the spelling on disk;
  - the target removed (or a folder of that name created there) right after "Move", while the run
    is still before `Sent`: refused, nothing moved, the watches started again, point 3's sentence
    naming both folders in the status line and the Tasks error list;
  - Cancel in the window: nothing runs and the kept source is cleared;
  - a favourite that is a junction, and one under a junction, to a folder on the same disk:
    greyed with the link reason, also when picked through the "a folder was picked" function;
  - a move whose new place lies in a catalog folder while catalog work runs on its disk: waits,
    and runs when the work ends; a move into a running import's destination: refused;
  - the catalog wait (as `rename_folder_catalog_wait_allows_a_rating_and_cancel`): the window
    says "Move Folder", Cancel leaves the folder where it is;
  - `shell_text.rs`: the new command's text.
- **Not in this task:** dragging (tasks 8–9); another drive (FO4b); ADR 0021's Copy To… and Move
  To… (N5); any change to T638's run or T639's undo beyond what points 2–5 need.
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–14.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-21 | Blocked | Added (ADR 0035 FO4a, chain task 7). Waits for its cold read |
| 2026-12-21 | Blocked | Cold read (fresh agent; the reviewer checked its cited lines: `rawstride-metadata/src/folder.rs:171`, `folder_change.rs:174-192`, `folder_change_text.rs:44`, `worker.rs:1387`, `main.rs:2480`, `main.rs:16208-16230`, `main.rs:16302`): written in by the reviewer: `rename_item` takes its command and the new action does nothing off Windows (point 1); the source's spelling on disk taken at the window's opening and kept in a field of its own until the window closes, the target's at "Move" (point 2); a refusal about the target gets a sentence naming both folders, since `refusal_text` names the source and would say a folder still there no longer exists (point 3); the test removes the target while the run is before `Sent`. All six places have a "Rename Folder…" item today (`main.rs:27062`, `21050`, `27236-27244`, `26678-26682`, File menu `shell.rs:1386`); a move with Ctrl+Z already works through the run (`main.rs:36775-36806`). Waits for the owner: a target reached through a link (only the source is checked for links, `folder.rs:171`); whether the target counts in FO-Q30's catalog wait and FO-Q23/FO-Q29's import refusal (`before_change` looks only at the source) |
| 2026-12-21 | Open | The owner approved both proposals (ADR 0035 §2.3, §2.5, §4): FO-Q37 a target reached through a link is not allowed, greyed with its reason; FO-Q38 a move's new place counts in the catalog wait and the import refusal as the folder does. Written into point 4, the files (`folder_choice_text.rs`) and the tests |
| 2026-12-21 | Ready for review | Connected all six menus to the folder chooser and move run. Checked disk spelling, linked targets, target refusals, catalog waits, import conflicts and undo. `check.ps1` all OK, 5006 passed, 0 failed, 161 ignored. No Clippy warnings. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 0d2b5a33b50d92c4be016ee5b0022a29df826eec`<br>`Tested state: files 8e5b28619b65ecf1bfde8d1d923ef5828efa3e9febbfb3568fbeb35ee1ca9d00`<br>`Tested state at end:`<br>`Tested state: HEAD 0d2b5a33b50d92c4be016ee5b0022a29df826eec`<br>`Tested state: files 8e5b28619b65ecf1bfde8d1d923ef5828efa3e9febbfb3568fbeb35ee1ca9d00`<br>`Tested state: unchanged during the run` |
| 2026-12-21 | Done | Review: the reviewer's `.\tools\check.ps1` all seven steps OK, 5006 passed, 0 failed, 161 ignored, no clippy warnings; same tested state as the agent's (HEAD 0d2b5a33, files 8e5b2861…); only the named files changed (five code files in one crate: no extra code review, `reviewing.md` §8 point 3). Points 1–6 are there: `folder_items` puts both items in the six places with the same reasons, `LibraryAction::MoveFolder` does nothing off Windows; `open_move_folder` takes the source's spelling on disk and keeps it in `move_source`, cleared by Cancel, Esc and a click outside; `start_chosen_move` spells the target as on disk, checks it again and starts the run at the catalog wait; `move_refusal` names both folders for a refusal about the target; a target reached through a link (itself or a parent) is refused in the window, at "Move" and again before the request (`check_target_path`, FO-Q37); the new place counts in `before_folder` and the import's refusal (FO-Q38); the waiting window says "Move Folder". Tests through the File menu, the tab, the tree, a favourite, a recent folder and the catalog tree; a move with its following and Ctrl+Z; the target taken while the run waits for the writes; a target's spelling followed into the tab, favourite and catalog root; a junction and a folder under it; the target's catalog wait with Cancel and with the run going on; a move into a running import's destination. Accepted as it is: a target removed between the choice and "Move" is reported as "could not be read" (`folder_target_reason`'s sentence for any other refusal), not "no longer exists"; rare, stays here. Leftovers: none. Change log: one Added line. FO4a2 awaits the owner's hand check; FO4a's task 8 is written after it |
