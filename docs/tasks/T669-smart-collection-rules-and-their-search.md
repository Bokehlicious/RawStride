# T669. K10a1: the rules of a smart collection and their search — Open

- **Why:** ADR 0030 §5.10, K-Q180 and K-Q182 (owner, 2026-12-23): a smart collection is a saved set
  of rules, and its images are found in the catalog. This is the first of the chain's seven tasks: the
  rules as a model and the catalog's search by them. Nothing in the program uses them yet; the
  numbers' measurement, the file, the library section and the window are tasks of their own.
- **The user notices:** nothing yet.
- **What must never happen:** a set of rules that says nothing is read as "every image"; an image is
  left out by None because it lacks a value; the catalog is written to or its schema changed; any
  search of today gives another answer.
- **Crates:** `rawstride-core`, `rawstride-catalog`. **Files:** a new module in
  `crates/rawstride-core/src/` and `crates/rawstride-core/src/lib.rs`;
  `crates/rawstride-catalog/src/query.rs`, `src/query_tests.rs` and `src/lib.rs` (exports only);
  `docs/test-inventory.md`.
- **What:**
  1. **The rules** (`rawstride-core`, plain Rust): Match All, Any or None, and one or more rules. A
     rule is one of:
     - a row of "Filter…", with the fields and conditions it has today (`filter.rs`);
     - Rating: any choice of today's star filter except "all", with its condition
       (`rating_filter.rs`);
     - Label: one or more of today's label choices, No Label included; all six ticked is no choice,
       as in today's filter (`LabelFilter`), and is refused by point 2;
     - Folder: a disk's identity (`volume_key`) and a folder on it, with its subfolders; an empty
       folder is the whole disk;
     - any text: what the search box takes, several words being one rule.
  2. **Nothing empty:** no rules at all, a Rating rule for all stars, a Label rule without a label
     and a text of only spaces are refused with an error that tells them apart, so such a set cannot be
     made. The rules can be read back as they were given: later tasks save, show and compare them.
  3. **The search** (`rawstride-catalog`): the images of a set of rules can be listed in every way
     and order a catalog tab's are today, with and without the disks that are not connected, with the
     same counts and editor links. Each rule means what the same condition means today in "Filter…",
     the stars, the labels, the search box and a folder's tab (exact spelling; `Sommar 2` is not
     under `Sommar`). A folder that is not in the catalog matches no image.
  4. **All, Any, None:** All finds the images every rule matches, Any those at least one matches,
     None those no rule matches. A rule either matches an image or does not, also when the image has
     no value: "none of: ISO at least 800" finds an image without an ISO. In SQL a comparison with a
     missing value is neither true nor false, and turning it round does not find the image.
  5. **A tab's own filter on top:** the search text, stars, labels and rows that a query takes today
     narrow the whole set of rules, not its last rule.
  6. **The number:** the images of a set of rules can be counted without reading the list. The number
     is that of the list with the disks not connected included: Missing images are not in it.
     Exports hidden under their original are not this task's.
  7. **The value lists** of "Filter…" can be limited to the images of a set of rules, as they can to a
     folder today, also with a capture-time range.
  8. Everything that searches the catalog today keeps its answers, and no file outside the list above
     has to change for it (`Query` is also built in `crates/rawstride` and in the measuring tests).
- **Known, not a fault:** an image that could not be read has no metadata values, so None, "is not"
  and "is empty" find it, as "Filter…" does today with the last two. Its file name, folder, stored
  stars and label still count: None does not find it when such a rule matches it.
- **Tests to add** (on made-up catalogs, as `query_tests.rs` has them):
  - All with one or several rules gives the same images, order and counts as today's filter with the
    same conditions, for every kind of rule.
  - For every kind of rule and condition, and for mixed sets: All, Any and None equal the
    intersection, the union and the rest of what the rules find one by one, over the images that are
    not Missing. The catalog has images without each value, unreadable ones, ones on a disk not
    connected, and Missing ones.
  - None finds an image without a value, one named test per kind: a number, a capture date, a rating,
    a label, a text field, keywords, and for any text an image with nothing but its file name.
  - A text rule of two words with Any, next to another rule: both words are needed for the text rule.
  - Any and None with a search, stars, a label and a row on top; and a text rule with a search text
    on top.
  - The list agrees with `query`, with and without a limit; the number equals the list's length.
  - Folder: a subfolder is found, a name that only begins the same is not, nor the same path on
    another disk; the whole disk; a folder not in the catalog with All, Any and None.
  - The value lists within Any, None and a Folder rule, and with a capture-time range.
  - Each empty set and rule of point 2 is refused.
- **Not in this task:** the hidden exports and any measurement (task 2); names, identities and the
  file (task 3); the interface (tasks 4–7); a changed "Filter…"; new conditions (K10d); groups (K10e).
- **Rules:** `AGENTS.md` §3 and §5; `docs/TESTING.md`; no new dependency, no schema change. The
  existing tests stay unchanged.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only the
  files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 1 of [`plans/k10a-chain.md`](plans/k10a-chain.md) (its chain review is in the list). Waits for its cold read |
| 2026-12-23 | Open | Cold read (a fresh agent): nothing stops the task, harms the files or needs the owner. Written in: what an unreadable image still matches on, all six labels ticked, and what an image without any text is |
