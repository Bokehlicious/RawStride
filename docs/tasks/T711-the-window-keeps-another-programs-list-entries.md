# T711. The metadata window keeps list entries another program has added — Open

- **Why:** the owner wants no information already in the metadata to be lost (2026-12-25), and approved this task 2026-12-29; found by T708's cold read. A changed list field, such as Keywords, is written as the
  whole list the window shows (`field_edit`, `Edit::Set`). What another program added to the file after the window read it is then lost. T708 does not help: the programs need not save at the same time.
- **The user notices:** nothing in the ordinary case. When another program has changed the list meanwhile, its new entries are still there after OK or Save, and those it removed do not come back.
- **What must never happen:** an entry the user neither added nor removed is lost or comes back; an entry the user added is missing or a removed one is left, without a message; the ordinary save gives another result than today.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:** `edit.rs`; in the shell `editor.rs`, and `main.rs` and `metadata.rs` where they match on `Edit`; their tests; `rawstride-metadata/tests/edits.rs`; `docs/test-inventory.md`.
- **What:**
  1. **A new `Edit`** for a list of plain texts carries the entries the window **read** (from the read metadata's value, not from the split text) and the entries **wanted**. It is applied to the file's own values when
     they are read for the write, so also after T708's new start. Point 5 is checked first:
     - The file's entries are those read (the same entries in the same order, exact text, not `same_value`; no value is an empty list): the wanted list is set, or the property cleared when it is empty, exactly as `Set` and `Clear` do today (order, repeats, the entry with a comma that the text splits).
     - They are not: the text splits an entry with a comma, so each read entry is compared by its **pieces** (`list_entries`). A read entry is taken out of the file's only when one of its pieces is no longer wanted; a wanted entry that is a piece of a read one is not added.
       The other wanted ones that are missing come last, in order, each once. Exact text, as `Edit::Entries` (U12d-Q1). An empty result clears.
  2. **Variables** are filled in the wanted entries before anything is compared, and the list is cleaned as a `Set`'s. The entries the user did not type are escaped, as today; those read are given as they are. A wanted list that was not empty and that the
     filling empties is no change, as today.
  3. **The window sends it** for a changed list field of the window's image, also when it is emptied, Creator too (`collect`). The form keeps the read list beside its text (`FieldState`). When both programs have changed the same creator, both names are kept, the file's first (ADR 0017 U12d-Q11). `field_edit` still gives a `Set` to the template window and Save as Template….
  4. **A property with an open conflict in what the window read** is sent as `Set` or `Clear`, as today: the user has decided it (Q1).
  5. **An open conflict that is new at the write** (the window had none; another program changed only one of XMP and IIM in a file without an IIM checksum) leaves the property alone and gives `ConflictKept`, as U12d-Q6 does for a marked image, also when nothing
     else is written (`entries_left_alone`). This holds also when the value read is unchanged: with only IIM changed it is still XMP's, and setting the list would remove the new IIM entry. What was typed in that field is typed again (U12d-Q12). The window's image is read again after the write and shows the conflict.
  6. **"Apply to {n} Marked":** the window's image gets this edit; the others get `Edit::Entries`, as today.
- **Not changed:** texts, dates, choices, contact fields and structure lists (places, persons, artworks: Q-E33); the import; templates applied from the menu; the golden answers; all texts for the user.
- **Accepted:** when the lists differ, a new order or an entry put in the middle is not kept: the file's order stands and new entries come last. Two entries that differ only in upper and lower case are two entries, as today. Of two equal entries in the file both stay when the user removes one. A list whose conflict the user decides in the window (point 4) is written whole, also over what came meanwhile.
  A form that is saved again after its reload failed, or after a write with an unknown outcome, compares with its old read: an entry its first save added then counts as another program's. When a program that knows only IIM has changed a JPEG, a keyword over 64 bytes is the cut one, as after any other write (`bring_in_line`).
- **Edge cases:** the other program added, removed, reordered or emptied the list, or made the first one; both added or both removed the same entry; the user only reordered; the user emptied the list and the other program added one entry (it stays); no sidecar at the read and one at the write; repeats in the file; an entry with a comma or braces; a variable that fills to an entry already there, and to nothing;
  a chosen conflict value and then a changed text; a list with qualifiers (left as it is, ADR 0007 §8); only IIM changed, with and without a checksum; an entry with a comma that the other program removed, and one it kept; Load Template… with and without +.
- **Tests to add:** each edge case on the edit without files; from the form to the edits, for OK and for a batch; with ExifTool, on a sidecar and a JPEG: a keyword added after the read is kept, and the ordinary save gives the same bytes of metadata as the `Set` did; a new start (T708) keeps the other program's keyword.
- **Tests that change:** those that expect a `Set` or `Clear` of a list field from the form, only in that. The report names each.
- **Rules:** `AGENTS.md` §3, §4 (nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/lists-write-only-changes`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written by the reviewer from the code. Waits for its cold read |
| 2026-12-29 | Blocked | Cold read: it can be built in the listed files. Corrected in the text: the conflict is checked first (an entry in IIM could be lost), what "those read" means, entries with a comma, what is accepted. Two questions wait for the owner: Creator, and what was typed when a new conflict is found. Other losses found beside the task are in `known-limits.md` |
| 2026-12-29 | Open | The owner's answers: U12d-Q11 and U12d-Q12 in ADR 0017 |
