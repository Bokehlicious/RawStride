# T663. A folder gone from the disk is shown as not found and can be removed from the catalog — Done

- **Why:** the owner's hand check of ADR 0035 FO5 (2026-12-22, ADR 0030 K-Q177): a subfolder deleted
  outside RawStride stays in the library's Catalog section, looks like any other folder, and a
  right-click on it shows nothing. Its images are Missing, and as long as the catalog holds them
  the folder is listed.
- **What the user notices:** in the Catalog section, a folder under a catalog folder that is no
  longer on its connected disk says "(not found)", as a catalog folder does today. Its right-click
  menu has one item, **Remove from Catalog…**. A window names the folder, with its full path on a
  line of its own, and how many images go, those in its subfolders counted; it says that nothing on
  the disk changes and that it cannot be undone. The buttons are Remove and Cancel, Cancel the
  default. After Remove the folder and everything under it is gone from the Catalog section, the
  Missing count and the catalog tabs, and the status line says how many images were removed.
- **What must never happen:** a file or folder on a disk is touched; a folder that exists, or that
  cannot be known to be gone, leaves the catalog; a catalog folder, or a folder beside the chosen
  one (`Sommar 2` beside `Sommar`), loses its images.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/library_catalog.rs`, `library_text.rs`,
  `catalog_text.rs`, `catalog_query.rs`, `main.rs`; `docs/glossary.md` (the rows Remove from Catalog…
  and Remove); `docs/test-inventory.md`.
- **Looks like:** the row as a catalog folder's "(not found)" row (`draw_catalog_rows`); the window
  as the Missing tab's question (`draw_remove_missing_question`).
- **What:**
  1. **The row.** Whether a subfolder exists is looked up where the rows are made today, on the
     catalog's query thread, never on the UI thread. A folder whose parent is not found is not
     found either and is not looked up. Marked only when the disk is connected, the catalog folder
     above is found, and the disk answers "not found"; any other error marks nothing. Under a
     catalog folder that is itself not found nothing changes: that row has Locate Folder…, its
     subfolders no mark and no menu.
  2. **The rest of the row is as today:** a click opens the same catalog tab, and an open row stays
     open. The tab's name never gets "(not found)", also in the two places in `main.rs` that copy a
     row's text into a tab's name.
  3. **The menu.** A right-click looks at the disk, as today: a folder found keeps today's menu, and
     one not found by point 1's rule has Remove from Catalog…, also when its row is not marked yet
     because it vanished after the rows were made; the Catalog section is then read again so the
     mark shows.
  4. **The window** follows the Missing tab's question: Esc cancels, Enter does not remove, and no
     other window or command runs under it, wherever that question is taken into account today. It
     does not depend on the active tab. The count is every image the catalog holds in the folder and
     under it, marked Missing or not. It is read on the query thread (`Reader::stamps` gives them);
     the window opens with the answer, or not at all if another window has opened meanwhile.
  5. **Known to be gone.** Before the question, and again when Remove is chosen, with the catalog
     folders read again: the folder lies under a catalog folder that is found on its connected disk,
     no catalog folder is the folder or lies in it, and going up from it, no further than that
     catalog folder, the first parent that exists can be read and does not hold the next folder of
     the path. Only "not found" leads further up. Otherwise nothing is removed, a text says that the
     folder could not be confirmed as gone, and the Catalog section is read again. This is a
     function of its own: `known_gone` in `main.rs` answers another question and stays as it is.
  6. **The removal** is one `Change::RemoveFolder` (T647) with the path as the catalog spells it, and
     its answer is handled for itself, as the Missing tab's removal is. The handling of a folder
     RawStride deleted is not used: it says that the folder was deleted, starts a check, and takes
     other spellings along that the question did not count. A failure is told to the user and
     changes nothing.
  7. **While the catalog is being updated** (also paused), Locate Folder… or This Volume Moved to… is
     under way, or an image or folder is being moved, renamed or deleted, the item is greyed; if
     that starts while the window is open, Remove refuses with a text (as K-Q114).
- **Tests to add,** through the drawn row, its menu and the window's buttons, on folders the test
  makes. A disk not connected is made with a volume key no drive has, as the tests of Locate
  Folder… do. A test waits for the write's or the reading's own answer, never for a time
  (`docs/TESTING.md` §4.8); "nothing removed" is read from the catalog, not from old rows.
  - the marks: a missing subfolder with a missing subfolder of its own; a found one beside it; a
    disk not connected; a catalog folder not found;
  - the menu for each of these, for a folder that came back, and for one gone since the rows were
    made;
  - Cancel, Esc and Enter change nothing; Remove takes the folder and those under it out of the
    rows and the catalog, `Sommar 2` stays, the count and the result are right, also for one image;
  - nothing removed and the text shown when, while the window is open, the folder is made again, the
    catalog folder above it is renamed on the disk, or the disk is no longer connected;
  - two missing levels, with the item chosen on the upper and on the lower one;
  - greyed, and refused, while the catalog is being updated;
  - a failed write: the user is told, nothing is removed, no check starts;
  - an open tab on the folder keeps its plain name, and its images leave after Remove.
- **Not in this task:** removing anything automatically; finding where a moved folder went; more than
  one folder at a time; Locate Folder… for subfolders (K-Q116); empty folder rows the catalog keeps
  but does not show.
- **Rules:** `AGENTS.md` §3 and §5; `README.md` rule 13 for the texts; no schema change, no new
  dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's file. The report says how long the rows take to make on the largest catalog the tests
  have, before and after: every found folder now costs one look at the disk.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added (the owner's hand check of FO5; the owner approved the proposal, K-Q177). Waits for its cold read |
| 2026-12-22 | Open | Cold read (a fresh agent; the reviewer checked the cited code its main findings rest on). Written in: `catalog_query.rs` for the count; the look for a parent stops at the catalog folder, since a renamed catalog folder would otherwise lose a subfolder's images; the removal has its own answer, not the one for a folder RawStride deleted; `known_gone` unchanged; the tab's name in two more places; the item greyed also while an update is paused; how the tests wait. A folder that vanished after the rows were made gets the menu at the first right-click (the agent proposed the second), so no question to the owner was needed |
| 2026-12-22 | Ready for review | Done as written. The rows are marked on the query thread; the count is a new request there; the removal is one `Change::RemoveFolder` with its own answer; `known_gone` unchanged. The new texts are functions on `CatalogText`, since `lib.rs` is not among the task's files. 15 new tests. `check.ps1`: all OK, 5174 passed, 0 failed, 169 ignored, no clippy warnings. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD 715b242b32a3c2dfed02f415b3a282e4817e628d`; `Tested state: files bec351b797c73e042196bb5a13e292f2076137b62ec4c6fa4b6d6f465f4c1acb`; `Tested state: unchanged during the run`. Time to make the rows (release build, i7-9700K, Windows 11, a synthetic catalog of 500,000 images in 5,000 existing folders in the temp folder on C:, warm file cache, median of 11 alternating runs): 173.3 ms before, 352.5 ms after, of which the looks at the disk 179.6 ms (about 36 µs a folder), on the query thread. Not measured on a hard disk or with a cold cache. Not checked by hand in the running program; no test covers the program's own key loop or the drop guard with the new window |
| 2026-12-22 | Done | Review: approved. The reviewer's `check.ps1` all OK (5174 passed, 0 failed, 169 ignored), same `Tested state` as the row above, no code warnings. The diff read against every point; no file outside the list; no independent code review (one crate, seven files, no safe write). The decision is K-Q177 in ADR 0030. Left: the rows' time on a slow or sleeping disk is not measured (`known-limits.md`, "The catalog and its search"). Theoretical, and stays here: with `Sommar` on the disk and `Sommar.` gone, `Sommar.` is marked but its right-click has today's menu, since Windows reads its path as `Sommar` (T664 makes Rename Folder… and Move Folder To… refuse it); a folder under a junction whose target is gone is marked, but Remove refuses it. Waits for the owner's hand check |
