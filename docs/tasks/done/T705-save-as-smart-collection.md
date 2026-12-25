# T705. K10a2: Save as Smart Collection… — Done

- **Why:** ADR 0030 §5.10, K-Q183, K-Q212, K-Q221 and K-Q222.
- **The user notices:** **Save as Smart Collection…** in the Catalog menu and in View ▸ Filter opens the window of
  a new collection, filled in with what the tab is searched and filtered by.
- **What must never happen:** a condition of the tab left out or changed without the user being told; anything
  saved before Save; the collection that the tab shows changed; the tab's own search or filter changed.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `main.rs`, `shell.rs`, `shell_text.rs`,
  `collection_window.rs`, `library_text.rs`, `lib.rs`; `docs/glossary.md`; `docs/test-inventory.md`.
- **Looks like:** the menu items around it (`menu_item`, `filter_menu`), greyed with a reason as Rename Folder… is
  (`folder_item`), in both menus; `filter_menu` gives a choice, not a command; the window as New opens it (`open_collection_window`).
- **What:**
  1. **The command** stands in the Catalog menu below Search the Catalog…, and in View ▸ Filter below Filter…. It
     has no default key (K-Q212) and no key action, as the View menu's Folders and Catalog (K-Q157). It works from
     a folder's tab in Folders and from a catalog tab; the preview has no menu bar. It opens no window over another
     dialog.
  2. **What is filled in**, as rules of a new collection with All and an empty name, in this order: the search, when
     it has at least one word, as one Any Text rule, its text as typed; the stars as one Rating rule, "not rejected", "unrated" and "rejected" among them;
     the labels as one Label rule; every filter row, exactly as it is, to the same second and the same number. A
     month's tab has its month as a Capture Date row and keeps it, if the user has not removed it. Text typed in
     the search box and not applied yet counts, here and in what greys the command: one function reads the tab's
     conditions for all three uses, and applies nothing.
  3. **Not filled in:** the folder of a folder's tab, in Folders or in Catalog, and the map's boxes that narrow the
     filmstrip only (ADR 0028 L3-Q18, L3-Q19). The window says nothing about that, but opened from a tab in Folders
     whose folder is not under a catalog folder it says "This folder is not in the catalog, so its images will not
     be found." for as long as it is open (K-Q221). Save is not greyed by it. Other differences are accepted
     (K-Q222).
  4. **From a collection's tab:** with All, the collection's rules, its Folder rules too, and then the tab's own.
     With Any or None, only while the tab has no search or filter of its own; then its rules and its Any or None.
     It is a new collection in both cases. The rules come from the list of collections, not from the tab's copy,
     which waits while a move, a delete or a compare holds the answers. A collection no longer in the list greys
     the command.
  5. **A tab without search and filter** opens the window with one empty rule, as New does.
  6. **Greyed, with the reason** as hover text: in Last Import, Missing, Could Not Be Read and No Capture Date; in a
     tab of a collection with Any or None that has a search or filter of its own; while the catalog is not open
     here or the file of collections could not be read (K-Q208); in an empty tab, with neither a folder nor a catalog
     list (closing the last tab leaves one). "The catalog is not open" gets a text of its own here: the window's
     speaks of what was typed.
  7. **Untouched rules** are saved exactly as the tab has them, also where the window shows a number or a date
     rounded, as Edit does. Save, its reasons and what follows are New's (K-Q184, K-Q209).
- **Tests to add:**
  - Plain Rust: each kind of condition into its rule and out of the window unchanged; a bound between two shown
    values; the order; a collection with All, Any and None, with and without the tab's own filter.
  - With the catalog's worker: a tab of All Photos, a month, a search, and a collection with All, each with search,
    stars, labels and rows, saved unchanged: the new collection finds exactly the tab's images. A catalog folder's
    tab: also those outside the folder.
  - The line of K-Q221: from a folder outside the catalog folders, and not from one inside, nor from a catalog tab,
    New or Edit.
  - An empty tab; a search of spaces only; text typed and not applied in a tab of an Any collection; a collection
    edited while the answers are held. The test of typed text sets the time of typing anew just before the
    command and sees that the text is still not applied.
  - Through the menus: both places, enabled and greyed with each reason; from Folders; Cancel changes nothing; the
    tab and the collection it shows are as before after Save.
- **Not in this task:** groups (K10e); a choice to replace the collection the tab shows; any change of "Filter…".
- **Rules:** `AGENTS.md` §3, §5 and §7; `README.md` rules 13 and 14; `docs/TESTING.md` §4.8. The branch is
  `k10a2/folder-rule-and-save`. The existing tests stay, except lists of all commands or menu items, which get the
  new one.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only files named above and
  this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-25 | Blocked | Added, task 7 of [`plans/k10a-chain.md`](../plans/k10a-chain.md). Waits for its cold read |
| 2026-12-25 | Blocked | Cold read (a fresh agent; the reviewer checked its findings in the code): it can be done with the named files. Written in: an empty tab is still a tab; typed text also decides whether the command is greyed; the rules come from the list, not the tab's copy; a blank search gives no rule; a text of its own while the catalog is not open; the places in the menus. Waits for the owner: from a folder's tab in Folders the collection can also find fewer images, when the folder is not in the catalog, or others, since exports are hidden by another rule there |
| 2026-12-25 | Open | The owner approved both proposals: K-Q221 and K-Q222 (ADR 0030 §5.10). Written into point 3 and the tests |
| 2026-12-25 | Ready for review | Points 1 to 7 and every test under "Tests to add" are written, 20 more tests. One function that only reads gives the filled-in rules and the reason of the greyed command, and counts text typed and not applied yet; a new field of a tab or a new kind of catalog tab does not compile until it is handled there. The line of K-Q221 is not shown when the catalog's list of folders cannot be read, and a folder that is gone is compared by the letter its disk last had. Checked on Linux only: the format, clippy for the Windows target, and the tests in a patched copy, where 26 deliberate breaks were each found by a test. The test of a real folder inside the catalog ran there on a made-up disk alone and needs Windows |
| 2026-12-25 | Done | Review: approved. Read against each point of What: the one function that reads the tab, which names every field of a tab and every kind of catalog tab, so that a new one does not compile until it is handled; the exact rules through the window; typed text; the rules from the list; the greyed command in both menus; the line of K-Q221. The independent code review that the chain asks for covered both parts of K10a (1342524..a6c9200 and 3ce8818..09bd680) and found nothing. `check.ps1` on GitHub (Windows, run 51825071850) all OK: 5855 passed, 0 failed, 173 ignored.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 09bd680ae74942bb55d3639be6c195ed45a69275<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Not tried: the menus and the window on a screen; the owner's hand check of K10a2 shows them |
