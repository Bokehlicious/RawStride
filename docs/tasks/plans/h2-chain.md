# ADR 0032 H2: the chain

RawStride writes the `.xmp` sidecars of RAW files itself, and ExifTool checks them (ADR 0032 §4, Q-E4,
Q-E11, §5.2). Written by the reviewer, 2026-12-23, the last task's lines first.

**Prepared before its turn (owner, 2026-12-23):** H2 comes after ADR 0028 L7. The questions Q-E23–Q-E26 are
decided. **Not decided yet:** Q-E27–Q-E30 and the list below; no task file is written before the owner has
approved them. No chain review yet: it needs the owner's yes (`reviewing.md` §4 and §7 point 2).

**What the user notices:** nothing, when all goes well: ratings, labels, rotations, capture times, metadata
and templates are saved in the sidecar as today. It is not faster (Q-E13): ExifTool still reads the file
before and after. The line of Q-E24 is seen only when ExifTool refused RawStride's copy.

**What must never happen:** a sidecar is lost or half written; something another program wrote in it is
changed or removed; a value is saved other than the one the user gave; a RAW file is written.

Built on (read in the code, 2026-12-23, `feature/gui-workspace` 68aaa88):

- The safe write (`safe_write.rs`): the snapshot by ExifTool, the journal, the copy `.pwtmp-`, the check of the
  copy (`verify_copy`, `verify_new_sidecar`), the replace with a backup, the final check. Only `write_copy` is
  replaced by H2, and only when the target is a sidecar.
- The plan (`write_plan.rs`) holds ExifTool's arguments as text, not the values. `capture_time.rs` and `edit.rs`
  make plans of their own, so there are three places that must also say what to write in a form RawStride can use.
- The golden files (`tests/golden.rs`): `raw.ARW` with `raw.xmp`, and `bare.NEF` without a sidecar.
- The five writes of the seam (rating, orientation, capture time, edits, template) all end in `write_safely`.
- `quick-xml` 0.41.0 does not report all damage by itself (T675's log); the engine checks the rest.

## The parts

- **H2a, tasks 1–2:** the engine, from bytes to bytes. It touches no file and nothing uses it, so it can be
  made beside L7. No hand check.
- **H2b, tasks 3–5:** the engine takes over the sidecar's writing. After L7: both work in the metadata layer's
  writing, and the hand check needs the owner's computer.

## Part H2a: the engine

1. **Reading a sidecar's build** (`rawstride-metadata`, a module of its own). From the file's bytes: where each
   property stands, or why the file is not one RawStride changes itself.
   - A property is found in every form XMP allows: as an element or as an attribute of `rdf:Description`, in
     one of several `rdf:Description`, and by its namespace, not its prefix.
   - UTF-8 with or without a byte order mark, and UTF-16; with or without the `xpacket` lines and `x:xmpmeta`.
   - Refused, with the reason: damaged XML; a DTD or entities of its own; the same property twice; more than one
     `rdf:RDF`; `rdf:about` of two different things; a size or depth above a limit, checked before anything is
     allocated (Q-E15). No panic on any bytes.
   - Tests: the golden sidecar; made-up ones shaped as those of Lightroom, DxO PhotoLab, Photo Mechanic, darktable and
     ExifTool; each of the refusals; a sidecar cut off at every byte.

   Protects the files: what is not understood is refused, never guessed.
2. **Changing it.** From the bytes and the changes: the new bytes.
   - Every byte outside the changed properties is the same as before: unknown properties, comments, line ends,
     order and indentation (Q-E27). A change that changes nothing gives the same bytes.
   - Text, whole lists, structures, and Lang Alt with only `x-default` changed and first (ADR 0007 §8). A list
     whose items have qualifiers is refused, as today (Q-E28).
   - Clearing removes the property, for a Lang Alt every language, and leaves no empty rest of its own.
   - A prefix already used for another namespace is not reused. A value with `<`, `&`, quotes, line breaks or
     characters XML cannot hold is escaped, or refused with the reason.
   - A new sidecar holds only the changes, in UTF-8.
   - Tests: each kind set, changed and cleared in each form of task 1; what was written is read back by task 1;
     ExifTool reads the same values from it as from its own write of the same change (in `check.ps1`, which has
     ExifTool), and its listing of everything else is unchanged.

   Protects the files: only what the user changed is changed.

## Part H2b: the writing

3. **What to write, in RawStride's own form** (`write_plan.rs`, `capture_time.rs`, `edit.rs`). Each plan for a sidecar
   also holds its XMP changes as values, beside ExifTool's arguments. Nothing uses them yet.
   - Test: for every property and every kind of write, the values and the arguments say the same thing. A new
     argument without a value fails the test.
   - Dates, numbers, `True`/`False` and the vocabulary codes are written in XMP's form, not in the form
     ExifTool shows (ADR 0032 §4, "ExifTool's value forms").
4. **RawStride writes the copy** (`safe_write.rs`: the inner seam, a writer and a verifier; `settings.rs`).
   - Only for a sidecar. JPEG, TIFF and DNG are written by ExifTool as today (H6, H7).
   - The journal, the names, the replace, the backup and the final check stay as they are. ExifTool checks the
     copy with the same check as today.
   - A sidecar the engine refuses, or a copy ExifTool refuses, is written by ExifTool instead (Q-E24). The
     refused copy is deleted first, and the second attempt has its own check. The line is shown once per
     batch with the number of images, not once per image.
   - The sidecar's bytes are compared just before the replace (Q-E25), with those the copy was made from. It
     starts over from the reading of the values, so a change by the other program is not overwritten with
     an old value. Also when a sidecar has appeared where there was none. It holds for both writers.
   - The line in `settings.txt` that gives the writing back to ExifTool (Q-E26), read at start.
   - A caught panic in the engine counts as a refusal (Q-E15).
   - Tests: a failure at each step leaves the sidecar as it was; a sidecar changed, removed or added between the
     reading and the replace, once and twice; four writes at once; the upper-case `.XMP` keeps its name.
5. **Both writers compared, on real sidecars.** The golden tests run with both writers and expect the same
   answers. An ignored test takes the sidecars in `PW_TESTDATA`: it reads them, writes only to copies in a
   temporary folder, and lists where the two writers differ (Q-E29).

   Then an independent code review (the safe write is changed), with the owner's yes, and the owner's hand
   check on copies: a rating, a label, a rotation, a title and keywords, a corrected capture time and a
   template on RAW files whose sidecars come from DxO PhotoLab and from Photo Mechanic, then read again in those
   programs; a RAW file without a sidecar; and one `latency.ps1` run.

## Edge cases gone through (`reviewing.md` §6)

| Case | Where |
|---|---|
| One image and a batch | Each sidecar is its own safe write, as today; task 4's line once per batch |
| The import with a template | The same way in (`apply_template_file_safely`); task 4 |
| No sidecar, and nothing to save | No sidecar is made, as today (`edit.rs`) |
| A write that fails halfway | The journal, as today; tests in task 4 |
| The file changes or disappears meanwhile | Q-E25, task 4 |
| A sidecar shared by two images (`A001.CR2`, `A001.ARW`) | As today (`known-limits.md`); Q-E25 now notices it |
| What the user sees when it goes wrong | Q-E24's line, or today's failed write with its reason |

## Not in H2

Reading in Rust (H3), the template files (H3b), embedded metadata (H6, H7), the check without ExifTool (H8),
and lists with qualifiers (Q-E28).
