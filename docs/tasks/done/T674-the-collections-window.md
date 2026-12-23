# T674. K10a1: New, Edit and Remove of a smart collection — Done

- **Why:** ADR 0030 §5.10, K-Q180, K-Q181, K-Q184, K-Q185, K-Q208–K-Q210 and K-Q217. The section, the tab and the
  numbers are there (T672, T673); this task makes the collections.
- **The user notices:** a plus sign on the heading of the section Collections opens a window with a name,
  whether All, Any or None of the rules must match, and the rules; Save makes the collection and opens its
  tab. Edit… and Remove… stand in a collection's right-click menu.
- **What must never happen:** a collection or a rule lost or changed without the user's Save or Remove; a
  change shown as saved when the save failed; the old rules' images under the new rules; an image removed.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `main.rs`, a new module of its own for the
  window's draft in plain Rust, `collection_window.rs`, `filter_window.rs`, `filter_text.rs`,
  `library_catalog.rs`, `library_text.rs`, `smart_collections.rs`, `lib.rs`; `docs/glossary.md`;
  `docs/test-inventory.md`.
- **Looks like:** the window of "Filter…" (`draw_filter_window`, `draw_filter_row`); the question of Remove
  from Catalog… on a folder (`draw_remove_folder_question`); the plus sign as the "more" symbol of a section's
  heading (`draw_library_band`).
