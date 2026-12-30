# T720. K10e: the groups in the list, and a group's tab — Blocked

- **Why:** ADR 0030 §5.10, K-Q188, K-Q189, K-Q191 and K-Q225–K-Q227. T717 keeps the groups in the file, T718 finds
  their images; this task shows them. Task 3a of [`plans/k10e-chain.md`](plans/k10e-chain.md).
- **The user notices:** in a file that has groups: they stand first in the section Collections, with a triangle that folds
  and unfolds them; a click on a group's name unfolds it and opens a tab with the images of every collection in it.
  Groups cannot be made in the program yet (task 4).
- **What must never happen:** a group's tab shows images of contents other than those it names, since Delete Rejected acts
  on what a tab shows; folding writes the file of collections; a collection that cannot be opened, or
  a group with one, looks complete.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `main.rs`, `library_catalog.rs`, `library_view.rs`,
  `catalog_tab.rs`, `catalog_text.rs`, `library_text.rs`, `collection_window.rs`, `smart_collections.rs`, `settings.rs`,
  `lib.rs`; `docs/test-inventory.md`.
- **Looks like:** the rows with triangles of the Catalog section (`draw_catalog_rows`); a collection's tab (T672).
- **What:**
  1. **The rows.** At each level groups first, then collections, each ordered as `collection_rows` does today, at any
     depth (K-Q191), indented as the Catalog section's rows. A group has a triangle, also an empty one, and its name; no
     number yet (task 3b). A collection's row, its menu and its number are as today; a group has no menu yet.
  2. **Folding.** The triangle folds and unfolds. A click on the name unfolds and opens the tab, and never folds
     (K-Q189). Nothing is unfolded by itself, also not for the active tab's row in a folded group.
     - The unfolded groups are kept in `settings.txt`, in one line, by identity. A group is taken from it only when the
       file of collections has been read and does not have it: not while the catalog is off or in another window, or the
       file cannot be read.
  3. **The tab** is a kind of its own, known by the group's identity: clicked again, or open in the other mode's tabs, it
     is shown and not opened twice, as a collection's. Its images are those of every collection in the group at
     any depth (`Scope::SmartGroup`), its title the group's name; search, stars, labels, rows, the value lists of
     "Filter…", sorting, exports and following the catalog work as in a collection's tab.
  4. **Changed contents** are taken only in `follow_collections`, as a collection's rules are: the list is emptied first, then
     searched, and an answer to the old contents is refused, also a held one or a follow's. A click on the row never puts
     new contents on old images (`open_catalog_kind_on`).
     - The contents are others when a collection in the group, at any depth, is made, removed, gets other rules,
       is moved in or out, or its Folder rule follows a folder. A new name, or a move within the group, changes no image: the
       tab takes the name and is not searched again.
     - A group that is gone: its tab is closed, shown or hidden (K-Q227), as a removed collection's.
     - The contents of a group are gathered when a tab needs them, not kept for every row.
  5. **What is left out** (K-Q225). With a collection that cannot be opened in the group, the tab's status line
     says how many are left out, also when images are shown. Nothing to show and no search or filter in the tab: a
     text for an empty group, one for a group where no collection can be opened, and one for no match; before the answer,
     and without the catalog, the texts of a collection's tab.
  6. **Save as Smart Collection…** is greyed in the tab, and says why (K-Q226): an answer of its own in `tab_rules`.
  7. **A very deep tree** (as T717's tests make) is read, unfolded, drawn and opened without a crash.
- **Tests to add:** through the drawing and clicks:
  - the order at each level, equal names, an empty group; the triangle and the name, folded and unfolded; the highlighted
    row, also when folded away; keyboard focus and the screen reader's names, unfolded or not;
  - kept over a restart; not forgotten with the catalog off, with an unreadable file, and a removed group forgotten; the file of
    collections has the same bytes after folding;
  - the tab's images with All, Any and None mixed, an image in two collections once, a group in a group; a second click;
    open only in the other mode's tabs; a group and a collection with one name;
  - each change of point 4 at the top of the group and three levels down, also during a compare, with held answers and with the tab in the
    other mode, each followed by a click on the row: never an old image under new contents; no new search for a name or a move within;
  - the texts of point 5; the greyed command; 10,000 groups in each other.
- **Not in this task:** the groups' numbers and leaving folded rows uncounted (3b); making, moving, renaming and removing in the
  program, the glossary and the change log (4). Tests change groups through `smart_collections.rs`.
- **Rules:** `AGENTS.md` §3, §5 and §7; `README.md` rules 13 and 14; `docs/TESTING.md` §4.8. Existing tests keep their assertions,
  except that the new line or field is added where a test compares the whole of the settings or builds a whole struct.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Added, task 3a of the chain. Waits for its cold read |
