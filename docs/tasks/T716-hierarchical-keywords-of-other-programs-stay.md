# T716. A keyword another program saved only among the hierarchical keywords stays — Ready for review

- **Why:** the owner wants no information already in the metadata to be lost (2026-12-25), and chose this task before K10e (2026-12-29); found by T711's cold read. When RawStride writes the keywords, a flat
  `lr:hierarchicalSubject` is made equal to `dc:subject` (ADR 0007 §8 Q15, T205), so an entry that is only there is removed.
- **The user notices:** a keyword that another program saved only in that list is still in that program after the keywords are changed in RawStride. RawStride does not show it. A keyword no longer disappears because the file's list also holds an empty one.
- **What must never happen:** a keyword the user removed or renamed in RawStride is left in the hierarchical list; an entry the user has not seen is removed; a file whose lists hold the same keywords is written otherwise than today; a list with levels is touched.
- **Crate:** `rawstride-metadata`. **Files:** `read.rs`, `write_plan.rs`; their tests, `sidecar_changes/tests.rs`, `tests/read.rs`, `tests/edits.rs`; the 12 files `tests/golden/expected/*.read_metadata.txt` and `*.read_metadata_many.txt`; `docs/test-inventory.md`.
- **What:**
  1. **The read** keeps, beside that the list is flat, its **own entries**, in the file's order, each once. They are worked out after `reconcile`, since an edit replaces the old keywords before the plan is made. The file's keywords are what the read gives for Keywords, wherever it came from
     (the primary XMP, IIM, the camera's XMP in a RAW), and every value of a conflict on Keywords. An entry is own only when at least one of its pieces (`list_entries`) is not a piece of any of these, exact text, and it is not the full text of a keyword that IIM holds cut (`same_value`). So an entry of
     nothing but white space is never own.
  2. **The plan** writes the hierarchical list, whenever it writes the keywords (also through `bring_in_line`), as the new keywords, as today, and after them the own entries that are not among them. Without own entries the arguments are the same as today, in the same order.
  3. **The keywords cleared:** the own entries stay in the list; without any the property is removed, as today.
  4. The sidecar's values (`SidecarChanges`) say the same as ExifTool's arguments (T706); an own entry never makes the write impossible to give.
  5. **An empty entry of a list is not sent to ExifTool**, in XMP and IIM, for every list of texts: `-TAG=` or `-TAG= ` in the middle clears what was given before it. Tried 2026-12-29 with 13.64: `a`, a space and `b` in the file and `c` added gave `b`, `c`. A list with nothing but such entries clears the property. The file's empty
     entries go when that list is written.
- **Not changed:** when the list is written (only when the keywords are); a list with a `|` or a qualifier; `mwg-kw:Keywords`; that the list is never created; nothing new is shown, searched for or put in the catalog; no text for the user.
- **Accepted (owner, 2026-12-29, ADR 0007 Q24):** RawStride cannot tell a new keyword from an old one that another program left behind when it changed only `dc:subject`. Both stay, so an old one can show up again in DxO PhotoLab, which reads this list (the reason for Q15). It goes when it is removed in the other program, or
  added as a keyword in RawStride, saved, removed and saved again.
- **Accepted:** the full text of a cut keyword is replaced by the cut one, as today. An entry that differs only in case or Unicode form is another entry. ExifTool drops spaces first in an entry.
- **Edge cases:** the user adds a keyword that is already an own entry, and then removes it (it is gone from both lists); repeats in either list; one entry as a text, not a list; no `dc:subject`; keywords brought in line from IIM; an IIM keyword cut at 64 bytes whose full text is in the hierarchical list; a keyword with a comma; one with `|` (the list then has levels and is not touched again, as today); an empty text and a space in either list;
  a line break in an own entry (`-ec`); a RAW file whose camera XMP has keywords; a template, a batch and the import; T708's new start; saving twice.
- **Tests to add:** each edge case on the read and the plan without files; with ExifTool on a JPEG and a sidecar: an own entry stays when a keyword is added, removed and renamed and when all are cleared, and the second save changes nothing.
  An own entry stored as one text, not a list, passes the check of the copy. Point 5 with ExifTool on both kinds of file.
- **Tests that change:** those that build `XmpPresent` with the flat list, only in that, and the 12 golden answers, with the new field and nothing else. They are generated (`docs/TESTING.md` §9), never written by hand: in the Linux copy, and the Windows run checks them. The report names each.
- **The reviewer's when done:** the two places in `known-limits.md`, `CHANGELOG.md`.
- **Rules:** `AGENTS.md` §3, §4 (nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `fix/keep-hierarchical-keywords`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written by the reviewer from the code. Waits for its cold read and for the owner's answer to what is accepted, since it changes ADR 0007 Q15 |
| 2026-12-29 | Blocked | Cold read: it can be built after changes, now made: what the file's keywords are (a removed one could have stayed), empty entries (point 5; a loss that is there today, tried by the reviewer too), the golden answers, the files, what the owner must know of Q15. Two waits: the owner's answer to what is accepted, and to point 5, which was not in the owner's order. The reader printed the first four comment lines of ExifTool's start script by mistake; nothing of it is used |
| 2026-12-29 | Open | The owner approved both: entries that only the hierarchical list has stay, old ones too, and point 5 (ADR 0007 Q24) |
| 2026-12-29 | Ready for review | Points 1–5 built. The read keeps the list's own entries (`XmpPresent::own_hierarchical_entries`), the plan writes them after the keywords, and a list's empty entries are taken out before the arguments and the sidecar's values are made. Run on Linux with ExifTool 13.64: fmt; clippy for the Windows target; `cargo doc` for the Windows target; the crate's tests (914 passed, the 5 known Linux failures); the same in a scratch copy with stand-ins for the Windows calls (1071 passed, the 3 known failures of locked files), where 25 faults put in one at a time each made a test fail. The copy gave today's golden answers before the change; the 12 generated after it differ in the new field only. `check.ps1` not run (Windows). For the review: a list that is stored as one text is read and planned right and passes `verify_copy`, but the safe write refuses the file, as before this task, since ExifTool warns `Fixed incorrect list type`; `sidecar_changes/tests.rs` has one test changed for point 5; Exif Artist gets the first creator that is not empty |
