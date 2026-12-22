# ADR 0035: Renaming and moving folders

- Status: **accepted by the owner (2026-12-11):** every question in §4 answered, the proposals
  approved as written. Before that **proposed** the same day (the owner's wish). Nothing is built,
  installed or added as a dependency by this ADR. Each step in §5 becomes its own task, with its own
  approval and commit.
- **Decided by the owner, 2026-12-11**, beyond the first proposal:
  - a folder can be moved by **dragging** it in the library (FO-Q4, FO-Q17);
  - **dragging moves, also to another drive** (FO-Q5): when the owner changes a folder's place in
    RawStride it is to move the files to another disk, not to back them up (backups are made
    outside RawStride). No key turns a drag into a copy (FO-Q20); a move to another drive asks
    first, since it cannot be undone (FO-Q19);
  - a source that cannot go to the Recycle Bin (a network share, a Recycle Bin turned off, a
    folder too large for it) is deleted permanently only after a question, once the copy is
    verified (FO-Q21); the one exception to ADR 0018's rule;
  - dragging **images** to a folder is added to ADR 0021 (its §7, N-Q20–N-Q24, step N6).
- **Moved and split by the owner, 2026-12-14 (FO-Q16 changed):** the steps within one drive
  (FO1, FO3a, FO4a) come after ADR 0030 K9 and before ADR 0028 L6; the move to another drive
  (FO2, FO3b, FO4b) stays after ADR 0021 N6. FO4a therefore builds Move Folder To…'s folder
  choice (the folder dialog with favourites and recent folders, as N-Q11) and the drag and drop
  look of §2.4; ADR 0021's shell steps and N6 reuse them. Until FO4b, a drag or a Move Folder To…
  to another drive is refused with a line saying it comes later. **FO1, FO3a and FO4a done**
  (T632, T634–T640, T642–T644), hand-checked by the owner 2026-12-22.
- **Amended by the owner, 2026-12-22:** deleting a folder to the Recycle Bin (§2.10,
  FO-Q39–FO-Q54, step FO5). **FO5 done** (T645–T649), hand-checked by the owner 2026-12-22.
- Date: 2026-12-11
- Related:
  - ADR 0021 (renaming, copying and moving **images**): this ADR does the same for a **folder**,
    and reuses its folder choice (N-Q11), its move to another drive (N-Q12), its undo (N-Q16) and
    its card rule (N-Q13); its §7 adds dragging images, with the same rules as §2.4 here;
  - ADR 0017 U4 (favourites and recent folders), U9b with T169–T174 (the move as a request to the
    metadata worker, the undo list);
  - ADR 0018 (the Recycle Bin and the card rule, §2.6);
  - ADR 0005 (the import's verified copy, `pw_ingest::copy_verified`);
  - ADR 0007 §9.5 (the write journal, recovered at start);
  - ADR 0026 (the folder watcher; F-Q4, a tab whose folder is renamed outside RawStride) and
    `known-limits.md`, "The folder watcher" (the parent of a watched folder cannot be renamed);
  - ADR 0030 (the catalog: K-Q46, K-Q48 and K6d's Locate Folder…, K-Q91, which moves a folder's
    rows without reading the images again);
  - ADR 0029 (editor profiles and the exports linked to an original).

## 1. Context

- Today a folder is renamed or moved in File Explorer. RawStride then sees it only from the
  outside: an open tab keeps its files and says the folder is gone (F-Q4); a favourite or a recent
  folder is greyed as "Folder not found"; the catalog sees every image in it as Missing and the
  same images as new ones at the new place (K-Q48), so they are read again; and with a tab open on
  a folder inside it, Windows refuses the rename ("Access denied", `known-limits.md`), because
  RawStride's watch holds the subfolder.
- Done from inside RawStride, all of this can follow the folder at once: the tabs, the favourites,
  the recent list and the catalog's rows, and the watches can be ended first so Windows allows it.
- What exists: T169's `move_group` and `fileops::move_new` (`MoveFileExW` without
  `MOVEFILE_COPY_ALLOWED`, so only within one drive); the import's verified copy
  (`copy_verified`); the Recycle Bin (ADR 0018) and the card rule (`pw_ingest::volumes`, ADR 0018
  §2.6); the folder dialog of File ▸ Open Folder…; the right-click menus of a tree folder, a folder
  tab, a favourite and a recent folder (U4-Q3); the undo list of U9b; the watcher's `set_folders`
  and `wait_until_applied` (T247). Not built yet: the catalog's moving of rows (K-Q91, K6d), ADR
  0021's move to another drive (N4), and any dragging in the library (the shell has none today).
- **Within one drive**, a folder renamed or moved is **one** operation in Windows: the whole
  folder changes name at once or not at all, so no journal and no temporary names are needed.
  **To another drive** it is two: every file is copied, then the originals are removed; that needs
  a verified copy, a check of free space, progress, and a journal for a crash between the two.

## 2. Decision

### 2.1 The commands

- **"Rename Folder…"** and **"Move Folder To…"** in the right-click menu of a folder in the tree, of
  a folder tab and of a favourite or recent folder, and in the File menu for the active tab's folder
  (FO-Q1). No keys: F2 renames images (ADR 0021 N-Q17). **Also in the catalog tree's right-click
  menu**, on a folder found on disk (decided, owner, 2026-12-20, FO-Q26).
- **Dragging** a folder in the tree onto another folder in the tree, a favourite or a recent folder
  moves it there (decided, FO-Q4; §2.4).
- One folder at a time (the tree has no marking of several folders), with everything in it:
  images, sidecars, subfolders and files RawStride does not show (FO-Q2).

### 2.2 Renaming

- A window with a name field holding the current name (FO-Q3). The new name is checked before
  anything happens, and "Rename" is greyed with the reason shown while it is not allowed:
  - a name Windows does not accept (`\ / : * ? " < > |`, a reserved name such as `CON`, a name
    ending in a space or a dot) is **refused, not changed silently** (as ADR 0021 N-Q8);
  - a folder of that name already in the same place is refused;
  - a change of case only (`summer` → `Summer`) is allowed.

### 2.3 Moving

- **"Move Folder To…"**: the target folder is chosen with the folder dialog; the window also
  offers the favourites and recent folders (as ADR 0021 N-Q11) (FO-Q4).
- **Within one drive:** the same single operation as a rename.
- **To another drive** (decided, FO-Q5): as ADR 0021 N-Q12 for images, for the whole folder:
  1. free space on the target drive is checked first; too little refuses the move with the sizes;
  2. every file is copied by the verified copy into a temporary folder beside the target
     (`.pwpart-<name>`), subfolders included;
  3. when every file is verified, the temporary folder gets its final name;
  4. the source folder goes to the Recycle Bin as one item.
  **When the source cannot go to the Recycle Bin** (decided, FO-Q21): a network share, a drive
  whose Recycle Bin is turned off (by the user or a policy), or a folder too large for the drive's
  Recycle Bin (ADR 0018 B-Q6, B-Q14). Then, **after** the copy is verified, a question names the
  reason: "The copy on D:\Archive is verified. The originals cannot go to the Recycle Bin (too
  large). Delete them permanently?" **Yes** deletes the source permanently; **No** keeps both, and
  the status line says that the copy and the original are both there. The question comes every
  time; there is no "don't ask again". This is the one exception to ADR 0018's rule that RawStride
  never deletes permanently.
