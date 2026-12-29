# T716. A keyword another program saved only among the hierarchical keywords stays — Blocked

- **Why:** the owner wants no information already in the metadata to be lost (2026-12-25), and chose this task before K10e (2026-12-29); found by T711's cold read. When RawStride writes the keywords, a flat
  `lr:hierarchicalSubject` is made equal to `dc:subject` (ADR 0007 §8 Q15, T205), so an entry that is only there is removed.
- **The user notices:** a keyword that another program saved only in that list is still in that program after the keywords are changed in RawStride. RawStride does not show it.
- **What must never happen:** a keyword the user removed or renamed in RawStride is left in the hierarchical list; an entry the user has not seen is removed; a file whose lists hold the same keywords is written otherwise than today; a list with levels is touched.
- **Crate:** `rawstride-metadata`. **Files:** `read.rs`, `write_plan.rs`; `sidecar_changes.rs` and `edit.rs` where they follow; their tests, `sidecar_changes/tests.rs`, `tests/read.rs`, `tests/edits.rs`; `docs/test-inventory.md`.
- **What:**
  1. **The read** keeps, beside that the list is flat, its **own entries**: those that are not among the file's keywords, exact text, in the file's order, each once. The file's keywords are those in the primary XMP's `dc:subject` and, for a file that has it, in IIM
     Keywords. A keyword that only IIM and the hierarchical list have is shown to the user, so it is not an own entry.
  2. **The plan** writes the hierarchical list as the new keywords, as today, and after them the own entries that are not among them. Without own entries the arguments are the same as today, in the same order.
  3. **The keywords cleared:** the own entries stay in the list; without any the property is removed, as today.
  4. The sidecar's values (`SidecarChanges`) say the same as ExifTool's arguments (T706), also when the keywords cannot be given as values.
- **Not changed:** when the list is written (only when the keywords are); a list with a `|` or a qualifier; `mwg-kw:Keywords`; that the list is never created; nothing new is shown, searched for or put in the catalog; no text for the user.
- **Accepted, if the owner agrees:** RawStride cannot tell a new keyword from an old one that another program left behind when it changed only `dc:subject`. Both stay.
- **Edge cases:** the user adds a keyword that is already an own entry; repeats in either list; one entry as a text, not a list; no `dc:subject`; keywords brought in line from IIM; an IIM keyword cut at 64 bytes whose full text is in the hierarchical list; a keyword with a comma or `|`;
  a line break in an own entry (`-ec`); a RAW file whose camera XMP has keywords; a template, a batch and the import; T708's new start; saving twice.
- **Tests to add:** each edge case on the read and the plan without files; with ExifTool on a JPEG and a sidecar: an own entry stays when a keyword is added, removed and renamed and when all are cleared, and the second save changes nothing.
- **Tests that change:** those that build `XmpPresent` with the flat list, only in that. The report names each.
- **Rules:** `AGENTS.md` §3, §4 (nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `fix/keep-hierarchical-keywords`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written by the reviewer from the code. Waits for its cold read and for the owner's answer to what is accepted, since it changes ADR 0007 Q15 |
