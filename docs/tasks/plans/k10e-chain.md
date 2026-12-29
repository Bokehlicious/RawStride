# ADR 0030 K10e: the chain

Groups of smart collections in the list (ADR 0030 §5.10, the walkthrough, K-Q188–K-Q192). Written by
the reviewer, 2026-12-29, the last task's lines first. No task number is given until the task before
it is Done (`reviewing.md` §6 point 5). **The split is not approved yet**, and the questions at the
end are not answered.

**Chain review (2026-12-29, a fresh agent; the reviewer checked the code its main findings rest on):** the
order holds; no task needs a later one. Its findings are written below as requirements ("Chain
review:") of the task they concern. Task 3 was split in 3a and 3b, every requirement kept.

Built on (read in the code, 2026-12-29): the file of collections (`smart_collections.rs`); the
search of a set of rules (`query.rs`, `Scope::Smart`); the numbers and their order
(`collection_numbers.rs`, one count at a time in the worker of `catalog_query.rs`); the section's
rows (`library_catalog.rs`, `draw_collection_rows`); a collection's tab (`CatalogKind::Collection`,
`follow_collections`); its window (`collection_window.rs`).

## The split

Five tasks (four until task 3 was split), one hand check after the last. No collection file from before is converted or changed
by being read.

1. **The groups in the file** (`rawstride`, `smart_collections.rs`). The user notices nothing yet.
   Groups with a name, an identity and a place; a collection's place; making, renaming, moving and
   removing a group; moving a collection.
   - One save writes the whole of a change: removing a group and moving its content up is never
     half done. A failed save changes nothing in memory either, as today.
   - Removing a group never removes a collection or a group in it, also one that this version cannot
     open: that collection is kept exactly as it is in the file.
   - A group cannot be moved into itself or into a group under it.
   - A file that was changed by hand is read without loss and without going round for ever: a group
     or a collection whose group is missing, and groups that hold each other, are shown at the top.
   - A version from before the groups keeps them when it saves, and never shows a collection as one
     that cannot be opened because of its group: today a collection with a field more than
     the four known is not opened (`decode_set`), while unknown data beside the list is kept. When
     that version has removed a collection, its place in a group is ignored here.
   - Identities are never used again, for groups too, and a group is never taken for a collection.
   - The names' rules (K-Q184) are within one group.
   - Folder rules follow a renamed folder in every group (K-Q207).
   - Chain review: groups are stored flat, each naming its parent, since the reader stops at a depth that
     the writer may pass, and an unreadable file blocks every collection (K-Q208). Reading a very deep
     tree never crashes.
   - Chain review: unknown fields on a group survive every save. Group data that cannot be understood (an
     identity used twice, a wrong type, no name) is never dropped or guessed: the task says for each
     whether K-Q208 applies or the group is shown at the top and kept, and what the next save writes for
     groups that held each other.

   Protects the user's work: no collection is lost by a group, a failed save or an older version.
2. **The images of several collections** (`rawstride-catalog`, `catalog_tab.rs`; a measurement). The user
   notices nothing yet. The catalog lists and counts the images that at least one of several sets of
   rules finds, each once, and a tab's own search, stars, labels and rows narrow the whole of it.
   - All, Any and None are mixed, and each set keeps its own meaning, also with missing values.
   - No set at all finds no image, never every image.
   - The number is the tab's (K-Q186): exports hidden by the same rule. An export is hidden when its
     original is among the group's images, also when they come from different collections, so a
     group's number is not a sum of its collections' and can be lower than one of theirs.
   - The value lists of "Filter…" are limited to the group.
   - Many collections in one group work (tried with 200 of ten rules each).
   - Measured as T670 on made-up images: the 20 collections as one group, against the same 20
     counted one by one. Chain review: also how long an opened tab waits behind a group's count (one
     worker answers both), and groups three levels deep, where each level counts the same collections
     again. K-Q213's limits were accepted as not met, with a wait of up to about a second; more than that
     goes to the owner before task 3a is written.
   - Chain review: past a limit of SQLite there is an error and no number, never a part of the images.

   Protects the files: read only; no schema change.