- Refused for both: a target inside the folder itself; a target that already holds a folder of
  the same name (no merging, FO-Q6).
- **The window's targets** (decided, owner, 2026-12-21, FO-Q34–FO-Q36): a target not allowed is
  greyed with a short reason of its own on a wrapped line under it ("This is the folder itself.",
  "Already holds a folder named Summer.", "Another drive: comes in a later version." and so on),
  not the long sentence of §2.8 (FO-Q34). A folder that cannot be moved at all (a memory card, a
  drive's root, a link, gone) opens no window; the status line says why, as for Rename Folder
  (FO-Q35). The targets are checked on disk when the window opens, only those that exist; a
  sleeping network drive among them can make the window open slowly, which is accepted (FO-Q36).
- **A target reached through a link** (a junction or a folder symbolic link, the target itself or
  one of its parents) is not allowed: greyed with the reason "This folder is reached through a
  link."; the real folder is chosen with the folder dialog instead, so the tabs and the catalog
  never keep the folder under a second path (decided, owner, 2026-12-21, FO-Q37).

### 2.4 Dragging (decided, FO-Q17–FO-Q20)

- A drag starts only after the pointer has moved a few pixels with the button held, so a click
  still opens the folder as today.
- While dragging, the folder under the pointer is marked as the target, and a line beside the
  pointer says what will happen ("Move to Summer", "Move to D:\Archive"). A collapsed folder held
  under the pointer for about one second opens; near the tree's top or bottom edge the tree
  scrolls. **Esc** or releasing outside a target cancels.
- A target that is not allowed (the folder itself or one inside it, a memory card, a folder that
  already holds one of the same name, the source on a card) is not marked, and the pointer shows
  that the drop is not allowed (FO-Q18).
- **Within one drive** the drop moves at once, without a question; the status line says what was
  moved and Ctrl+Z undoes it. **To another drive** a short question comes first ("Move 'Summer'
  to D:\Archive? The originals go to the Recycle Bin."), since that move cannot be undone (FO-Q19).
- A drag always moves; no key turns it into a copy (FO-Q20).
- The drawing follows the library's own rows (`docs/tasks/README.md` rule 14): the target is
  marked as a hovered row, not with egui's default drag look.

### 2.5 What is refused before anything happens

- **A memory card** (FO-Q7): moving or renaming a folder on a removable drive or a drive with
  `DCIM` at its root (ADR 0018 §2.6, ADR 0021 N-Q13).
- **A drive's root**, and a folder that is the import's destination while an import runs (FO-Q8);
  also a folder inside the destination or holding it, since the import writes into dated
  subfolders (decided, owner, 2026-12-20, FO-Q23). The import's backup folder is refused in the
  same way, itself, a folder inside it and one holding it (decided, owner, 2026-12-21, FO-Q29).
- **A folder that is itself a link** (a junction or a folder symbolic link) is refused; it is
  renamed or moved in File Explorer (decided, owner, 2026-12-20, FO-Q22).
- **A folder whose name ends in a dot or a space**, and a folder inside one, is neither renamed
  nor moved, and nothing is moved into it, as Delete Folder… already refuses it: Windows could
  read its path as the folder beside it (decided, owner, 2026-12-22, FO-Q55).
- **A folder that holds a catalog folder, or lies inside one, on a disk whose catalog check is
  running** waits until the check is done (FO-Q9); so does any other catalog work on that disk
  (indexing, reads after a write), which opens its files (decided, owner, 2026-12-20, FO-Q24).
  While it waits, the window stays open with the line that it waits and a Cancel button; nothing
  is locked meanwhile: the folder's images are refused for writes, X, P, Delete and Ctrl+Z only
  from when the change itself starts until it is done (decided, owner, 2026-12-21, FO-Q30).
- **For a move, the place the folder lands counts too** (decided, owner, 2026-12-21, FO-Q38): the
  move waits as above while catalog work runs on the disk where a catalog folder holds the new
  place or lies inside it, and is refused when the new place is, lies in or holds a running
  import's destination or backup folder.

### 2.6 Doing it

- **As a move (T170, ADR 0021 N-Q14):** a request to the metadata worker, run after every write
  already sent; ratings still waiting in the shell's queue are sent first; the view cores and the
  thumbnail work release the files in the folder first (FO-Q10).
- **The watches** of the folder and of every open folder inside it are ended, and the operation
  waits for the watcher to confirm (`wait_until_applied`), so Windows allows it (FO-Q10).
- **Within one drive, one call** renames or moves the folder (`MoveFileExW` without
  `MOVEFILE_COPY_ALLOWED`, as `move_new`). If Windows refuses, nothing has changed: the watches
  start again and the reason is shown (§2.8).
- **To another drive** (§2.3) the copy runs as a task in the Tasks area with its progress; **Stop**
  removes the temporary folder and leaves the source untouched. A **move journal** beside the write
  journal (`%LOCALAPPDATA%`, ADR 0007 §9.5) holds the source, the temporary and the final path
  before the first file is copied, and is removed when the source is in the Recycle Bin, deleted
  after the question of §2.3, or kept by its answer No (FO-Q12).
- **After a success, everything RawStride keeps follows to the new path** (FO-Q11):
  - every open tab on the folder or a folder inside it is opened again on the new path, as when
    the folder is opened: its marking, current image and filter follow by file name, its ratings,
    metadata and thumbnails are read again from the files, and its watch starts again on the new
    path (decided, owner, 2026-12-21, FO-Q28); a tab open on the target folder is listed again;
  - favourites and recent folders on the folder or inside it, in `settings.txt`; also the import's
    destination folder and its metadata template file (decided, owner, 2026-12-20, FO-Q25), and
    its backup folder (decided, owner, 2026-12-21, FO-Q29);
  - the catalog: within one drive, the rows of the folder and its subfolders are moved without
    reading the images again (K-Q91's function, built for this or in K6d, whichever comes first),
    and a catalog folder renamed itself gets its new path in the catalog's `roots` table. To another
    drive, or out of or into a catalog folder, the catalog does as K-Q46: the old rows are removed,
    and the new place is read if it lies in a catalog folder.
  - Each of these is updated even if another fails; one that fails is shown in the Tasks error
    list and is repaired the way it is today after a rename in File Explorer (the catalog's check
    finds Missing and new images; a favourite is greyed and can be removed).
- **A crash** (FO-Q12):
  - within one drive, after the rename but before the paths are updated: the same state as a
    rename in File Explorer today (F-Q4, K-Q48); nothing is lost;
  - to another drive: at the next start the move journal is read. A temporary folder still there
    is removed and the source is left as it was. A target with its final name whose source is still
    there is checked again (every file present with the same size); then the source goes to the
    Recycle Bin, or the question of §2.3 is asked again where it cannot. If the check fails,
    nothing is removed and the user is told both paths.

### 2.7 Undo

- **Ctrl+Z** renames or moves the folder back within one drive, in U9b's undo list (20 steps, the
  session only), as for a same-drive move of images (ADR 0021 N-Q16) (FO-Q13). An undo that Windows
  refuses (a file is open, the old name has been taken since) is shown and leaves the folder where
  it is; the step is removed from the list, as for images (decided, owner, 2026-12-20, FO-Q27).
- **While catalog work runs on the disk** (§2.5), Ctrl+Z on a folder step is refused with a
  sentence saying it can be undone when the catalog has finished; the step stays on the list and
  nothing waits to run by itself later (decided, owner, 2026-12-21, FO-Q31).
- **A folder renamed outside RawStride** after the change, with another folder given its new name
  since: Ctrl+Z acts on the folder now at that path; accepted as a known limit, the undo list
  being for the running session only (decided, owner, 2026-12-21, FO-Q32).
- **The status lines say it is an undo:** "Renamed … back to …" and "Moved … back to …"; the menu
  item stays "Undo Move" (decided, owner, 2026-12-21, FO-Q33).
- A move to another drive is not undone (the source is in the Recycle Bin or, after the question
  of §2.3, deleted; as ADR 0021 N-Q16).

### 2.8 What the user sees when it goes wrong

- A refusal before anything happens (§2.2–§2.5): the window says why and the button is greyed; a
  drag shows the target as not allowed.
- Windows refuses the operation: the status line and the Tasks error list say so, in one sentence
  per cause: a file in the folder is open in another program (Windows does not say which), no
  permission, the folder no longer exists, the drive is gone, too little free space.
- A copy to another drive that fails or is stopped: the temporary folder is removed, the source
  is untouched, and the file that failed is named.
- Nothing is ever overwritten by these commands, and nothing is removed permanently except after
  the question of §2.3 (FO-Q21).

### 2.9 Other programs

- **The files' contents are never changed**, also where another program has stored the old folder
  path: the owner's RAW editor's own database, an exported image's link to its original kept outside
  the folder (ADR 0029), shortcuts. Whether the owner's RAW editor still finds its edits after a
  folder is renamed (its edit files lie beside the images and follow them) is checked on the
  owner's real files before FO1 (level C, as ADR 0021 N-Q4) (FO-Q14).
- **Checked by the owner, 2026-12-20 (FO-Q14):** on copies of the owner's files, a folder renamed
  and a folder moved within one drive in File Explorer: DxO PhotoLab still showed the edits, and,
  since it works from the folders on disk, it showed the new name and place by itself, as File
  Explorer does. Nothing in RawStride has to follow for it.

### 2.10 Deleting a folder (FO5; decided, owner, 2026-12-22, FO-Q39–FO-Q54)

**Walkthrough (the step's goal):** the user right-clicks a folder and chooses "Delete Folder…". A
window says what goes along: "Move the folder Sommar to the Recycle Bin? It holds 412 images, 38
other files and 3 subfolders (18.2 GB). You can restore it from the Recycle Bin in Windows." The
folder's full path stands on a line of its own under the question (FO-Q52). The buttons are Delete
and Cancel, Cancel the default. After Delete the whole folder is in the Recycle
Bin; its tabs are closed, and it is gone from the tree, the favourites, the recent folders and the
catalog. If it cannot be done, RawStride says why.

While catalog work runs on the folder's disk, the delete waits as a rename does (§2.5, FO-Q24,
FO-Q30).

## 3. Edge cases (`docs/tasks/reviewing.md` §6)

| Case | Answer |
|---|---|
| One folder and several | One folder at a time (FO-Q2); its subfolders go with it |
| The import | Refused on the destination while an import runs (FO-Q8); a finished import's register file in the folder moves with it |
| A folder with no images RawStride shows | Allowed: the folder is moved as a whole |
| A failure halfway, one drive | Windows does the operation whole or not at all; after it, each kept path is updated on its own (§2.6) |
| A failure halfway, another drive | The temporary folder is removed; the source is untouched (§2.8) |
| A crash | One drive: as a rename in File Explorer today; another drive: the move journal (FO-Q12) |
| A name typed by the user | Checked before the button is allowed; never changed silently (§2.2) |
| A drop on the wrong folder | One drive: Ctrl+Z; another drive: the question before anything happens (FO-Q19) |
| A file open in another program | Windows refuses; the message says a file in the folder is open (§2.8) |
| A network folder | Allowed; a network share counts as another drive unless it is the same share; a watch that cannot start again falls back as in ADR 0026 F-Q3 |

## 4. Questions (answered by the owner, 2026-12-11: the proposals approved, FO-Q4, FO-Q5 and FO-Q21 decided)

| # | Question | Answer |
|---|---|---|
| FO-Q1 | Where the commands are | "Rename Folder…" and "Move Folder To…" in the right-click menus of a tree folder, a folder tab, a favourite and a recent folder, and in the File menu (the active tab's folder); no keys |
| FO-Q2 | How many folders | One at a time, with its subfolders |
| FO-Q3 | The rename window | A name field with the current name, checked as it is typed |
| FO-Q4 | Choosing the target | **Decided (owner, 2026-12-11):** by dragging in the library, and with "Move Folder To…" (the folder dialog plus favourites and recent folders, ADR 0021 N-Q11) |
| FO-Q5 | Another drive | **Decided (owner, 2026-12-11):** moved, by a verified copy and the source to the Recycle Bin (§2.3) |
| FO-Q6 | A target with the same name | Refused; no merging |
| FO-Q7 | Memory cards | Refused (ADR 0018's card rule) |
| FO-Q8 | A drive's root; a running import | Refused |
| FO-Q9 | A running catalog check | The command waits until it is done |
| FO-Q10 | Order | A request to the metadata worker after waiting writes; view cores and watches release the folder first |
| FO-Q11 | What follows | Open tabs, favourites, recent folders and the catalog's rows follow to the new path |
| FO-Q12 | A crash | No journal within one drive; a move journal for another drive, finished or rolled back at the next start (§2.6) |
| FO-Q13 | Undo | Ctrl+Z within one drive, in U9b's list; none for another drive |
| FO-Q14 | The owner's RAW editor | Checked on real files before FO1. **Done (owner, 2026-12-20):** DxO PhotoLab keeps its edits and follows a renamed or moved folder by itself (§2.9) |
| FO-Q15 | "New Folder…" | Not in this ADR (§6) |
| FO-Q16 | Where in the plan | Within one drive (FO1, FO3a, FO4a): after ADR 0030 K9, before ADR 0028 L6 (owner, 2026-12-14). Another drive (FO2, FO3b, FO4b): after ADR 0021 N6, which builds the verified copy and move (N4). Before: everything after N6 and K6d (2026-12-11) |
| FO-Q17 | How a drag works | **Approved (owner, 2026-12-11):** as §2.4: starts after a few pixels, the target marked, a line saying what will happen, a closed folder opens after about a second, the tree scrolls at its edges, Esc cancels |
| FO-Q18 | A target not allowed | **Approved (owner, 2026-12-11):** not marked; the pointer shows that the drop is not allowed |
| FO-Q19 | A question before the move | **Approved (owner, 2026-12-11):** none within one drive (Ctrl+Z undoes); a short question for another drive |
| FO-Q20 | Copying by dragging | **Approved (owner, 2026-12-11):** none; a drag always moves |
| FO-Q21 | A source that cannot go to the Recycle Bin | **Decided (owner, 2026-12-11):** after the copy is verified, a question every time; Yes deletes the source permanently, No keeps both (§2.3). Before: the move refused |
| FO-Q22 | A folder that is a link (junction or symbolic link) | **Decided (owner, 2026-12-20, T632's cold read):** refused, so that neither the link nor the folder it points to is changed by surprise (§2.5) |
| FO-Q23 | A folder inside the import's destination or holding it, while an import runs | **Decided (owner, 2026-12-20, FO4a's chain review):** refused as the destination itself, since the import writes into dated subfolders (§2.5) |
| FO-Q24 | Catalog work other than the check | **Decided (owner, 2026-12-20, FO4a's chain review):** any catalog work on that disk (indexing, reads after a write) makes the command wait, as the check does (§2.5) |
| FO-Q25 | The import's kept paths | **Decided (owner, 2026-12-20, FO4a's chain review):** the import's destination folder and metadata template file follow, as favourites do (§2.6) |
| FO-Q26 | The catalog tree's menu | **Decided (owner, 2026-12-20, FO4a's chain review):** "Rename Folder…" and "Move Folder To…" also there, on a folder found on disk (§2.1) |
| FO-Q27 | A folder undo that Windows refuses | **Decided (owner, 2026-12-20, FO4a's chain review):** shown, and the step removed from the list, as for images (§2.7) |
| FO-Q28 | A tab on the moved folder | **Decided (owner, 2026-12-21, writing FO4a's task 2):** opened again on the new path; marking, current image and filter follow by file name; ratings, metadata and thumbnails read again (§2.6). Proposed by the reviewer because making every per-path cache follow (in about ten shell modules) would not fit one task; the cost is a reload like F5 after a rename |
| FO-Q29 | The import's backup folder | **Decided (owner, 2026-12-21, FO4a's task 2 cold read):** as the destination: refused while an import runs (itself, a folder inside it, a folder holding it), and its path follows afterwards (§2.5, §2.6). The import writes into it as into the destination, so a rename during an import would split the backup between two folders |
| FO-Q30 | A change waiting for catalog work | **Decided (owner, 2026-12-21, FO4a's task 4 cold read):** the window stays open with the waiting line and Cancel; nothing is locked while it waits; the folder's images are refused for writes, X, P, Delete and Ctrl+Z only while the change itself runs (§2.5). The cost: the window stays open during the wait |
| FO-Q31 | A folder undo during catalog work | **Decided (owner, 2026-12-21, FO4a's task 5 cold read):** refused with its sentence, the step kept on the list; it never waits to run by itself (§2.7). The cost: Ctrl+Z right after a change inside a catalog folder is often refused until the catalog's check of it ends |
| FO-Q32 | A folder changed outside RawStride before Ctrl+Z | **Decided (owner, 2026-12-21, FO4a's task 5 cold read):** accepted as a known limit: Ctrl+Z acts on whatever folder is at the step's new path (§2.7) |
| FO-Q33 | The undo's status lines | **Decided (owner, 2026-12-21, FO4a's task 5 cold read):** "Renamed … back to …", "Moved … back to …"; the menu item stays "Undo Move" (§2.7) |
| FO-Q34 | A target's reason in Move Folder To…'s window | **Decided (owner, 2026-12-21, FO4a's task 6 cold read):** a short reason of its own on a wrapped line under the target (§2.3) |
| FO-Q35 | A folder that cannot be moved at all | **Decided (owner, 2026-12-21, FO4a's task 6 cold read):** no window; the status line says why (§2.3) |
| FO-Q36 | The window's check of its targets | **Decided (owner, 2026-12-21, FO4a's task 6 cold read):** only targets that exist, when the window opens; a slow opening with a sleeping network drive accepted (§2.3) |
| FO-Q37 | A target reached through a link | **Decided (owner, 2026-12-21, FO4a's task 7 cold read):** not allowed, greyed with its reason; the real folder is chosen instead (§2.3) |
| FO-Q38 | The target in the catalog wait and the import refusal | **Decided (owner, 2026-12-21, FO4a's task 7 cold read):** a move's new place counts as the folder does (§2.5) |
| FO-Q39 | Where Delete Folder… is | **Decided (owner, 2026-12-22):** where Rename Folder… is (FO-Q1, FO-Q26); no key |
| FO-Q40 | What goes along in a delete | **Decided (owner, 2026-12-22):** everything in the folder, hidden files too; the window gives the number of images, other files and subfolders and the total size, and names some of the other files |
| FO-Q41 | Undo of a folder's delete | **Decided (owner, 2026-12-22):** none in RawStride; restored in Windows (ADR 0018 §2.8). Earlier undo steps concerning the folder are dropped |
| FO-Q42 | When a delete is refused | **Decided (owner, 2026-12-22):** nothing is deleted permanently: a memory card, a network drive, a drive without a Recycle Bin or with it off or unreadable, a folder too large for it or holding a path too long for it. Also a file open in another program, a drive's root, a link, and a folder a running import uses (§2.5) |
| FO-Q43 | Protected folders | **Decided (owner, 2026-12-22):** a delete is refused for Windows, the program folders, the user's own profile folder, RawStride's data folder, and Pictures, Documents and Desktop themselves; folders inside those three can be deleted |
| FO-Q44 | Deleting a folder that is or holds a catalog folder | **Decided (owner, 2026-12-22):** the catalog folder also leaves the list in Settings; after a restore it is added again there. An ordinary subfolder that is restored is found at the next change check |
| FO-Q45 | A delete that fails halfway | **Decided (owner, 2026-12-22):** everything is checked first; if Windows still fails, the message says what is left. How Windows treats a whole folder is tried on test folders in the first task |
| FO-Q46 | A folder that changes while the question is shown | **Decided (owner, 2026-12-22, FO5's chain):** contents that differ from what the question showed delete nothing; the new numbers are shown and the question is asked again |
| FO-Q47 | How far the protection of FO-Q43 reaches | **Decided (owner, 2026-12-22, FO5's chain):** also a folder that holds a protected one, and everything inside Windows, the program folders and RawStride's data folder |
| FO-Q48 | The import's kept paths after a delete | **Decided (owner, 2026-12-22, FO5's chain):** the destination, backup folder and metadata template file keep their paths, so they work again after a restore |
| FO-Q49 | Files that are only in the cloud (OneDrive) | **Decided (owner, 2026-12-22, FO5's chain review):** a folder holding one is refused with its own sentence, since it may not reach the computer's Recycle Bin. The cost: the files are downloaded first, or the folder is deleted in File Explorer |
| FO-Q50 | A folder a running import reads from | **Decided (owner, 2026-12-22, FO5's chain review):** the delete is refused, as for the import's destination (§2.5), and an import from the folder cannot start while it is being deleted. Rename and move are unchanged |
| FO-Q51 | Closing RawStride during the delete | **Decided (owner, 2026-12-22, FO5's chain review):** once the delete has begun, closing waits until it is done and says why. The cost: a large folder can take a while |
| FO-Q52 | Which folder the question means | **Decided (owner, 2026-12-22, T648's cold read):** the question names the folder by its name, and its full path is shown on a line of its own under the question, since two folders can have the same name |
| FO-Q53 | No answer, because the metadata worker stopped during the delete | **Decided (owner, 2026-12-22, T649's cold read):** RawStride says that it could not see whether the folder was deleted, and changes nothing it keeps. The cost: if the folder is gone, the user closes its tabs and removes it from the favourites |
| FO-Q54 | A close that waited for the delete (FO-Q51) | **Decided (owner, 2026-12-22, T649's cold read):** RawStride closes by itself only when the folder is gone and everything has followed. Otherwise the close is dropped and the message or the question is shown. The cost: the user closes once more |
| FO-Q55 | A folder whose name ends in a dot or a space | **Decided (owner, 2026-12-22, T664):** Rename Folder…, Move Folder To… and a drag refuse it, also as the place to move to, as Delete Folder… does (§2.5) |

## 5. Steps

Each step ends with `.\tools\check.ps1`. The check of FO-Q14 comes before FO1.

| Step | Content |
|---|---|
| **FO1** | The file part in `pw-metadata` beside `relocate.rs`, within one drive: the name check (§2.2), the refusals (§2.3, §2.5, the card rule), the rename or move of one folder in one call, its undo, and the reasons Windows gives; tests on temporary folders |
| **FO2** | The move to another drive: the free-space check, the verified copy of a folder tree into the temporary folder, the final name, the source to the Recycle Bin or, after the question, deleted (FO-Q21), Stop, the move journal and its recovery at start (§2.3, §2.6); built on ADR 0021 N4's verified copy and move |
| **FO3a** | The catalog within one drive: a catalog folder's own path in `roots`, in one transaction with T531's `Change::MoveFolder` for its rows |
| **FO3b** | The catalog after a move to another drive: K-Q46 (the old rows removed, the new place read) |
| **FO4a** | The shell within one drive: the menu items and the windows; Move Folder To…'s folder choice; dragging in the folder and catalog trees (§2.4); the request to the metadata worker; the watches ended and started again; tabs, favourites, recent folders and the catalog following; Ctrl+Z; the status line and Tasks errors; a move to another drive refused until FO4b; texts and glossary; independent code review; the owner's hand check |
| **FO4b** | The shell for another drive: the question (FO-Q19, FO-Q21), progress and Stop in Tasks, the move journal's recovery shown; the owner's hand check |
| **FO5** | Deleting a folder to the Recycle Bin, as images are (ADR 0018) (the owner's wish, 2026-12-21; placed after FO4a and before ADR 0030 K10 by the owner, 2026-12-22). The walkthrough and the answers are in §2.10 and FO-Q39–FO-Q54; the owner's hand check. FO4a's holds, watches and following of tabs, favourites, the catalog and the undo list can be reused |

## 6. Not included

- Copying a folder, by a command or by dragging (FO-Q20; copies are made outside RawStride).
- Deleting a folder: not in FO1–FO4b; a step of its own, FO5 (owner, 2026-12-22, §2.10).
- Removing a subfolder of a catalog folder from the catalog only (owner, 2026-12-22); a whole
  catalog folder is removed in Settings. One exception: a subfolder gone from the disk can be removed
  (owner, 2026-12-22, ADR 0030 K-Q177).
- "New Folder…" (FO-Q15).
- Dragging to or from other programs (File Explorer into RawStride, or out of it).
- Merging two folders.
- Renaming several folders with a template.
- Changing paths stored by other programs (§2.9).

## 7. Consequences

- Folders can be tidied and moved to another disk from RawStride without the catalog reading
  every image again on the same disk, and without tabs, favourites and recent folders being left
  on a path that no longer exists.
- The tree's right-click menu gets its first commands that change the disk, and the library its
  first dragging.
- A move journal beside the write journal and ADR 0021's rename journal, with its own recovery
  at start.
- No new dependency: `MoveFileExW`, the verified copy and the Recycle Bin are already used.
