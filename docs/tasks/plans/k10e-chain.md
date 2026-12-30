# ADR 0030 K10e: the chain

Groups of smart collections in the list (ADR 0030 §5.10, the walkthrough, K-Q188–K-Q192). Written by
the reviewer, 2026-12-29, the last task's lines first. No task number is given until the task before
it is Done (`reviewing.md` §6 point 5). **The split and the proposals approved by the owner,
2026-12-29** (K-Q223–K-Q229), with two agents for each task: a cold read and a task agent.

**Chain review (2026-12-29, a fresh agent; the reviewer checked the code its main findings rest on):** the
order holds; no task needs a later one. Its findings are written below as requirements ("Chain
review:") of the task they concern. Task 3 was split in 3a and 3b, every requirement kept.

Built on (read in the code, 2026-12-29): the file of collections (`smart_collections.rs`); the
search of a set of rules (`query.rs`, `Scope::Smart`); the numbers and their order
(`collection_numbers.rs`, one count at a time in the worker of `catalog_query.rs`); the section's
rows (`library_catalog.rs`, `draw_collection_rows`); a collection's tab (`CatalogKind::Collection`,
`follow_collections`); its window (`collection_window.rs`).

## The split

Six tasks (four until task 3 was split; 2b added by the owner, 2026-12-30), one hand check after the last. No collection file from before is converted or changed
by being read.

1. **The groups in the file** (T717, done; `rawstride`, `smart_collections.rs`). The user notices nothing yet.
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
   - The names' rules (K-Q184) are within one group, with K-Q224 and K-Q229.
   - Folder rules follow a renamed folder in every group (K-Q207).
   - Chain review: groups are stored flat, each naming its parent, since the reader stops at a depth that
     the writer may pass, and an unreadable file blocks every collection (K-Q208). Reading a very deep
     tree never crashes.
   - Chain review: unknown fields on a group survive every save. Group data that cannot be understood (an
     identity used twice, a wrong type, no name) is never dropped or guessed: the task says for each
     whether K-Q208 applies or the group is shown at the top and kept, and what the next save writes for
     groups that held each other.

   Protects the user's work: no collection is lost by a group, a failed save or an older version.
2. **The images of several collections** (T718, done; `rawstride-catalog`, `catalog_tab.rs`; a measurement). The user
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
   **2b. A count gives way to what the user asks for** (T719, done; `rawstride-catalog`, the catalog's worker; owner,
   2026-12-30, after T718's measurement: behind the slowest group's number All Photos waited 1.9 s longer and a month
   1.3 s, on 500,000 images). The user notices: a tab, its details and a value list no longer wait for a number.
   - A running count is stopped when the user asks the worker for something, and is made again afterwards. The cost: a
     number can come later.
   - A stopped count is no error and no answer: no number is shown for it, and it is not put off as a failed one is.
   - Only a count is ever stopped, never a tab's search, a delete's lookup or a write; a stop that comes just as the
     count ends never hits what comes next.
   - A count that is stopped again and again is still made when the user rests.

3. **The groups in the list**, in two tasks: 3b is reviewed by itself, as K10a's 4b.

   **3a. The rows, the folding and the tab** (T720, done; `rawstride`: the library, the catalog tab). The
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
   - K-Q225–K-Q227: a collection that cannot be opened, an empty group, saving from the tab, and the
     tab of a removed group.

   **3b. The groups' numbers** (T721, done; `rawstride`: `collection_numbers.rs`, the catalog's worker). The user notices: the
   number in brackets after a group's name, the same as its tab's.
   - A row inside a folded group is not seen, so it is not counted (K-Q216), and it never holds up a round.
     A collection without a number never waits for all groups' to be counted; one counted again after a write can wait
     for one round (K-Q230).
   - Chain review: when a group's contents change, its number and those of the groups above it are taken away
     at once, and an answer to the old contents is refused.
   - "Start a New Catalog…" is greyed while a count runs, as today; the counting still leaves gaps for it.
4. **The groups in the user's hands**, cut in two after T722's cold read (owner, 2026-12-30). A release waits for both.
   **4a. Making and renaming** (T722, done; `rawstride`: the library, the windows). The user notices: the plus sign offers New
   Smart Collection… and New Group…; the field Group in the collection's window; Rename… on a group (K-Q190, K-Q223, K-Q228).
   - Chain review: two collections with one name are named as two (`save_followed_folders` joins them today).
   - The window of a collection keeps its group when only the rules are changed.
   **4b. Moving and removing** (T723, done; `rawstride`: as 4a). The user notices: Move to Group… on a collection and on a group;
   Remove… on a group (K-Q192, K-Q224, K-Q227).
   - Looks like: 4a's list of groups; the question of Remove… on a collection.
   - Move to Group… works for a collection that cannot be opened and leaves its rules as they are in the file. It is
     refused, with the reason, where the name is taken, for a group itself and for those in it.
   - The question of Remove… says that the collections and groups in it are kept and move up one level, and that no
     image is touched.
   - The hand check's list, by the reviewer before Done.

   For both:
   - The windows and the question hold keys, dropped folders and other dialogs in every place where the collection's
     window and question do. `collection_window` and `remove_collection_question` stay the only two fields. Tested
     through the key loop.
   - Every refusal says why, as K-Q184, K-Q208, K-Q217 and K-Q210 do for a collection: the file changed by another
     program, the catalog closed, the group or the place chosen gone or another than when the window opened.
   - A text shows the group when the name is not the only one. A new or moved row is seen. A new group opens no tab.
   - The glossary and the change log.

## The owner's hand check

After task 4b, on the owner's catalog; no image is changed. Copy the file `smart-collections.json` first.

1. The plus sign beside Collections: New Group… twice, the second in the first. Both rows are seen, groups before collections.
2. Edit… on a collection, Choose Group…, Save: the collection is in the group, with its rules.
3. Fold and unfold with the triangle; a click on a group's name opens its tab. The number after the name is the tab's.
4. Move to Group… on a collection and on a group. Where the name is taken, and for the group itself, Move is greyed and says why.
5. Rename… on a group: its open tab takes the name.
6. Remove… on a group that holds something: Cancel changes nothing; Remove keeps what it held, one level up.
7. Start RawStride again: the groups, what is in them and the folding are as they were.
