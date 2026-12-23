# T692. H2: reading how a sidecar is built — Done

- **Why:** ADR 0032 H2, Q-E4, Q-E15, Q-E23, Q-E27; task 1 of `plans/h2-chain.md`. RawStride is to change a `.xmp`
  sidecar itself without touching the rest of it, so it must first know where each value stands.
- **The user notices:** nothing. No other code uses the module yet, and it opens no file.
- **What must never happen:** a value taken for another; a file that is damaged or not understood reported
  as understood; a crash or an endless loop on any bytes.
- **Crates:** `rawstride-metadata`. **Files:** a new module and its tests in `crates/rawstride-metadata/src/`;
  `src/lib.rs` (the module's line); `crates/rawstride-metadata/Cargo.toml` (`quick-xml` from the workspace) and
  `Cargo.lock`; `docs/architecture.md` (the crate's row); `docs/test-inventory.md`.
- **What:**
  1. **From bytes to a description:** the whole file's bytes in; out comes either where every top-level
     property stands, or the reason why RawStride does not change this file itself. The description is
     enough for the next task to replace, add or remove one property and leave every other byte as it is: the
     place of the property, of its value, of its whole element or attribute, and of the `rdf:Description` a new
     property can be added to, with the prefixes known there. The module is public (nothing else uses it yet).
     The places are in the file's text, decoded; the text encoded again, with its byte order mark, is the file
     byte for byte. The module finds the places of attributes itself, as `gpx.rs` reads its start tags, since
     `quick-xml` is not known to give them.
  2. **A property is known by its namespace's address and its name,** never by its prefix. A table gives the
     address for each prefix the property table uses (`Iptc4xmpCore`, `Iptc4xmpExt`, `dc`, `exif`, `photoshop`,
     `plus`, `xmp`, `xmpRights`) and for `tiff` and `lr`, checked against the specifications named in
     `docs/references.md` and against what ExifTool writes.
  3. **Encoding:** UTF-8 with or without a byte order mark; UTF-16 in both byte orders with one. An XML
     declaration that says something else is refused, and so is a wrong byte sequence.
  4. **The frame:** with or without the `xpacket` lines, the padding before the last one, and `x:xmpmeta`. Exactly
     one `rdf:RDF`, holding one or several `rdf:Description`, or none.
  5. **Forms read:** a property as an element or as an attribute of `rdf:Description`; text; `rdf:Bag`,
     `rdf:Seq` and `rdf:Alt` with their items and languages; a structure as a nested `rdf:Description`, with
     `rdf:parseType="Resource"`, or as attributes. Entities of XML itself and numeric ones are read as their character,
     and line ends and white space in attributes as XML says. A language is allowed on the items of `rdf:Alt` only.
  6. **A property that cannot be changed** is given with its reason, and does not stop the others: every form
     that point 5 does not name. Among them one that holds, at any depth, `rdf:resource`, `rdf:value` or another qualifier, a
     typed node, a language on the property itself, on an item of `rdf:Bag` or `rdf:Seq`, or inherited from above, a
     comment, CDATA or processing instruction; `rdf:datatype`, `rdf:ID`, `rdf:nodeID` or another `rdf:parseType`; a
     field twice in a structure; text beside elements; or two lists.
  7. **The whole file is refused,** each with a reason of its own: not well-formed, also what `quick-xml` does not
     report by itself (elements open at the end, a second root, text outside the root, a repeated attribute, also
     by two prefixes for the same address, an undeclared prefix, a character XML forbids); a document type; an
     entity that is not XML's own; no or several `rdf:RDF`; text or anything but
     `rdf:Description` directly in it; an `about` without a prefix; `rdf:about` of two different things (none and an empty
     one are the same thing); the same property twice at the top, also once as an attribute and once as an
     element, or in two `rdf:Description`; an `xpacket` that ends with `r`; more than 64,000,000 bytes; more than 200
     levels, the outermost element being the first; more than 10,000 attributes and namespaces on one element. The
     size is checked first and the levels as they are read, before memory is taken for them.
- **Tests to add** (all text made up, no real sidecar):
  - the golden `raw.xmp`; one sidecar in the style of each of Lightroom, DxO PhotoLab, Photo Mechanic and darktable;
    every form of point 5, each also with another prefix than the usual;
  - for every place given: the bytes there are the ones meant, and the parts put together again are the
    file, byte for byte; also in UTF-16 and with characters outside ASCII before the property;
  - every reason of points 6 and 7, the limits exactly and one above;
  - the golden sidecar cut off at every byte, and with each byte changed to a few others: never a panic, and a
    cut inside `x:xmpmeta` is always refused;
  - with ExifTool, in the ordinary run: for the readable properties of these files, ExifTool reads the same
    values: exactly for texts, lists and languages, and for dates, positions and fractions after both are brought to one
    form in the test. Without ExifTool the test fails and says so (`docs/TESTING.md` §4.5); it runs on GitHub.
- **Not in this task:** changing anything (the next tasks); reading for the program (H3); opening files.
- **Rules:** `AGENTS.md` §3, §4 (clean room: from the XMP specification and RawStride's own files, not from ExifTool's
  source), §5 and §7. The dependency is approved for this crate (Q-E23), no other. No existing test is
  changed. The branch is `h2/sidecar-write`.
- **Checks while working** (an exception from `AGENTS.md` §5 for this task, owner, 2026-12-23, since the whole
  workspace does not build on Linux): `cargo fmt --all --check`, `cargo test -p rawstride-metadata` and
  `cargo clippy -p rawstride-metadata --all-targets`. The reviewer runs `check.ps1` on GitHub.
- **Done when:** `.\tools\check.ps1` is all OK (run on GitHub), and `git diff --stat` and `git status` show only
  the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Written from the chain's list and its chain review. Numbered from T692: T690 and T691 are on branches of their own, and L7's branch takes the numbers from T677. Waits for its cold read, and for the owner: an agent of its own that writes the code, `rawstride-metadata` checked on its own on Linux (`AGENTS.md` §5), and `check.ps1` on GitHub on this branch |
| 2026-12-23 | Blocked | Cold read (a fresh agent): nothing stops the task and no namespace is missing. Written in: every form not named is unchangeable, with those that were missing; a language on an ordinary list makes it unchangeable, as today; what counts as twice and as the same `rdf:about`; what a place is; the limits exactly; how ExifTool's values are compared. Not split: the strict reading and its meaning are one result, and only together can a test show it. The owner's three answers above are still waited for |
| 2026-12-23 | In progress | The owner said yes to all three: an agent of its own writes the code and the reviewer reviews it, the crate is checked on its own on Linux, and `check.ps1` runs on GitHub on this branch |
| 2026-12-23 | Ready for review | Made: the public module `sidecar_build` (`SidecarBuild::read`, the places, `Refusal` and `XmlFault` for the whole file, `Unchangeable` for one property, the ten namespaces' addresses) with 19 tests. `quick-xml` only cuts the text into pieces; names, attributes, references, namespaces and the frame are checked here. Interpreted: a frame that point 7 does not name (one `xpacket` line of the two, or one inside the outermost element, another outermost element than `x:xmpmeta`, text in `rdf:Description`, `rdf:ID` on it) refuses the whole file (`UnknownFrame`), and so does XML 1.1; a language twice in one `rdf:Alt`, an empty one, or one on an item that is not a text makes the property unchangeable. Run on Linux: `cargo test -p rawstride-metadata --no-fail-fast`, before: 633 passed and 64 failed, after: 650 passed and 66 failed; the 64 are the same tests, 59 because ExifTool is missing and 5 because moving a file is for Windows only. **The two new tests with ExifTool have not been run against it** and are the two new failures, with that explanation. `cargo clippy -p rawstride-metadata --all-targets`: no warning in the new files; the 7 dead-code warnings in `fileops.rs` and `worker.rs` were there before (code used on Windows only). `cargo fmt --all --check` cannot run on Linux, before as well as after (the `#[path]` of `jpeg_fixture.rs` in four files); `rustfmt --check` on the new files is OK. `check.ps1` not run. The test inventory's total, 5366, is 5347 + 19, not a run's own |
| 2026-12-23 | Done | Reviewed: the module read against every point; eleven faults put in one at a time, each found by a test. `check.ps1` on GitHub (run 51438728133, 0fa0ab9): all OK, 5366 passed, 0 failed, 170 ignored, no code warnings. Two runs before it failed in `exiftool_reads_the_same_values` only, where the test expected the wrong thing of ExifTool; the module was not changed. ExifTool 13.68 reads the same values in all 24 cases but two, where it finds none: a file that starts directly with `x:xmpmeta` and is in UTF-16 or has other prefixes for all. The addresses are the ones ExifTool writes. Left, in `plans/h2-chain.md`: those files (tasks 2 and 4b), the sound frames that are refused (task 5), and the memory of a very large file (task 4b) |
