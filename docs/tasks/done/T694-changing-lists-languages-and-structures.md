# T694. H2: changing lists, languages and structures — Done

- **Why:** ADR 0032 H2, Q-E15, Q-E27, Q-E28, Q-E31; ADR 0007 §8; task 2b of `plans/h2-chain.md`. T693 (in `done/`) changes the
  properties of a `.xmp` sidecar that are one text and refuses the rest. This task adds keywords and other lists, titles and other
  texts in languages, and places, persons and other structures. After it the engine can write everything RawStride saves in a sidecar.
- **The user notices:** nothing. No other code uses it yet, and it opens no file.
- **What must never happen:** a byte outside the changed property is changed; another language, or a detail of a place or a person that
  RawStride does not know, is lost, or lands in another place or person; a value that reads back as another than the one given; a crash.
- **Crates:** `rawstride-metadata`. **Files:** the modules in `crates/rawstride-metadata/src/sidecar_build/` (a new one for this, with its own
  tests); `src/sidecar_build.rs`; `docs/architecture.md` (the crate's row); `docs/test-inventory.md`.
- **What:** `SidecarBuild::change` and `new_sidecar` take these values beside the single text. All that T693 says of them still holds where nothing
  else is said here: all changes or none, where a new property is put and with which prefixes, layout, how a text is written, `xml:` attributes around, encodings, the check.
  1. **The values.** A change can set one of:
     - a **list** of texts;
     - **languages**: texts, each with its language;
     - a **structure**: its fields, each named as the property table does (`Iptc4xmpExt:City`), with a value of any of these kinds, or as **kept**: the old field stays byte for byte,
       whatever its form. The reading leaves out a value it cannot understand, such as a wrong date, and the caller must be able to say so;
     - a **list of structures**: its entries, each with its fields and, if it was there before, the number of the old entry it comes from. The numbers
       count every `rdf:li` of the list from 0; in a list inside an entry they mean the same field of the old entry that its parent comes from.
  2. **What fits.** The value must be of the kind the property table gives the property (`properties::property`) or the field (`struct_def`); a
     structure that is one, or a list of them, by `occurrence`. `lr:hierarchicalSubject` is a list of texts. Refused, each with a reason:
     another kind; a field the table does not have for that structure; a field twice; a structure that has a field of the kind `Any` somewhere in it
     (image regions, which RawStride does not write); an empty text, list or set of languages, at any depth (removing is its own
     change, and a field that is to go is left out); a structure without fields, unless it is an old one with something unknown left in it; a kept field that is not there; a character XML forbids; a language that is not letters, digits and hyphens, or that is given
     twice in any case; an old entry that does not exist or is given twice, or one given where there is no old list.
  3. **What stands in the file** must have the table's form too, or the change is refused: `rdf:Bag` or `rdf:Seq` with only texts for a list; `rdf:Alt` where every text has a
     language; a structure; a `Bag` or `Seq` of structures. This holds for what gets another value, at every depth. A field that is kept, or removed, may have any form that is not `Unchangeable`. A `Bag` where the table has a `Seq`, or
     the other way, is kept as it is. `Unchangeable` is refused as before, so also a list with qualifiers (Q-E28).
  4. **Unchanged is untouched.** A property that already reads as given keeps its bytes, and so does each field, language and entry of a changed one.
     A list of structures reads as given only when each entry also comes from the old one in the same place, and none goes.
  5. **A list of texts** gets the given texts in the given order. The `rdf:Bag` or `rdf:Seq` stays.
  6. **Languages at the top** (ADR 0007 §8): the languages given get their text, compared without regard to case; every other one stays byte for
     byte, in its place. A new `x-default` is put first, another new language last. An `x-default` that is there but not first keeps its place.
     **Inside a structure** the languages given are all there are to be: one that is not given goes.
  7. **Structures:** the fields given are all of the fields RawStride knows that are to be there. A field of the table that is neither given nor kept is removed.
     A field that RawStride does not know stays byte for byte (Q-E31): one the table does not have for that structure, or one it has without an
     ExifTool name (`et_tag` `None` or empty), since the reading never gives those. The same at every depth.
     - All three forms (`StructureForm`) are kept. A new field is an attribute where the fields are attributes of the structure's own element, else an element last in the
       structure. A field that is not one text cannot be put in the attribute form: refused.
     - A structure that is one text or nothing in the file is not opened into one: refused by point 3.
  8. **Lists of structures:** an entry that comes from an old one is changed as in point 7 and keeps everything unknown in it, also when it gets another
     place in the list. An old entry that no new one comes from goes, with everything in it. An entry without an old one is new. The caller says which is which; the engine never guesses.
  9. **New** lists are `Bag` or `Seq` as `list_kind` and `field_list_kind` say, languages `rdf:Alt`, structures `rdf:parseType="Resource"`. A field's
     prefix is chosen as a property's. Line ends and indentation follow what is there.
  10. **Removing** a property of any of these kinds removes all of it, as T693 point 5; also one whose form in the file is not the table's.
      Still refused: what is `Unchangeable`; image regions (point 2; ExifTool then does it, as today); and, as in T693, a property the table has as one text that is something else in the file.
  11. **The check** (T693 point 7) covers this at every change:
      - the changed places lie in the element of a property that was to be changed, or are places T693 allows for adding and removing; an `Unchangeable` comment, CDATA or text between the elements there is a fault as before;
      - the property reads as exactly what was given, in the same order for a list;
      - every language at the top that was not given is there with the same bytes; a given one that was there keeps its place
        among them, a new `x-default` is first and other new ones are last;
      - every unknown or kept field of each kept structure and entry is there, in that same entry, with the same bytes and the same meaning of its prefixes; and nothing unknown is there that was not before;
      - a kept list is of the same kind, a kept structure in the same form.
      It works from the old file, the new file and the changes, not from what the writing worked out, except the changed places.
  12. **The work follows the size** of the file and of the values given (Q-E15), also with 100,000 keywords or entries and when every entry changes place. No recursion deeper than the file's
      `MAX_LEVELS` or the property table's own structures.
- **Tests to add** (all text made up; new ones beside T693's):
  - written out in full, so that the review can see the bytes: keywords changed; `x-default` changed among other languages, and added; one field of a structure changed, added and removed in each of the
    three forms; a list of places where the first goes, the two others change order, one of them changes and a new one comes, with unknown fields in all; a new sidecar with each kind;
  - every list, languages and structure in every sample, also with other prefixes: set to what it reads as (same bytes), changed, removed and set again, with all other properties as they were;
  - each property of the table except the regions: set with every field filled, in a new sidecar, and read back the same;
  - each refusal of points 2 and 3, also deep in a structure; an `rdf:li` and a field that close themselves; an empty `rdf:Bag`; CRLF, and all encodings;
  - an unknown field: simple, a structure, a list, in another namespace declared on its own element, on the entry, or on the list; next to a removed field and to an added one; in a nested structure;
  - a kept field with a wrong date, and one in another form than the table's, while another field changes; a person, and a contact, with only unknown fields; two places with the same known values and different unknown ones that change place;
  - the check by itself: made-up wrong results, each refused: a keyword lost, doubled or moved; a language lost, moved or changed in case; an unknown field lost, changed, moved to another entry, or with its prefix meaning something
    else; a comment put in; a `Bag` made a `Seq`; a changed place outside the property;
  - with ExifTool, in the ordinary run, as T693's test: for each sample in UTF-8 and a new sidecar, the same change of keywords, title, contact, creator, Location Created, Location Shown and persons here and by ExifTool gives the same values in
    ExifTool, everything else as before. ExifTool's arguments are those RawStride makes today (`write_plan::plan`), so that the values mean the same. Known in advance: ExifTool's own write loses unknown details, one
    space at the start of an argument, and empty lists (T693). What else differs is stated exactly in the test, not left loose. All differences are reported together.
- **Tests that change:** T693's that expect a list, a language or a structure to be refused when it is **removed** (point 10). They are `what_is_not_one_text_is_refused` and `a_new_sidecar_needs_something_to_hold`. Nothing else in them; name each in the log.
- **Not in this task:** how the values are taken from RawStride's plan, and which old entry a new one comes from (task 3); the safe write and the comparison with the plan's reading (task 4); editing qualifiers; image regions; opening files.
- **Rules:** `AGENTS.md` §3, §4 (clean room: not from ExifTool's source), §5 and §7. No new dependency. The branch is `h2/sidecar-write`.
- **Checks while working** (the same exception from `AGENTS.md` §5 as for T692 and T693, owner, 2026-12-23): `cargo fmt --all --check` where it runs, else `rustfmt --check` on the files;
  `cargo test -p rawstride-metadata`; `cargo clippy -p rawstride-metadata --all-targets`. The reviewer runs `check.ps1` on GitHub.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` and `git status` show only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-24 | Open | Written from the chain's list. The owner said yes to the same way of working as T692 and T693: an agent of its own writes the code and the reviewer reviews it. Waits for its cold read |
| 2026-12-24 | In progress | Cold read (a fresh agent): nothing stops the task and nothing needs the owner. Written in: a field can be given as kept, since a value the reading leaves out would otherwise be removed; a person or a place with only unknown details stays; when a list of structures is unchanged; where the table's form is required; image regions are refused also when removed; the order of languages in the check. Not split: one writer and one check |
| 2026-12-24 | Ready for review | New: `sidecar_build/values.rs` (`NewValue`, `NewField`, `FieldValue`, `NewEntry`, and what fits the table), `nested.rs` (writing), `check_values.rs` (the check inside a value, which shares only the table with the writing) and `values_tests.rs` (26 tests). `Action::SetValue` stands beside `Set` and `Remove`. Changed expectations, only for removing: `what_is_not_one_text_is_refused` and `a_new_sidecar_needs_something_to_hold`. Beyond that, T693's helpers in `change_tests.rs` got an arm for the new action where they go through every action (`changed`, `exiftool_arguments`, `exiftool_finds_the_same_after_a_change`), which it does not compile without; what they expect is the same. Some helpers there and in `tests.rs` became visible to the new tests. On Linux: `cargo test -p rawstride-metadata` 679 passed and 67 failed before, 704 and 68 after; the one more is this task's ExifTool test, and ExifTool is not there. Clippy: the same seven warnings as before, in other files; `rustfmt --check` on the files OK. Work measured with 50,000 and 100,000 keywords, languages and places, also when all change place: it follows the size, at most about half a second. 150,000 made-up files with random changes: the check agreed with every result written. Both were temporary and are removed. **Not run:** `check.ps1` and the ExifTool test; what is assumed of ExifTool is said at `compared()`. The total in `docs/test-inventory.md` is computed, the last one plus 26, not a run |
| 2026-12-24 | Ready for review | `check.ps1` on GitHub (run 51530866475, 675e4c2): all OK, 5422 passed, 0 failed, 170 ignored; ExifTool 13.68 found every value as assumed, which `compared()` now says. Two reviews found no input that damages a file, but faults put in showed that the check shared decisions with the writing: which fields are unknown, the kinds of values and lists, and what `x-default` is. **Corrected:** `check_values.rs` now works these out itself from the property table (`Form`, `known_field`, `is_first`), and `check.rs` finds the properties by their addresses. Both also refuse more: a list or a structure set as one text, image regions, and a field or a language given twice. The writing is unchanged. 8 new tests, and `every_property_of_the_table_is_written_and_read` takes the expected form from the table itself; no other test changed. Fifteen faults put in one at a time, in the writing and in the check: each found by a test. On Linux: `cargo test -p rawstride-metadata` 712 passed and 68 failed (704 and 68 before), the same 68, without ExifTool; clippy the same seven warnings in other files; `rustfmt --check` OK. 150,000 made-up files with random changes: the check accepted all 657,767 results written; the time still follows the size (100,000 places that all move: about 0.6 s at most). Both temporary, removed. **Not run:** `check.ps1` after the correction. The total in `docs/test-inventory.md` is computed, the last one plus 8, not a run |
| 2026-12-24 | Done | Reviewed twice, by the reviewer and by a fresh agent that had not taken part (the owner's yes). The reviewer read the code against the points and put in 28 faults one at a time: 22 found by a test, two of no effect, four without a test. The fresh agent judged about 55,000 made-up files with a reader of its own, and gave the check about 650,000 wrong results; no file was damaged. After the correction the reviewer read it and put in nine faults, the four among them: each found by a test. `check.ps1` on GitHub (run 51534887585, a459bf8): all OK, 5430 passed, 0 failed, 170 ignored. Left, in `plans/h2-chain.md`: what task 3 must give as kept, and what is refused and so goes to ExifTool (task 5). Not changed: inside a changed property the check compares what unchanged parts mean, not every byte of them |
