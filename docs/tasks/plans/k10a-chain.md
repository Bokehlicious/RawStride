# ADR 0030 K10a: the chain

Smart collections (ADR 0030 §5.10, the walkthrough, K-Q179–K-Q187 and K-Q207; the owner,
2026-12-23). Written by the reviewer, 2026-12-23, the last task's lines first.

**The split and the list approved by the owner, 2026-12-23,** with K-Q208–K-Q213. No task number is
given until the task before it is Done (`reviewing.md` §6 point 5).

**Chain review (2026-12-23, a fresh agent; the reviewer checked the code its findings rest on):** the
order holds; no task needs a later one. Its findings are written below as requirements ("Chain
review:") of the task they concern. The owner decided its one question the same day (K-Q214).
Task 4 was split after it, every requirement kept word for word. **The split part read again
(2026-12-23, a fresh agent; the reviewer checked its findings in the code):** nothing in 4a has to
change; what it found for 4b, 5 and the hand check is written below ("Second chain review:"). The
owner decided its one question the same day (K-Q215).

Built on (read in the code, 2026-12-23): the filter model (`rawstride-core`'s `filter.rs` and
`rating_filter.rs`); the catalog's search (`rawstride-catalog`'s `query.rs`); the one worker that
answers catalog tabs, value lists and the library (`catalog_query.rs`); a catalog tab's kind
(`CatalogKind`) and its follow queries (T609); the library's rows (`library_catalog.rs`); the window
of "Filter…" (`filter_window.rs`, `draw_filter_window`).

## The split

Eight tasks (seven until task 4 was split in 4a and 4b, the owner, 2026-12-23), more than the four or
five of `reviewing.md` §6, and more than one thing for the owner to notice. Two parts, each with its own hand check:

- **K10a1, tasks 1–5:** making, opening, changing and removing a smart collection, with its number.
- **K10a2, tasks 6–7:** the Folder rule, and saving what a tab shows.

Until K10a2 the window has no Folder rule; everything else in K-Q180 is in K10a1. The rules and the
file hold a Folder rule from the start, so nothing saved in K10a1 is converted. K10e comes after
K10a2.

The measurement is task 2, before anything the user sees is built. Tasks 4–7 are written after its
result; a limit not met goes to the owner before task 4 is written (K-Q186).

## Part K10a1

1. **The rules and their search** (T669, done; `rawstride-core`, `rawstride-catalog`). The user notices nothing
   yet. A set of rules with All, Any or None, over the fields of K-Q180: those of "Filter…", Rating,
   Label, Folder with its subfolders, and any text as the search box reads it. The catalog lists and
   counts the images of a set of rules, and a tab's own search, stars, labels and rows narrow it
   (K-Q182).
   - All of one set gives exactly what "Filter…", the stars and the labels give today for the same
     conditions.
   - **None and a missing value:** an image without a capture date, a rating or an ISO is found by
     "none of: ISO at least 800". In SQL a comparison with a missing value is neither true nor false,
     and turning it round does not find the image; a test per kind of field shows that it is found.
   - Any with a tab's filter on top: the filter narrows the whole set, not its last rule.
   - The value lists of "Filter…" can be limited to a set of rules, for a collection's tab.
   - An empty set of rules is refused, never read as "every image".

   Protects the files: read only; no schema change.
