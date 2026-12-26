# T706. H2: what to write, in RawStride's own form: single values, lists and languages — Done

- **Why:** ADR 0032 H2, Q-E24, Q-E27; task 3a of `plans/h2-chain.md`. A write plan holds only ExifTool's arguments, as text. RawStride's own writer
  (T692–T695) needs the property and its value. After this task the plan for a sidecar has both, for everything but structures (places, persons, artworks
  and the like), which are task 3b.
- **The user notices:** nothing. Nothing uses the values yet; ExifTool writes as before.
- **What must never happen:** the values say something else than the arguments, or lack one of them, without the plan saying so; ExifTool's arguments change.
- **Crates:** `rawstride-metadata`. **Files:** `write_plan.rs`; a new module for the values with its own tests; `edit.rs`; `capture_time.rs`; `safe_write.rs`, `verify.rs`
  and the tests in `tests/` only where a `WritePlan` is built by hand and does not compile without it; `sidecar_build.rs` and its modules only for visibility; `lib.rs` (a line);
  `docs/architecture.md` and `docs/test-inventory.md` (the crate's row).
- **What:**
  1. **`WritePlan` also holds the sidecar's changes**, one of: **not for a sidecar** (the default, so that a plan made by hand never reaches the engine; also every plan for a JPEG, TIFF or
     DNG); **the changes**, each a property as the property table names it and what is to be done, in the engine's own types (a text, a list, languages, or removed), none for a RAW file without changes; or
     **cannot be given**, with each property and the reason. One that cannot be given means that the engine is not to be used for the whole write (Q-E24).
     The arguments, options and notices are the same as before, byte for byte.
  2. **Made at the same place as the argument**, from the same value, by all three makers: `write_plan::plan`, `write_orientation_safely` and `write_capture_time_safely`. No argument is read back into a value.
     Rotation and capture time make their plans in functions without ExifTool, so that they can be tested; the capture time says itself which kind of file it is. With a Date Created it gives the changes of both.
     `template_file.rs` is not changed: it calls `plan` for a RAW file and gets the values of its own arguments; `AddTo` is outside the plan (H3b).
  3. **The values are taken before anything is escaped** for ExifTool, in XMP's form:
     - a date as `IptcDate::to_xmp` gives it; the capture time's three from the dates, not from an argument's text;
     - a PLUS code with `PLUS_PREFIX`, once, whether the value has it or not, only for the four properties named in `vocabulary.rs` (Model Release Status, Property Release Status, Minor Model Age Disclosure, Data Mining);
       no other address gets a prefix; `True` and `False` as text; a number as its text;
     - a text in languages gives only the one `xmp_args` writes, with its language; the others are not named, and so stay;
     - a position as `exif:GPSLatitude` and `exif:GPSLongitude` in the XMP specification's form degrees, comma, minutes with decimals, and N, S, E or W. Exact decimal arithmetic on the text, no floats:
       no digit is lost. Everything `validate_position_number` accepts is read, also `-0`, `+5`, `.5` and `5.`; zero is N or E. The altitude is a whole number over a power of ten, both at
       most 4,294,967,295, with the most decimals that fit, and `exif:GPSAltitudeRef` 0 or 1. A position without an altitude removes both altitude properties, and a removed position all four.
  4. **Outside the property table:** `lr:hierarchicalSubject` with the keywords, `xmp:RatingPercent`, `tiff:Orientation`, the four `exif:GPS…`, and `exif:DateTimeOriginal`, `exif:DateTimeDigitized` and `xmp:CreateDate`.
  5. **Structures:** a structure or a list of structures that gets a value cannot be given yet (task 3b). One that is removed is given as removed.
  6. **Cannot be given** also: an empty item in a list; an empty text; a coordinate outside its range or that cannot be read; a value that is not of the table's kind. Forbidden characters and wrong
     languages are left to the engine, which refuses them.
