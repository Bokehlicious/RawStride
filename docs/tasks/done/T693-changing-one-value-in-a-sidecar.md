# T693. H2: changing single values, and a new sidecar — Done

- **Why:** ADR 0032 H2, Q-E4, Q-E15, Q-E27; task 2a of `plans/h2-chain.md`. T692 finds where each value stands in
  a `.xmp` sidecar; this task changes, adds and removes those that are one text, such as a rating, a label, a rotation or
  a capture time, and makes the text of a new sidecar.
- **The user notices:** nothing. No other code uses it yet, and it opens no file.
- **What must never happen:** a byte outside the changed property is changed; another property is lost, moved into
  another language or read as something else; a value that reads back as another than the one given; a crash.
- **Crates:** `rawstride-metadata`. **Files:** a new module and its tests in
  `crates/rawstride-metadata/src/sidecar_build/`; `src/sidecar_build.rs`, `sidecar_build/xml.rs` and `sidecar_build/rdf.rs` only for
  what the new module needs from them; `sidecar_build/tests.rs` only to share its samples and helpers with
  the new tests; `docs/architecture.md` (the crate's row); `docs/test-inventory.md`.
- **What:**
  1. **Changing:** from a `SidecarBuild` and a list of changes, the bytes of the new file, or the reason why
     not. A change names a property as the property table does (`xmp:Rating`) and either sets a text or
     removes the property. All changes are made, or none. The caller has the same `SidecarBuild`, so it can
     compare what stands there with what it knows before it asks (task 4b does that).
  2. **What can be set here:** a property that is one text. Refused, each with a reason: one that the property
     table has as a list, a text in languages or a structure, and `lr:hierarchicalSubject` (task 2b); a prefix without
     an address in `NAMESPACES`; a name that is not an XML name; the same property twice in the changes; an empty text (removing is its own change); a character
     XML forbids; a property that stands in the file with a value that is not one text, or is
     `Unchangeable`, also when it is to be removed.
  3. **A property that is there** keeps its form and its place. Only the text between its quotes or its tags is replaced;
     an element that closes itself (`<a/>`) is opened, with its declarations kept. One that already reads as the given
     text is left alone, so a change that changes nothing gives the same bytes.
  4. **A property that is not there** is added as an element, last in an `rdf:Description`. Preferred is the first one
     that knows a prefix for the address, then the first one. One with `xml:lang` or another `xml:` attribute on it is not used; when it
     stands further out, so that every place would inherit it, the change is refused. It is refused too when every `rdf:Description` has
     such an attribute; no new one is made beside them. One that closes itself is opened. Without any `rdf:Description`, one with an
     empty `rdf:about` is added in `rdf:RDF`, which is opened if it closes itself. `SidecarBuild` is to say which elements have `xml:` attributes.
     - The prefix is one that stands for the address there. If there is none, the usual one is declared on the new
       element; if the usual one is taken for another address there, another name is declared. The
       same holds for `rdf` in a new `rdf:Description`.
     - Line ends and indentation follow what is already there. Several new properties come in the order of the changes.
  5. **Removing** takes away the attribute with the white space before it, or the element. When the element has its lines for
     itself, they go too, with their indentation and one line end. Nothing else is tidied: an `rdf:Description`
     without properties and a declaration that nothing uses stay. Removing what is not there changes nothing. A place removed and a place added to
     may touch, for example when the last property goes and another comes.
  6. **How a text is written:** `&`, `<` and `>` as references everywhere; in an attribute also its quote, tabs and line
     breaks; a carriage return always. Every other character as itself, in the file's encoding.
  7. **The check, at every change and not only in tests** (chain review). The new bytes are read again with
     `SidecarBuild::read`, and it is checked that:
     - each part of the old text between the changed places stands in the new text, in the same order, with only the intended text between them;
     - every property that was not changed is there with the same name, the same place among the others, the same written
       form and the same text, and is as changeable as before;
     - each property that was set is there once and reads as exactly the text given, and each removed one is
       gone; the encoding is the same.

     - each changed place is one the old file allows for that change: the property's value; its whole element or attribute with nothing more
       than the white space of point 5; an empty place for what is added; or the `/>` that is opened. A comment or anything else in it is
       a fault (cold read: nothing else would notice that it went).

     If anything differs, or the new file would be refused, no bytes come out but a reason of its own. The
     check does not use what the writing computed, except the changed places.
  8. **A new sidecar:** from the changes alone, the bytes of a file in UTF-8 without a byte order mark, with both `xpacket`
     lines, `x:xmpmeta` with `x:xmptk="RawStride"`, one `rdf:Description` with an empty `rdf:about`, and the properties as elements
     with their usual prefixes. The refusals of point 2 and the check of point 7 hold here too.
     Without anything to set there is no sidecar, and that is an answer of its own.
  9. **The work follows the size** of the file and the number of changes, also for a strange file (Q-E15). `prefix_of` looks
     through all declarations, so it is not asked once per property or `rdf:Description`.
- **Tests to add** (all text made up):
  - set, changed, set to the same and removed: as an attribute and as an element, in each sample of T692, the golden
    file and with other prefixes; written out in full for a few, so that the review can see the bytes;
  - each rule of points 2–6 and 8, each refusal; CRLF; UTF-8 with a byte order mark and both UTF-16; an attribute alone on its line and
    between others; an element on a line with others; text with every special character, and characters outside the basic plane;
  - an inherited language never reaches a property that is added;
  - several changes at once, also next to each other and in the same `rdf:Description`, in another order than the file's;
  - the check of point 7 is tested by itself: made-up wrong results (a byte changed elsewhere, a comment or a blank line taken with a removal,
    a property lost, moved or doubled, a wrong value, another encoding) are each refused;
  - with ExifTool, in the ordinary run (`docs/TESTING.md` §4.5): for each sample in UTF-8 and a list of changes, the file written here and
    the one ExifTool writes for the same changes give the same values in ExifTool, and everything else in ExifTool's listing is as it was
    before the change, except its own toolkit name in the file it wrote; the same for a new sidecar. Among the texts are one that begins and ends
    with a space, one of white space only and one with a line break: if ExifTool trims them, the test states what it does, since task 4b needs to
    know. All differences are reported together.
- **Not in this task:** lists, languages and structures (2b); which form a date or a number is given in (task 3); the
  safe write, the comparison with the plan's values, the fallback (task 4); opening files.
- **Rules:** `AGENTS.md` §3, §4 (clean room: not from ExifTool's source), §5 and §7. No new dependency. No existing test is
  changed, only shared. The branch is `h2/sidecar-write`.
- **Checks while working** (the same exception from `AGENTS.md` §5 as for T692, owner, 2026-12-23): `cargo fmt --all --check` where it
  runs, else `rustfmt --check` on the files; `cargo test -p rawstride-metadata`; `cargo clippy -p rawstride-metadata --all-targets`.
  The reviewer runs `check.ps1` on GitHub.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` and `git status` show only the files above and
  this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Open | Written from the chain's list. The owner said yes in advance to the same way of working as T692: an agent of its own writes the code and the reviewer reviews it, the crate is checked on its own on Linux, and `check.ps1` runs on GitHub on this branch. Waits for its cold read |
| 2026-12-23 | In progress | Cold read (a fresh agent): nothing stops the task and nothing needs the owner. Written in: the check also looks at the changed places themselves, or a comment beside a removed property could go unnoticed; what is refused when every `rdf:Description` has a language; places that touch; looking up prefixes; white space at the ends of a text. Not split: one result |
| 2026-12-23 | Ready for review | New `sidecar_build/change.rs` (`Change`, `Action`, `ChangeError`, `ChangeRefusal`, `SidecarBuild::change`, `new_sidecar`), `check.rs` (the check of point 7 and `CheckFault`) and `change_tests.rs` (30 tests). `SidecarBuild::outermost` and `ElementPlace::has_xml_attributes` say which elements have `xml:` attributes. In `tests.rs` only visibility changed. On Linux: `cargo test -p rawstride-metadata` 650 passed and 66 failed before, 679 and 67 after; the one more is this task's ExifTool test, and ExifTool is not there. Clippy: the same seven warnings as before, in other files; `rustfmt --check` on the files OK. Work measured on strange files of up to 50 MB with 100,000 to 400,000 changes: it follows the size (one quadratic step was found this way and corrected). **Not run:** `check.ps1` and the ExifTool test, so what it expects for white space at the ends, white space only, tabs and line breaks is a guess, collected in `READINGS`. The total in `docs/test-inventory.md` is the last one plus 30, not a run |
| 2026-12-23 | Ready for review | `check.ps1` on GitHub (run 51452594390): 5395 passed, 1 failed, 170 ignored, everything else OK. The one was this task's ExifTool test, with 17 differences, all in the file ExifTool wrote itself. The guesses in the row above held for the files written here: ExifTool reads white space at the ends, white space only, tabs, LF, CRLF and CR exactly as given. In ExifTool's own file a text that begins with a space has one space less there, and darktable's empty list `masks_history` is gone; why was not looked into. The test now expects exactly that for ExifTool's own file, and the same as before for ours; `READINGS` is now `TEXTS`. Only `change_tests.rs`, the line in `docs/test-inventory.md` and this row changed. **Not run:** the corrected test with ExifTool |
| 2026-12-24 | Done | Reviewed: the code read against the nine points; 21 faults put in one at a time, 19 found by a test. The two others are extra safety in the reviewer's reading: the order of an empty and a filled place that begin together, and the last look for changes without a place, which the comparison of the bytes finds first. `check.ps1` on GitHub (run 51456563971, 1065354): all OK, 5396 passed, 0 failed, 170 ignored, no code warnings. ExifTool 13.68 reads every changed value from our files as given, and all else as before. Left, in `plans/h2-chain.md`: what ExifTool's own write loses (task 4b) |