2. **The numbers measured** (T670, done; ignored tests beside `catalog_tab_measure.rs`; no production code beyond
   what the count needs). The user notices nothing. On 500,000 made-up images, 20 collections of
   mixed rules (All, Any, None; text, keywords, dates, "is empty", ratings), measured per collection
   and for all of them: the count alone, and the count as the tab shows it.
   - **The two differ:** a tab hides a confirmed export under its original (K-Q135), after the
     search, in the shell (`catalog_hidden_exports`). The number must be the tab's (K-Q186), so the
     hidden exports are left out, by the same rule and not a second copy of it. With View ▸ Show
     Exports as Own Images, or without an editor profile, nothing is hidden.
   - Also measured: how long an opened tab waits when the numbers are being counted, since one worker
     answers both.
   - Chain review: an export is hidden only when its original also matches the rules, so both are looked
     for within the collection; the whole tab need not be built. Today each list reads the catalog's
     whole table of editor links once, so 20 collections could mean 20 passes: measured with links in
     the made-up catalog.
   - The limits are K-Q213's. Not met: the owner chooses before task 4.
   - **Measured 2026-12-23, not met:** one collection 0.13–0.94 s, 10 of 20 over 0.5 s; all 20 9.6 s,
     and 5.1 s before the exports are taken away. A month's tab opens in 0.15 s, 1.08 s behind the
     slowest number; All Photos 1.4 s and 2.3 s. About 0.13 s per collection is every export link
     being looked up before it is known whether its original is in the collection (T670's log).
   - **Made faster afterwards (T690, done; asked for by the owner, 2026-12-23):** on a cloud computer the
     number of every image took 32 % less time and that of a few images 78 % less, with every export in
     its original's own folder; exports in subfolders gain less. K-Q213's limits are
     not measured again: `smart_collection_numbers_on_500000` is run on the owner's computer when it is
     at hand, and K-Q213 is changed only after that.
3. **The collections and their file** (T671, done; `rawstride`, plain Rust, a module of its own). The user notices
   nothing yet. A list of collections, each with a name, All, Any or None, and its rules; the names'
   rules (K-Q184); the file beside `settings.txt` (K-Q187).
   - Written to a temporary file that then takes the place of the old one, as `settings.txt` and
     `keys.txt`, so a crash never leaves half a file. A failed save is told to the user, and the
     change is not shown as saved.
   - **Not as `keys.txt` reads:** there a line that cannot be used is skipped, and the next save
     loses it. Here a file that cannot be read is never written over (K-Q208).
   - A rule this version does not know, from a newer RawStride (K10d adds some), is never dropped: a
     collection that needs every rule would then find more images. The collection is kept as it is in
     the file, shown as one that cannot be opened, and not counted.
   - Only the window that holds the catalog writes the file (K-Q26); a second RawStride window
     neither shows nor changes the collections.
   - Chain review: the file is read each time this window gets the catalog, never kept from before: the
     catalog can be turned off here, used by another window and turned on again, and an old list would
     then replace the other window's. A save is refused, with the reason, when the catalog is no
     longer open here.
   - Chain review: each collection has an identity that does not change with its name, rules or group
     (K10e allows equal names); its tab, row, number and removal go by it.
   - K10e's groups can be added without converting the file; how is the task agent's.

   Protects the user's work: a collection is never lost by a damaged file, a newer version, a full
   disk or a second window.
4. **The section, the tab and the numbers**, in two tasks (the owner, 2026-12-23): each has a result of
   its own to check, and the count in the background is reviewed by itself.

   **4a. The section and the tab** (T672, done; `rawstride`: the library, the catalog tab). The user notices:
   the section Collections below Catalog, in the mode Catalog only, collapsible and its state kept;
   a row per collection in alphabetical order with its name; a click opens its tab, or shows the one
   already open, also in the other mode's tabs (K-Q125).
   - Looks like: the rows of the library's Catalog section (`draw_catalog_rows`) and its heading
     (`draw_library_band`).
   - The tab is a catalog tab like the others: it follows the catalog without F5, sorts, shows the
     map, offline and Missing images as they do. Its title is the collection's name. Show All clears
     the tab's own search and filter and shows the whole collection (K-Q182); nothing done in the tab
     changes the collection.
   - Chain review: the section shows K-Q208's message, and a collection that cannot be opened (task 3)
     as a row that says so. An empty collection has a text of its own in its tab; today's speaks of a
     search.
   - Chain review: "Filter…" in the tab takes its value lists from the collection's rules, and asks
     again when the rules have changed.
   - The catalog off, damaged or held by another window: no section, as the Catalog section.

   **4b. The numbers** (T673, done; `rawstride`: the worker, the library's rows, the signal). The measured times are
   accepted (owner, 2026-12-23, K-Q213); no task makes the count faster first. The user notices: each
   row of 4a has its number of images. A collection that cannot be opened has none.
   - The numbers are counted one collection at a time, behind every request of an open tab, so
     working never waits for more than one count. They are counted again when the catalog's images
     change, a collection changes, or an editor profile or Show Exports as Own Images changes. While
     an import or an update runs they follow at a calm pace, not at every commit. The old number
     stays until the new one is there, but see the second chain review below; a count that fails
     shows no number, never a wrong one.
   - A Missing image stays in an open tab until F5 (K-Q155) but is not in the number; the two can
     differ until then.
   - Chain review: the numbers have a signal of their own, raised by every catalog write that can change
     them: images added, changed or removed, marked Missing or found again, and editor links. The
     tabs' signal (`catalog_images_changed`) leaves out the last two; it stays as it is (K-Q155).
   - Chain review: a count waits behind everything else the worker does, also a delete's lookup, the
     value lists and the library, and not among the value lists, which each new search clears. At
     most one is sent at a time. When the catalog is turned off or replaced, the waiting ones are
     dropped and a late answer is thrown away.
   - Second chain review, the signal: the shell does not learn of every such write today. The index's
     batches of marks (Missing, found again, editor links) raise nothing, nor do those still on their
     way when the index stops; the Missing marks the shell sends itself are only in the write's
     report; Locate Folder…, This Volume Moved to… and a followed folder move only search the tabs
     again, and a Folder rule can already be in the file. All of them raise the numbers' signal; a
     disk being seen and stored thumbnails do not.
   - Second chain review, a long import: commits can come faster than a count, and much faster than a
     round of 20. An answer overtaken only by a catalog write is shown, and its collection is counted
     again later. It is thrown away only when the rules, the editor profiles, Show Exports as Own
     Images or the opening of the catalog are others. Every collection is reached before any is
     counted a second time.
   - Second chain review, an old number: it is taken away at once when the collection's rules are
     changed, which is then counted first, and when the catalog is opened again or replaced. A new
     name alone keeps it. An answer is known by a number never used again, also after the catalog
     has been off, not by the collection's identity.
   - Second chain review, never stuck: the next count is sent also after an answer that was thrown
     away or came with the catalog off, and after a waiting count was dropped. A failed count is
     tried again after a pause, without holding up the others.
   - Second chain review, Start a New Catalog… renames the catalog's files at once
     (`rawstride-catalog`'s `set_aside`), and a count that still reads them can make it fail. No
     count is sent unless the catalog is open, and a running one neither makes the command fail nor
     freezes the window.
   - Two more cases where the number and an open tab differ until F5 or a new search (K-Q215): an
     image found again is in the number but not in the tab, and an export whose link an update has
     just found is not in the number but still in the tab. The tabs follow as they do today.
   - Counted only while the numbers are seen (K-Q216, the owner, 2026-12-23).
5. **The window: New, Edit and Remove** (T674, done; `rawstride`: the window, the menus, the texts, the
   glossary). The user notices: the plus sign on the section's heading opens the window (K-Q180);
   Edit… and Remove… in a collection's right-click menu (K-Q181, K-Q185).
   - Looks like: the window of "Filter…" (`draw_filter_window`, `draw_filter_row`), and today's
     confirmations for Remove.
   - "Filter…" itself stays as it is: every row must match, and no new fields there.
   - Save is greyed, with the reason shown, while the name is empty or used (case ignored), a rule is
     incomplete, or there is no rule. Editing a collection without changing its name is allowed.
   - The value lists count the whole catalog; today they follow the active tab, and the window must
     work with any tab, or none, open.
   - Cancel and Escape change nothing. The question before Remove names the collection and says that
     no image is removed.
   - An open tab of an edited collection takes the new name and rules, and keeps its own search and
     filter; one of a removed collection as K-Q210 says. In both modes' tabs.
   - Chain review: the edited collection's tab is searched as after a user's own search, not as a
     follow. Otherwise an answer for the old rules would be accepted, and Delete Rejected could act on
     the old rules' images under the new name. Tested with an old answer, an old follow answer and a
     held answer that come after an edit and after a removal.
   - Chain review: if the catalog is lost while the window is open, Save says why it cannot save, and
     the window keeps what was typed.
   - The catalog cannot be turned on again while the window is open: the window says what to do, and what
     was typed is lost when it is closed (K-Q217, the owner, 2026-12-23).

   Then the owner's hand check of K10a1.

## Part K10a2

Built before K10a1's hand check, on a branch of its own (the owner, 2026-12-25).

6. **The Folder rule** (T704, done; `rawstride`: the window, the folder changes). The user notices: Folder among
   the fields, chosen among the catalog's folders and disks, also those not connected; a rule whose
   folder is gone says so in the window and finds nothing (K-Q207).
   - The folder is kept by its disk's identity, not its drive letter, as a catalog folder's tab.
   - The rule follows a rename, a move, and the undo of either, when the catalog's own change is
     done, and also for a folder above the rule's. `Sommar 2` does not follow `Sommar`. If the
     catalog refuses the change, the rule stays.
   - Locate Folder… and This Volume Moved to…: the rule follows (K-Q211).
   - The new path is saved at once. If that fails, the user is told, the rule keeps its new place in
     this session, and it is saved again at the next save and at closing.
   - Chain review: closing RawStride, or turning the catalog off, right after a folder change still
     lets the catalog finish the change, but nobody takes its answer in time: the rule would stay
     behind for good. The rules of every change the catalog has made are saved before this window
     lets go of the catalog.
   - Chain review: the catalog also answers "done" when it had nothing to move, or removed the rows
     because the new place is outside the catalog folders. The rule follows then too, and says that
     the folder was not found until that place is in the catalog.
   - A new folder with the old folder's name in the same place: the rule finds its images (K-Q214).
   - An open window holds a draft: a folder change that ends meanwhile is not undone by Save.
   - Open tabs and numbers of the collection are searched again.
   - A folder deleted by RawStride keeps its rule, so it works again after "Restore" and Update
     Catalog.
   - Chain review: renamed by RawStride while the catalog is off or still opening: the rule follows when
     the catalog opens in the same session, as the catalog does (`deferred_folder_changes`). Renamed by
     another program, or RawStride closed before the catalog opened again: the folder is not found.
   - Chain review: the collection's open tabs are searched as after a user's own search (task 5).
7. **Saving what a tab shows** (T705, done; `rawstride`: the menu, the window's opening, the texts). The user
   notices: **Save as Smart Collection…** in the Catalog menu and in View ▸ Filter (K-Q212), which opens
   the window filled in with the tab's search, stars, labels and rows, the name empty.
   - Everything a tab can hold has a rule: a search of several words is one text rule, read as the
     search box reads it; "not rejected" and "unrated" are Rating rules; several labels are one Label
     rule; a month is its Capture Date rule, to the same second. Opened and saved unchanged, the
     collection finds the same images as the tab, except for the folder.
   - The folder of a folder tab or a catalog folder's tab is not filled in (K-Q183). A Folder rule
     that belongs to the collection the tab shows is kept: it is the collection's, not the tab's.
   - A tab of a collection with All: its rules and the tab's together. With Any or None: only when
     the tab has no filter of its own, and then as a copy.
   - Greyed in Last Import, Missing, Could Not Be Read, No Capture Date and a filtered tab of a
     collection with Any or None, with the reason; also while the catalog is not open.
   - A tab without any search or filter opens the window with one empty rule, as New does.
   - Nothing is saved before Save; the tab itself is not changed.

   An independent code review comes after this task and covers both parts (asked for). Then the
   owner's hand check of K10a2.

## Decided while the list was written

The owner approved every proposal, 2026-12-23: ADR 0030 §5.10, K-Q208 (a damaged file), K-Q209
(after Save), K-Q210 (removing an open collection), K-Q211 (Locate Folder…, This Volume Moved to…),
K-Q212 (the command's name and place) and K-Q213 (the numbers' limits). After the chain review:
K-Q214 (a new folder with the old folder's name). After the second: K-Q215 (the number and an open
tab).

Known, not a question: an image that could not be read has no values, so "Description is empty",
"is not" and None find it, as "Filter…" does today. The number of "No description" therefore does not
reach zero while such images remain; they are listed under Could Not Be Read.

## The owner's hand checks

On the owner's catalog; the collections are searches and change no image. The renames and the deleted
folder on copies.

**K10a1, after task 5:** the walkthrough's *Morning*, *Opening one* and *Making one*.
1. Make No description, Five stars last year (two dates for now) and an Any and a None collection;
   the numbers equal what the tabs show after F5, also with exports hidden.
2. Write a description in No description: the image leaves the list, and the number goes down.
3. An import brings an image that matches: it appears by itself.
4. Search and filter in a collection's tab, then Show All: the collection is unchanged.
5. An empty name, a used name, no rule: Save is greyed and says why.
6. Edit, Remove, and a restart: everything is kept; a disk not connected is counted.

**K10a2, after task 7:** the walkthrough's *From what is shown*.
1. A search with stars and a filter saved from All Photos, a month and a folder's tab.
2. The command greyed in Last Import and in a filtered Any collection.
3. A Folder rule; the folder renamed, moved and undone in RawStride: the same images. Renamed in File
   Explorer: the window says that the folder was not found.
