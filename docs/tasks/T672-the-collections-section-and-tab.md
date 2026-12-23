# T672. K10a1: the section Collections and a collection's tab — Open

- **Why:** ADR 0030 §5.10, K-Q179, K-Q182, K-Q187, K-Q208 and K-Q125. T671 made the list of smart
  collections and its file; this task shows them. Their numbers are the next task.
- **The user notices:** in the mode Catalog, a section Collections below the section Catalog, with one
  row per smart collection. A click opens a tab with its images. Collections are made in a later
  task; until then they are there only if the file has them.
- **What must never happen:** the file is written or made by this task; a tab shows images for other
  rules than those of the collection it names; an unreadable file or collection looks like an
  empty one.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `main.rs`, `library_text.rs`,
  `catalog_text.rs`, `catalog_tab.rs`, `catalog_query.rs`, `library_catalog.rs`, `tabs.rs`,
  `settings.rs`, `smart_collections.rs`, `lib.rs`; `docs/glossary.md`; `docs/test-inventory.md`.
- **Looks like:** the rows of the library's Catalog section (`draw_catalog_rows`), without triangle and
  icon, and its heading (`draw_library_band`).
- **What:**
  1. **Reading and letting go.** The file (`smart_collections_path`) is read each time this window gets
     the catalog, also after Start a New Catalog…, and never kept from before. The list is closed
     (T671's point 7) before this window lets go of the catalog; when the catalog is lost by itself
     (its writer has ended), as soon as the window learns of it. Without the catalog open here,
     nothing is read. The path comes in from outside, as the catalog's own does (`LoupeStartup`):
     only the program's start asks for the user's, and no test, old or new, reads that file.
  2. **The section** is shown only in the mode Catalog and only while the catalog is open here. It is
     open at first, folds as the others, and its state is kept in `settings.txt`.
     - The rows are in alphabetical order, as the library orders folders' names; equal names in a
       fixed order. The row of the active tab's collection is highlighted.
     - No collections: a weak text says that there are none yet.
     - The file could not be read: the section says so instead of the rows, with the file's path and
       the reason, and that the file must be mended or moved away and RawStride started again
       (K-Q208). The text wraps.
     - A collection that cannot be opened (T671's point 5): a weak row with its name that says so; a
       click opens nothing, and its hover text says that a newer RawStride may have made it.
  3. **The tab.** A click opens a catalog tab with the collection's images. If one is open for the same
     collection it is shown instead, also when it is in the other mode's tabs, exactly as for All
     Photos (K-Q125). A collection is known by its identity, never by its name: two with equal names
     have a tab each.
     - Its title is the collection's name, with the search text after it as in the other catalog tabs.
     - It behaves as the other catalog tabs: follows the catalog without F5, sorts, shows the map,
       offline and Missing images, hides exports.
     - The search box, the stars, the labels and "Filter…" narrow it and never change the
       collection. Show All clears them and shows the whole collection (K-Q182).
     - The value lists of "Filter…" count the collection's images, not the whole catalog, and are asked
       for again when the active tab's collection or its rules are others.
     - Nothing to show, and no search or filter in the tab: a text of its own says that no image matches
       the collection's rules, only when the tab's latest search has been answered without an error;
       until then that the catalog is being searched. With a search or filter: today's text.
  4. **After every new reading** while tabs are open (the catalog lost while RawStride runs, then OK in
     Settings or Start a New Catalog…; its tabs are then hidden, not closed): an open tab takes its
     collection's name and rules as they now are, and keeps its own search and filter. If the
     collection is gone or cannot be opened, or the file cannot be read, its tab is closed (as
     K-Q210), shown or hidden, active or not, as a deleted folder's tabs are.
     - The old rules' images never stand under the new rules: when the rules are others, the list is
       emptied as the tab takes them, and an answer to a search with the old rules is not shown,
       nor a held one or a follow's.
     - While answers are held (`catalog_answer_held`, for example unsaved changes in the metadata
       window) or a compare is open, the tab keeps its old name, rules and images, and changes or
       closes when that ends. Nothing the user has typed is lost.
- **Tests to add:**
  - Through the drawing and a click: the section in the mode Catalog and not in Folders, nor without
    the catalog; the order; the highlighted row; folded, and kept in the settings; none; an unreadable
    file, its bytes unchanged; a collection that cannot be opened.
  - A click opens the tab with the right images for All, Any and None; a second click, and a click
    while the tab is only in the other mode's tabs, opens no second one; two equal names, two tabs.
  - In the tab: a filter with an Any collection narrows the whole collection; Show All; an image that
    starts to match enters without F5; both texts for nothing to show; the value lists of "Filter…",
    also after a change to another collection's tab.
  - The catalog turned off, the file changed, turned on again: the new collections. The catalog lost
    with a collection's tab open, then opened again, from Settings and by Start a New Catalog…:
    other rules, a removed collection, a file that cannot be read, a late, a held and a follow
    answer to the old rules, and unsaved changes in the metadata window meanwhile. The question of
    Start a New Catalog… cannot be answered by a test: what follows it may be a function of its own.
- **Not in this task:** the numbers and their signal (task 4b); New, Edit and Remove, the plus sign and
  a right-click menu (task 5); the Folder rule following a folder (task 6).
- **Rules:** `AGENTS.md` §3, §5 and §7; `README.md` rules 13 and 14; `docs/TESTING.md` §4.8 for tests
  that wait for the catalog's worker. The existing tests stay unchanged, except that the new
  section's line or field is added where a test compares the whole of the settings, and a new field
  where a test builds a whole `LoupeStartup` or `CatalogLibraryView`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only files
  named above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 4a of [`plans/k10a-chain.md`](plans/k10a-chain.md); task 4 split by the owner the same day. Waits for its cold read |
| 2026-12-23 | Open | Cold read (a fresh agent; the reviewer checked its findings in the code): nothing for the owner, no harm to the files. Written in: `tabs.rs`, needed to close a hidden or inactive tab; the path comes in at the start, so no test reads the user's file; the fields that existing tests must add; a catalog lost by itself; every new reading and not only Start a New Catalog…; the old rules' images under the new rules; the empty text while the search still runs. The reviewer added: the change waits while answers are held, so unsaved metadata is not lost |