- **Edge cases:** no change; everything cleared; a value with a line break, `|`, `[`, `\` or a space first; an altitude of 0, below the sea, and with many decimals; latitude 0 and 90, longitude
  180; minutes of 59.99999999999999; a PLUS code that already has the prefix; a rejected and a removed rating.
- **Tests to add:**
  - for every property of the table and every kind of write (rating, label, rotation, capture time, edits, position, template), set and removed: the arguments and the values name the same properties and say the
    same. The test goes through the arguments, so a new argument without a value fails it. Its reading of the arguments is in the test only;
  - beside it the expected values written out in full, for each point of 3 and 4 and each edge case, so that a fault in both is seen;
  - the arguments of each kind of write are what they were (the existing tests, unchanged);
  - every plan that can be given is accepted by the engine's new sidecar, and read back the same;
  - with ExifTool, in the ordinary run: for each kind of write, the engine's new sidecar from the values and ExifTool's from the arguments read the same. Positions are compared as numbers with a stated tolerance; what else differs is stated exactly. All differences are reported together;
  - a JPEG's plan, a default plan, and a RAW plan without changes; each reason of 5 and 6.
- **Tests that change:** none in what they expect. Those that build a `WritePlan` field by field get the new one.
- **Not in this task:** structures with a value (3b); using the values (4b); comparing the sidecar before the replace (4a); embedded metadata (H6, H7).
- **Rules:** `AGENTS.md` §3, §4 (clean room: nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/changes-as-values`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-25 | Blocked | Written by the reviewer from the chain's list and the code. Waits for the owner's answer to Q-E33 and for its cold read |
| 2026-12-25 | Blocked | The owner approved Q-E33 as proposed, and two agents: one for the cold read and one that builds. Waits for the cold read |
| 2026-12-25 | Blocked | Cold read (a fresh agent): not ready to build; its findings are above. The split waits for the owner's yes |
| 2026-12-25 | Open | The owner: build the simple part now. Places, persons and other structures wait (task 3b in the chain, with the cold read's findings about them), since the owner wants to understand that question better first. What is rewritten with the cold read's corrections |
| 2026-12-25 | Ready for review | New `sidecar_changes.rs` (`SidecarChanges`, `SidecarChange`, `NotGiven`) and its tests; `WritePlan` has the field `sidecar`. Every XMP argument is made by `WritePlan::write_xmp` from an `XmpWrite`, and the value from the same one. Beyond point 6, what ExifTool changes or refuses cannot be given either: Copyrighted other than `True` and `False`, a number with a space at an end, a Model Age that is not a whole number. **Checked on Linux only:** `cargo test -p rawstride-metadata` with ExifTool 13.64: in the crate's own tests 761 passed and 5 failed before, 779 and the same 5 after (worker tests of moves), the test programs all passed; the 18 new ones passed, the ExifTool test among them. Type check with clippy for Windows: no warning in the code. 44 faults put in one at a time in a copy, each found by a test. ExifTool's own write differs in two things: it takes away one space at the start of a text, and a PLUS code given with its prefix gets it twice. The engine refuses to remove image regions, though the plan gives it. **Not run:** `check.ps1`, ExifTool 13.68, the tests that are only for Windows. The total in `docs/test-inventory.md` is the last one plus 18, not a run |
| 2026-12-25 | Done | Review: approved. The production code read against points 1 to 6; the agent's three further reasons why a value cannot be given are right, since ExifTool changes or refuses those values. An independent code review (94db896..32b5c74) found nothing. `check.ps1` on GitHub (Windows, ExifTool 13.68, run 51843352483) all OK: 5818 passed, 0 failed, 173 ignored, the comparison with ExifTool among them.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 32b5c74232b590642ad64f3d512f0a34691c0c02<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Left, in `plans/h2-chain.md`: a set position always sets Location Created too, so it waits for 3b; the engine refuses to remove image regions, so 4b leaves that to ExifTool |
| 2026-12-26 | Done | Merged into `feature/gui-workspace`. The first `check.ps1` there failed in `exiftool_reads_the_same_from_the_values_and_the_arguments`: its temporary folder had the same name, `values`, as that of a test in `sidecar_build/tests.rs`, and the one that ended first removed it for the other. The folder has a name of its own now; what the test checks is unchanged |