- **What:**
  1. **The plus sign** is on the heading of Collections only, also when the section is folded, and is reached
     with the keyboard as the heading is. It is not there while the file of collections could not be read
     (K-Q208). A click on it does not fold the section.
  2. **The rules.** Each row has a field, a condition and a value. The fields are all those of "Filter…" and
     also Rating (the choices of the star filter, Rejected and Unrated among them, without All), Label (one or
     more, No Label among them) and any text (the search box's fields). New opens with All and one empty row.
     "Filter…" itself gets no new field and keeps its texts.
  3. **Edit** opens the same window filled in. A rule the user has not touched is saved exactly as it was, also
     one whose bound the window shows rounded. Untouched means that its field, condition and value are as
     Edit opened them; the text that narrows a value list does not count. In "between", a bound the user
     has not changed is kept exactly, also when the other is changed. A Folder rule (it can be in the file,
     but the window cannot make one before task 6) is shown as a row with its folder, which can only be
     removed.
  4. **Save** is greyed, with the reason shown in the window, while the name is empty or used by another
     collection (case ignored, as the file compares names), a rule is incomplete, or there is no rule. An
     edited collection may keep its name. An untouched rule is never incomplete, although the file can hold a
     bound that the window would not take when typed.
  5. **A failed save** (the disk, or a file changed by another program): the window stays with what was typed
     and says why; the row, the tab and the number stay as they were. The same while the catalog is not open
     here: Save is greyed and says so, and works again if the catalog is back. When Save cannot succeed while
     the window is open (the catalog lost, the file changed), the reason also says what to do: close the
     window and turn the catalog on in Settings, or start RawStride again. What was typed is then lost
     (K-Q217). A collection that is gone from the file is not made again by Save of an Edit; the window says
     that it is gone. If its name or rules in the file are no longer those Edit opened with, nothing is saved
     and the window says so.
  6. **After Save** the section, the numbers and the open tabs follow at once, in both sets of tabs, by the way
     a new reading of the file does today (`follow_collections`), which also throws away answers to the old
     rules and waits while answers are held. The file is not read again: the rows are made from the list as
     saved, and collections with unchanged rules keep their numbers. The tab keeps its own search and
     filter. A new collection's tab opens as a click on its row does, once the window is closed. If Folders
     is shown by then, Catalog is shown first; while that switch is held the collection is only saved
     (K-Q209).
  7. **Cancel, Escape and the close button** change nothing. Escape with an open list closes the list only.
  8. **Remove…** asks first, names the collection and says that no image is removed. Then its row goes and its
     tab closes (K-Q210). A failed save, or a catalog no longer open here, is told in the status line,
     and everything stays. A collection that cannot be opened has Edit… greyed with the reason, and Remove…
     as the others.
  9. **The value lists** of "is one of" count the whole catalog, whatever tab is active, also a folder's or
     none, and never the active tab's. Opening "Filter…" afterwards shows its own lists again.
  10. **The window and the question hold the program** as the filter window does: every place that asks for
      the filter window (`dialog_open` and those beside it, the keys, a dropped file) also asks for these. They
      do not open while another dialog is open. They are not closed by a change of the active tab.
- **Tests to add:**
  - The draft, in plain Rust: every kind of rule out and in again unchanged; an untouched rule with a bound
    between two days kept, and the untouched bound of a changed "between"; each reason for a
    greyed Save; the name's rules, also an unchanged name.
  - Through the drawing: the plus sign by mouse and keyboard, folded, and not there for an unreadable file; a
    collection made with each of All, Any and None, its row, number, tab and images; Edit of name and of rules;
    Remove with Remove and with Cancel; Escape and Cancel; the menu of a collection that cannot be opened.
  - A file opened again after New, Edit and Remove holds what was saved, and a rule or collection this version
    does not know is still there.
  - An edit and a removal while an old answer, an old follow answer and a held answer come: never shown. The
    collection's tab in the hidden set too.
  - A save that fails, for New, Edit and Remove; the catalog lost and back while the window is open, and the
    edited collection gone from the file, or changed in it, meanwhile. After a save the other collections'
    numbers are still shown.
  - The value lists with a folder's tab, a collection's tab and no tab active.
  - A key and a dropped file while the window or the question is open do nothing to the tab or its images.
- **Not in this task:** making or choosing a Folder rule (task 6); Save as Smart Collection… (task 7); groups
  (K10e); any change of "Filter…".
- **Rules:** `AGENTS.md` §3, §5 and §7; `README.md` rules 13 and 14; `docs/TESTING.md` §4.8 for tests that wait
  for the catalog's worker. The existing tests stay unchanged, except where one builds a whole struct that gets
  a new field.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only files named
  above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 5 of [`plans/k10a-chain.md`](../plans/k10a-chain.md). Waits for its cold read |
| 2026-12-23 | Blocked | Cold read (a fresh agent; the reviewer checked its main findings in the code): it can be done with the named files. Written in: the rows made from the saved list, so that no number is lost; what an untouched rule is, and that it is never incomplete; an edit that would write over a newer version; the order window, Catalog, tab after Save; Remove with the catalog lost. Waits for the owner: a save that cannot succeed while the window is open. The catalog is turned on again only in Settings, which cannot open meanwhile, and after a change of the file by another program every save fails until the catalog is opened again; the user can then only cancel and type it again |
| 2026-12-23 | Open | The owner decided: accepted, and the window says why and what to do (K-Q217, ADR 0030 §5.10). Written into point 5 |
| 2026-12-23 | Ready for review | New, Edit… and Remove… of a collection work as in What. 36 new tests. Chosen here: a new Rating rule starts at one star or more; the plus sign takes the place of the "more" symbol, to the left of the fold symbol, which is also a plus while the section is folded; after a failed save Save can be clicked again. Two of the tests' own frame functions in `main.rs` got two lines each that draw the new window and question; no existing test was changed. `library_catalog.rs` needed no change. No test runs the whole `App::ui`, so the two draw calls and the key loop there are only read. The 24 tests through the drawing ran three times at once: no failure. `check.ps1` all OK, 5297 passed, 170 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 1d3ff863f0647118c745b58204fe43c5b58a8d79<br>Tested state: files 47941ed358418a6b47816d5fb60db4eace708966a9ea991ab0bb8543ebc43ff4<br>Tested state at end:<br>Tested state: HEAD 1d3ff863f0647118c745b58204fe43c5b58a8d79<br>Tested state: files 47941ed358418a6b47816d5fb60db4eace708966a9ea991ab0bb8543ebc43ff4<br>Tested state: unchanged during the run |
| 2026-12-23 | Done | Review: approved. Read against each point of What: what an untouched rule and an untouched bound save, a failed or refused save, the way the tabs follow a save, and every place that asks for the filter window or for the question of Remove from Catalog…. The tests that follow the catalog's worker were read against `docs/TESTING.md` §4.8. `check.ps1` on GitHub (Windows, run 51339076313, HEAD a423721) all OK: 5297 passed, 0 failed, 170 ignored; no code warnings. No file outside the list. No independent code review: one crate, seven code files. The two draw calls and the key loop in the frame were read and are right; the owner's hand check of K10a1 shows them. Left: the window's value lists lag behind as those of "Filter…", written into that item of `known-limits-accepted.md`. Ticking all six labels of a Label rule clears them, as in the label filter, and the window then asks for a pick; stays here. The line for the collections in `CHANGELOG.md` is rewritten |
