# T626. ADR 0030 K-Q176: Show Folder in Catalog — Done

- **Why:** K9's hand check (owner, 2026-12-20, ADR 0030 K-Q176): in All Photos or a month there
  is no way to see the rest of an image's folder without leaving Catalog. Step K9b: T617 → T618 →
  T625 → T626 (this task, the last).
- **What the user notices:** in a catalog tab that is not the image's own folder's tab (All
  Photos, a month, a folder above the image's folder, Last Import, Missing), the image's
  right-click menu has **Show Folder in Catalog** directly under Show in Folders; the Image menu
  does not have it (owner, 2026-12-20). Choosing it opens the image's folder as a catalog tab
  with that image current, staying in Catalog. A newly opened tab shows the contact sheet, as Show
  in Catalog's does; a tab already open for that folder is used and keeps the view, its search
  and filter cleared as Show in Catalog clears them (K-Q132), so the image is not hidden. The
  folder's row in the library's Catalog section is marked, as when the tab is opened from that
  row; the rows above it are opened and the library scrolls so the row is seen (a closed Catalog
  section or a hidden left column is not opened). It works for an image on a disk that is not
  connected: the folder comes from the catalog, not from the disk. The right-click menu leaves it
  out in the image's own folder's tab, in a folder tab and without a current image. It is greyed
  when Show in Catalog would be for the same reason: the catalog not open, a move, a delete or an
  import running, or a dialog open. A newly opened tab is named as the folder's row in the
  library names it, also for a folder at the top of a disk.
- **What must never happen to the user's files:** nothing is written, moved or deleted; the
  command only opens or activates a tab. The tab it leaves keeps its own marking and current
  image, so a command chosen there later acts on what it did before.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs` (the command, its
  enabling, the tab, the library's rows and scrolling; the tests), `shell.rs` (the command and
  the right-click menu), `shell_text.rs` (its text), `library_catalog.rs` (opening the rows above
  a folder's row), `docs/glossary.md` (the new command's row, next to Show in Catalog),
  `docs/test-inventory.md`.
- **Looks like:** a plain menu item, as Show in Folders in the right-click menu
  (`image_context_entries_for_tab`); no key.
- **Model:** Sonnet.
- **What:** (the design is the agent's)
  1. The command, its text "Show Folder in Catalog" and its place in the right-click menu as
     above.
  2. Choosing it opens or activates the folder's catalog tab with the image current, as Show in
     Catalog does from Folders, but from the current image's catalog folder as the tab already
     knows it, so a disk that is not connected works too.
  3. The folder's row in the library's Catalog section is marked, the rows above it opened and
     the library scrolled to it.
- **Tests to add:** through the menu command (`command`) and the right-click menu's entries.
  - From All Photos and from a folder tab above: the folder's tab opens with the image current,
    in the contact sheet and in Catalog; the library's row of that folder is marked, the rows
    above it are open, and the library is asked to scroll to it.
  - A tab of the folder already open with a search and a filter that hide the image, chosen from
    the preview: it is used, the search and filter cleared, the image current, the preview kept;
    no second tab.
  - An image on a disk not connected: the same, its folder's tab opens.
  - The tab left behind keeps its marking and current image.
  - Left out in the image's own folder's tab, a folder tab and without a current image; greyed
    while a move runs.
- **Not in this task:** a key for it; the Image menu; Show in Folders and Show in Catalog as they
  are.
- **Rules:** `docs/tasks/README.md`, `docs/TESTING.md` §4.8. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-20 | Blocked | Written against the code after T625 (`reviewing.md` §12); waits for its cold read |
| 2026-12-20 | Blocked | Cold read (one): nothing stops it and nothing writes to the user's files; the folder comes from the tab's own catalog folder (Show in Catalog's way needs the disk); a reused tab's search text is cleared with its filter. Fixed in the text: greyed as Show in Catalog is (not as the switch), and the new tab named as the library's row. Needs the owner: (1) the preview: a newly opened catalog tab today switches the preview to the contact sheet (Show in Catalog does so), against the text's "stays as it was"; (2) whether the library's row is only marked, or the rows above opened (and scrolled to), since nothing scrolls the library to a row today and its section or column can be closed; (3) the Image menu's place, under Show in Explorer, since it has no Show in Folders |
| 2026-12-20 | Open | Owner, 2026-12-20 (ADR 0030 K-Q176): (1) as Show in Catalog: a new tab shows the contact sheet, a reused tab keeps the view; (2) the rows above opened and the library scrolled to the row, a closed section or hidden column not opened; (3) only in the right-click menu, not in the Image menu. Written into the text; set Open |
| 2026-12-20 | Ready for review | Added Show Folder in Catalog to the image context menu, including offline navigation, tab reuse and library expansion and scrolling. Four new tests. The first run exposed a preview switch on reuse, fixed before the successful ordinary check. Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 60ee1bae051b49f5be8e7cbaa9f6444f0a57f11d<br>Tested state: files 8bcd6e1c143b8479462cbe791fd115db40a01342dd8989b995697a947b0cdfa5<br>Tested state at end:<br>Tested state: HEAD 60ee1bae051b49f5be8e7cbaa9f6444f0a57f11d<br>Tested state: files 8bcd6e1c143b8479462cbe791fd115db40a01342dd8989b995697a947b0cdfa5<br>Tested state: unchanged during the run |
| 2026-12-20 | Done | Review: the diff follows the text and the owner's K-Q176 decisions (already in ADR 0030); only the named files; plain menu item as Show in Folders; the tests wait for named answers (`docs/TESTING.md` §4.8). Not an extra code review (one crate, seven files). The scroll is tested through its request, not the drawing. `.\tools\check.ps1` all OK, 4884 passed, 154 ignored, no clippy warnings, same tested state as the run above. Leftover: the scroll request kept while the Catalog section is closed, reopening the rows above at each library answer, in `known-limits.md` ("The library's Catalog section"). CHANGELOG: under Changed, with Show in Folders. K9b awaits the owner's hand check |
