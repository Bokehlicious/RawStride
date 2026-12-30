# ADR 0030 K10d: the chain

Moving dates, and the rows Edited, Exported and Export Older Than Edit, in "Filter…" and as rules of a smart
collection (ADR 0030 §5.10, K-Q194, K-Q195). Written by the reviewer, 2026-12-30. No task number is given until the
task before it is Done (`reviewing.md` §6 point 5). **Proposed, not approved yet:** the split and the questions below.

Built on (read in the code, 2026-12-30): the calculation of a moving date (`moving_date.rs`, T691); a row and its
condition (`rawstride-core`, `filter.rs`); the window's rows (`filter_window.rs`, `collection_window.rs`); the file of
collections (`encode_rule`, `decode_rule`); the catalog's search (`query.rs`, `push_row`, `set_predicate`); the marks
(`editor_files.rs`, `edit_marks`) and the catalog's table `editor_links`, which holds the same files with their times,
so no schema change is needed; the numbers (`collection_numbers.rs`).

## The split

The step has two things that the user notices, so it is proposed in two parts, with one hand check after the last.

**K10d1. Moving dates**
1. **A moving date in a row, a rule and the file** (`rawstride-core`, `rawstride-catalog`, `smart_collections.rs`). The user
   notices nothing yet.
   - The row keeps the moving date itself, never the fixed dates of one day. The day is given to each search and count.
   - A moving date that gives no days finds no image, and its rule is never dropped: with Any or None the collection
     would then find other images.
   - The file keeps it as itself. A version from before this task shows the collection as one that cannot be opened and
     keeps it whole, as for every rule it does not know; nothing else in the file is touched.
2. **The choices and the new day** (`rawstride`). The user notices: This Year, Last Year and Last … Days for Capture Date
   in "Filter…" and in a collection's window; Save as Smart Collection… keeps them as moving dates.
   - The computer's local date. Tabs and numbers follow a new day (K-Q231).
   - A number of days that is not 1 to 36,500 greys OK and Save, and the window says why.

**K10d2. Edits and exports**
3. **The three rows in the catalog and in folders** (`rawstride-core`, `rawstride-catalog`, `rawstride`, the file of
   collections). The user notices nothing yet.
   - One meaning in both places, that of the marks: the same files, the same 60 seconds, only the profiles that are active.
     A test compares the row with the marks for the same files.
   - In a folder an image is not known until the folder's names have been read, and is then hidden as for other rows.
   - Measured on made-up images as T670: a collection with each of the rows. More than about a second goes to the owner.
4. **The choices** (`rawstride`). The user notices: Edited, Exported and Export Older Than Edit, each Yes or No, in both
   windows; K-Q232 to K-Q234.
   - Tabs and numbers follow when an edit file or an export is new, changed or gone, as the marks do today, and when a
     profile is changed in Settings.

For all: read only, no image and no catalog row is changed; the glossary and the change log; a release waits for each part's
last task.

## Questions to the owner

| # | Question | Proposal |
|---|---|---|
| K-Q231 | What happens at midnight | The numbers and the open tabs with a moving date follow by themselves, also when the computer has slept over midnight. The cost: an image can leave the tab while the user works past midnight |
| K-Q232 | The export files themselves (**with K-Q140 and K-Q148**) | A confirmed export whose original is in the catalog is found by none of the three rows. Otherwise Exported: No would list every finished picture in the catalog, since an export has no export of its own and is only hidden when its original is found too. The cost: with None of the rules the exports are still found, since None finds all that the rules do not |
| K-Q233 | No editor profile is active in Settings | The three rows find nothing, and the window says that no profile is active. Otherwise Edited: No would list every image as not edited. The cost: such a collection is empty until a profile is active |
| K-Q234 | What No means for Export Older Than Edit | Every image that is not Yes, also one that was never edited or exported. The user adds Exported: Yes to leave those out |

## The owner's hand check

After task 4, on the owner's catalog; no image is changed. Written with task 4.