3. **The groups in the list**, in two tasks: 3b is reviewed by itself, as K10a's 4b.

   **3a. The rows, the folding and the tab** (`rawstride`: the library, the catalog tab). The
   user notices, in a file that has groups: groups first, then collections, each in alphabetical order, at any
   depth (K-Q191); the arrow folds and unfolds; a click on the name unfolds and opens the group's tab,
   and never folds (K-Q189).
   - Looks like: the Catalog section's rows with triangles (`draw_catalog_rows`).
   - The tab goes by the group's identity: clicked again it is shown, not opened twice.
   - Chain review: the tab takes changed contents only as a collection's tab does (`follow_collections`):
     emptied first, then searched as after a user's own search, and an answer to the old contents
     refused. A click on the row never puts new contents on old images: today only a collection's tab is
     kept from it (`open_catalog_kind_on`), and Delete Rejected acts on what the tab shows. Tested with a change
     at any depth, during a compare and with the tab in the other mode, each followed by a click.
   - Chain review: the places that know a collection's tab know a group's: `follow_collections`, the
     empty tab's text, the tab's title, `take_collection` and `is_catalog_kind`.
   - The tab follows when a collection in the group, at any depth, is made, changed,
     moved or removed, and when a Folder rule follows a folder. The tab is not asked again when only
     a name or a place that changes no image has changed.
   - The unfolded groups are kept over a restart; folding never writes the file of collections.
   - Chain review: the unfolded groups are not forgotten while the catalog is off or in another window, or the
     file cannot be read. An older version forgets them, which only folds the groups.
   - Drawing a very deep tree never crashes.
   - Keyboard focus, the screen reader's names and the selected row work as in the Catalog section. When the
     selected collection is in a folded group, nothing is unfolded by itself.
   - Save as Smart Collection…: every kind of tab is named in `tab_rules`, so the group's tab gets
     an answer of its own.
   - What the owner decides below for a collection that cannot be opened, an empty group and saving
     from the tab.

   **3b. The groups' numbers** (`rawstride`: `collection_numbers.rs`, the catalog's worker). The user notices: the
   number in brackets after a group's name, the same as its tab's.
   - A row inside a folded group is not seen, so it is not counted (K-Q216), and it never holds up a round.
     A collection's own number never waits for all groups' to be counted.
   - Chain review: when a group's contents change, its number and those of the groups above it are taken away
     at once, and an answer to the old contents is refused.
   - "Start a New Catalog…" is greyed while a count runs, as today; the counting still leaves gaps for it.
4. **Making, moving, renaming and removing** (`rawstride`: the library, the windows). The user notices: the
   plus sign offers New Smart Collection… and New Group…; Group in the collection's window; Move to Group…
   on a collection and on a group; Rename… and Remove… on a group (K-Q190, K-Q192).
   - Looks like: the menu of a heading's "…"; the collection's window; the question of Remove… on a
     collection. Chain review: the heading keeps its plus sign, which today has no menu and turns into
     "…" with a second item (`draw_library_band`).
   - Chain review: the new windows and questions hold keys, dropped folders and other dialogs in every
     place where the collection's window and question do. Tested through the key loop.
   - Chain review: a message or question shows the group when the name is not the only one, and two
     collections with one name are named as two (`save_followed_folders` joins them today).
   - Chain review: Move to Group… works for a collection that cannot be opened and leaves its rules as
     they are in the file.
   - Every refusal says why, as K-Q184, K-Q208, K-Q217 and K-Q210 do for a collection: the file changed by
     another program, the catalog closed, the group gone while the window was open.
   - A new collection's row is seen: the groups above it are unfolded. A new group opens no tab.
   - The question of Remove… says that the collections in the group are kept and move up one level.
   - The window of a collection keeps its group when only the rules are changed.
   - While a window or a question is open, another change of the same group is noticed before saving.
   - The glossary, the change log and the hand check's list.

## Questions to the owner (not answered)

- **A:** Rename… on a group: K-Q188–K-Q192 do not name it. *Proposed:* yes.
- **B:** Equal names. When a removed group's content moves up, *proposed:* both keep their names; the
  cost: two rows can look alike until one is renamed. With Move to Group…, *proposed:* refused with
  the reason when the name is taken there. Before task 1.
- **C:** A group with a collection that cannot be opened: *proposed:* the tab shows the others' images and
  says what is left out, and the row has no number. An empty group: its tab says so, and the number is 0.
- **D:** Save as Smart Collection… in a group's tab: *proposed:* greyed with the reason, since no list
  of rules describes several collections (as K-Q183's Any and None).
- **E:** The open tab of a removed group: *proposed:* closed, as K-Q210.
- **F:** Where a new group or collection lands: *proposed:* a Group field in both windows, filled in with the
  group whose tab is shown, otherwise the top.
- **G:** A group and a collection in the same place with one name: *proposed:* allowed, since the
  triangle tells them apart. Before task 1.

## The owner's hand check

After task 4, on the owner's catalog; no image is changed. Written with task 4.
