# ADR 0032 H2: the chain

RawStride writes the `.xmp` sidecars of RAW files itself, and ExifTool checks them (ADR 0032 §4, Q-E4,
Q-E11, §5.2). Written by the reviewer, 2026-12-23, the last task's lines first.

**Prepared before its turn (owner, 2026-12-23):** H2 comes after ADR 0028 L7. **The questions Q-E23–Q-E30, the
split and the list below approved by the owner, 2026-12-23.** No task number is given until the task before it
is Done (`reviewing.md` §6 point 5).

**Chain review (2026-12-23, a fresh agent; the reviewer checked in the code the findings about the check, the
values' reading and the structures; nothing was run):** the order of the parts holds. Its findings are written
below as requirements ("Chain review:"). **Q-E31, Q-E32 and the split of tasks 2 and 4, eight tasks in all,
approved by the owner, 2026-12-23.**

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
  made beside L7; both change a line in `lib.rs` and the crate's row in `docs/test-inventory.md`. No hand check.
- **H2b, tasks 3–5:** the engine takes over the sidecar's writing. After L7: both work in the metadata layer's
  writing, and the hand check needs the owner's computer.

## Part H2a: the engine

1. **Reading a sidecar's build** (T692, done 2026-12-23; `rawstride-metadata`, the module `sidecar_build`). From the file's bytes: where each
   property stands, or why the file is not one RawStride changes itself.
   - A property is found in every form XMP allows: as an element or as an attribute of `rdf:Description`, in
     one of several `rdf:Description`, and by its namespace, not its prefix.
   - UTF-8 with or without a byte order mark, and UTF-16; with or without the `xpacket` lines and `x:xmpmeta`.
   - Chain review, forms read and changed also: `rdf:parseType="Resource"`, a structure written as attributes, a
     nested `rdf:Description`. Refused when they stand in the property to be changed, and left alone elsewhere:
     `rdf:resource`, `rdf:value` and other qualifiers (also on a single value or in a structure, which today's
     reading does not notice), typed nodes, an `xml:lang` inherited from above, and comments, CDATA or
     processing instructions inside the value. Prefixes may be declared on any element above. An `xpacket` that
     ends with `r` (read-only) is refused.
   - Chain review: a table of the namespaces' addresses, the structures' fields included; there is none today.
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

   - The split: **2a** (T693, done 2026-12-24) single values and a new sidecar; **2b** (T694, done 2026-12-24) lists, languages and
     structures; **2c** (T695, done 2026-12-24) a second reading in the check, after an independent review.
   - Chain review, 2b: a structure's fields that RawStride does not know are kept (Q-E31). Today they
     are left out by the reading (`build_struct`, `read.rs`) and lost when the structure is written, for example
     when a position is set on an image that has Location Created.
   - Chain review: what the engine finds is compared with what the plan's reading found, there or not and
     the value. If they differ it refuses, so a property ExifTool knows and the engine does not is never
     written a second time. The caller does this in 4b, on the description the change is made from; the engine gives what it needs.
     It compares the fields of a structure too (T694's cold read): ExifTool's names of them have no namespace, so another program's `City` may be read as RawStride's.
   - From T692: ExifTool finds no values in a file that starts directly with `x:xmpmeta` and is in UTF-16 or has
     other prefixes for `x` and `rdf`, though the engine does. The comparison above refuses it.
   - Chain review: the result is checked at every write, not only in tests: every byte outside the changed places is
     the same, and task 1's reading finds exactly the value meant, once, with the other languages kept.

   Protects the files: only what the user changed is changed.

## Part H2b: the writing

3. **The split (owner, 2026-12-25):** **3a** (T706, done 2026-12-25) everything but structures; **3b** structures that get a value (Q-E33, decided by the owner 2026-12-30). Until 3b
   is done such a write goes to ExifTool. 3b must be done before H9. It is three tasks, 3b1 to 3b3 (owner, 2026-12-30). What T706's cold read found for it is in its own section below.
   **What to write, in RawStride's own form** (`write_plan.rs`, `capture_time.rs`, `edit.rs`). Each plan for a sidecar
   also holds its XMP changes as values, beside ExifTool's arguments. Nothing uses them yet.
   - Test: for every property and every kind of write, the values and the arguments say the same thing. A new
     argument without a value fails the test.
   - Chain review, outside the property table and so named here: `lr:hierarchicalSubject`, `xmp:RatingPercent`,
     `tiff:Orientation`, the four `exif:GPS…` of a position, `exif:DateTimeOriginal`, `exif:DateTimeDigitized` and
     `xmp:CreateDate`. A position is written in degrees and minutes with N, S, E or W, an altitude as a
     fraction, also inside a location; a PLUS code with its prefix. The value is taken before it is
     escaped for ExifTool.
   - From T694: each entry in a list of places or persons says which old entry it comes from, so that the details RawStride
     does not know follow the right one. RawStride's own values have no such number today. This task decides how it is found, and says
     what happens when it cannot be told.
     Every field that the reading could not understand, or that was not edited, is given as kept (T694's cold read): else a wrong date in an
     artwork goes when its title is changed. This also holds for a known field that is empty in the file, such as
     `CiAdrExtadr=""`.
   - Dates, numbers, `True`/`False` and the vocabulary codes are written in XMP's form, not in the form
     ExifTool shows (ADR 0032 §4, "ExifTool's value forms").
   From T706: an edit that sets a position also sets Location Created, a structure, so it cannot be given until 3b.
   From Q-E33: the write reports what was kept in a changed entry, by name and value, and the lists left as they were; 4c shows it, once
   for the whole write, with a list of the images when they are many. When ExifTool makes the write instead (Q-E24), nothing is said to be kept, and a property with a detail RawStride does not know is left (Q-E40).
   The owner's own sidecars are counted by a script that only reads: how many hold unknown details in a place, a person
   or an artwork, and what they are called. If it is common, Q-E33's question is taken up again. It was to be done before 3b; the owner let it wait (2026-12-30).
4. **From T706, 4b:** a plan gives the removal of image regions, which the engine refuses (`NotWritten`); ExifTool then makes the write.
   **RawStride writes the copy** (`safe_write.rs`: the inner seam, a writer and a verifier; `settings.rs`).
   - The split: **4a** the comparison before the replace, for ExifTool's writing too; it
     needs no engine and closes a gap that is there today, so it comes first of what is left, before
     ADR 0030 K10e (owner, 2026-12-26). It is three tasks (owner, 2026-12-29): **T709** a rating key writes only its own half
     (Q-E34; done 2026-12-29); **T708** the comparison, the new start and the kept backup (Q-E35–Q-E37; done
     2026-12-29); **T710** the shell reads the values again after a collision (Q-E38, Q-E39; done 2026-12-29). After them **T711** (owner, 2026-12-29; done 2026-12-29): the metadata window writes only what was added to
     and removed from a list. **4b** the writer, its checks, the fallback and the switch. **4c** the line the user sees.
   - Chain review, 4a: the safe write gets a finished plan, so the comparison and the new start cannot be made there
     alone. The sidecar's bytes, or that there is none, are taken **before** the values are read, in each of
     the five writes; the plan and the engine build on those bytes; a new start does the whole write again.
     The import's own pool can meet the metadata worker's on one sidecar, so it holds there too. Afterwards the
     image's values are read again, so that the other program's new values are shown.
   - Chain review, 4a: the backup is the file that was really replaced. It is compared too before it is
     deleted; if it is another than the one the copy was made from, it is kept and the user is told (Q-E32).
   - Chain review, 4b: today's check (`verify_copy`) never compares the values of what the plan changes; it only
     sees to it that nothing else changed. A wrong or missing value would pass. So 2's check runs at every
     write, and ExifTool's reading of the changed values in the copy must equal the plan's.
   - From T692, 4b: reading a made-up file of 63 MB took up to 2.7 s and 1.3 GB (the agent's measurement on Linux),
     and changing one 2.4 GB (the independent review, 2026-12-24). Memory that runs out ends the program.
     Decide whether the write needs a lower limit than 64 MB; a larger sidecar goes to ExifTool as today.
   - From T693, 4b: ExifTool reads white space at the ends, tabs and line breaks from our files exactly as written. Its own
     write, given as an argument, loses one space at the start of a text, and an empty list elsewhere in the file
     (seen in the darktable sample). So the two ways of writing can differ there.
   - Chain review, 4b: only a refusal is followed by ExifTool's writing. A full disk, a lock or an ExifTool that has
     stopped fails as today. The second attempt has a name and a journal entry of its own.
   - Chain review, 4c: ratings and rotations send no report to the shell today, and the metadata window, the
     capture time, the batch and the import each have texts of their own. The golden answers print the whole
     report, so they change here, and only here.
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
     reading and the replace, once and twice; a wrong value from the engine is refused; four writes at once; the upper-case `.XMP` keeps its name.
5. **Both writers compared, on real sidecars** (T732, done 2027-01-02: the tests, with Q-E33's count of the owner's sidecars in them; the owner runs them on the real files after it). The golden tests run with both writers and expect the same
   answers. An ignored test takes the sidecars in `PW_TESTDATA`: it reads them, writes only to copies in a
   temporary folder, and lists where the two writers differ (Q-E29).
   From T692: it also counts the sidecars the engine refuses, by reason. Some sound but unusual frames are refused, for
   example one `xpacket` line without the other or an outermost `x:xapmeta`; how common they are matters for H9.
   From T694: so are, when that property is changed, an empty `<dc:subject/>`, a `dc:title` that is plain text, a list of
   places with an empty `<rdf:li/>` (`OtherForm`), and a structure written as attributes that is to get a list or a
   text in languages (`AttributeField`). ExifTool writes those.
   From the review of T692: also count files with one `rdf:about` that is empty and one that is not (`DifferentAbout`), and files
   with the address `http://purl.org/dc/1.1/`, which is not known as `dc`, so a second property would be added beside the old one.

   From T731: RawStride writes the sidecars in every build from T731 on, so the owner's builds are run on copies, or with
   `sidecar_writer = exiftool`, until this part is done. Times of writes to RAW files measured before T731 (such as those of
   `timing_of_apply_to_marked_in_folder_and_catalog_tabs`) are of ExifTool's writing.

   From T732, for the owner's run: a place with nothing but unknown details, which is not itself changed, is kept by RawStride
   and lost by ExifTool. It is not in the note, so the comparison lists it as a difference; it is no fault. After a refusal,
   ExifTool as the chosen writer changes a place that is otherwise left (Q-E40): such lines are marked. The count does not show
   sidecars between the writer's limit (8 MB) and the engine's (64 MB); the comparison shows those it takes, as refused.

   **The independent code review** (2027-01-02, T724 to T732 at e361e30, by an agent that had not written the code, with the
   owner's yes): no way found to lose or half-write a sidecar, overwrite another program's change, write a RAW file or write
   twice after a failure. One fault: a clear that finds nothing in the sidecar ends as saved though the value is still there;
   and a smaller one with the same cause, a second rating beside `xmp:rating`. Both are in **T733**, which comes before a
   release. Not read by it: `takeover_tests.rs`, `meanwhile_tests.rs` and the tests of the settling, the changes and the engine.

   Then the owner's hand
   check on copies: a rating, a label, a rotation, a title and keywords, a corrected capture time and a
   template on RAW files whose sidecars come from DxO PhotoLab and from Photo Mechanic, then read again in those
   programs; a RAW file without a sidecar; and one `latency.ps1` run.

## For task 3b: what T706's cold read found

The reviewer has opened the code behind 1, 2, 4 and 5. Points 2 and 6 were written anew 2026-12-30, after the owner's answer to Q-E33.

1. **The values as read from the file are not kept** where the plan is made: `Metadata::set` replaces them, and what is shown can come from
   the camera's XMP, the GPS tags or Exif instead of the sidecar. The reading must keep, for each structure and list of structures, the value of the
   **sidecar only**, before the reconciliation, with its empty and unreadable fields for each entry. A property the sidecar lacks has no old entries.
   It is kept in `Metadata`, not in `FileState`. Files: also `read.rs`, `reconcile.rs`, `value.rs`.
2. **Which old entry a new one comes from** (Q-E33). It is never guessed from texts that are alike.
   (a) The metadata window knows it: each entry of the form carries the number of the entry it was read from, and one made with Add, a copy or a paste
   has none. Today only the values are given to the write (`list_values`, `editor.rs`, which also drops empty entries), and the form may lack a first
   entry with only a position (`omit_position_only_entry`), so the number must follow the entry through both. The image's position is put in the first
   place of the new list (`apply_locations`, `edit.rs`), but no unknown detail goes with it. So a place removed and another added in the same edit do
   not share details. An edit of one field, such as a template's City, changes the entry that is there, which keeps its details.
   (b) The number is used only when the old entry in the file is still the one that was read; else (c).
   (c) Where a whole list is replaced (the window's other images, a template): an old and a new entry with the same content are paired when each is there
   only once. If an old entry that holds unknown details has no such pair, the list is left as it is on that image, and the image is named in the notice.
   Clearing the whole property removes everything in it. The same rule in the nested lists of a paired entry.
   (d) A single structure (Creator's Contact Info) always keeps what is unknown in it. It has no Add and Remove, so its details go only when its fields
   are emptied and saved, and the notice says that.
   An entry whose texts are all emptied counts as removed (owner, 2026-12-30).
3. **An old entry with only unknown fields** is read as empty and dropped by the editor. It is not one the user removed: it is given with its `from` and no fields, before the entry
   that followed it. It goes when the whole property is cleared.
4. **A field that was not edited is given as kept**, at every depth (the chain asks for it; Q-E27): else untouched coordinates are rewritten.
5. **Empty fields:** an empty text is read; an empty date goes without a trace; an unreadable date is recorded without the entry's number; an empty number or list has the whole property
   refused. The entry's number is kept beside the notice, whose path stays. A refused property cannot be given, except when it is removed.
6. **An unreadable date in an entry whose text is changed** stays, as the chain's list says, and is named in the notice (Q-E33).
7. **Dates and coordinates in a structure** as T706 point 3. A Location's coordinate may have an exponent. The Licensor's two telephone types also get the PLUS prefix.
8. **Tests:** with ExifTool also an existing sidecar with an entry of only unknown fields before a known one. For 4b: the number and the values of the old entries are compared
   with the engine's before `from` is used.

### 3b in three tasks (owner, 2026-12-30, after T724's cold read)

- **3b1** (T724, done 2026-12-30): the reading keeps the sidecar's own structures, an edit can carry where its entries come from, and the plan gives structures as values.
- **3b2** (T725, done 2026-12-30): which old entry is used, settled against the sidecar's bytes by a function without files that 4b will call, and the report for 4c. In the metadata crate, in a module of its own.
- **3b3** (T726, done 2026-12-31): the metadata window gives the numbers, for the window's own image only. The other marked images follow the pairing in point 2 (c).

What 3b2 must hold, from the cold read. Where it says more than point 2 above, this counts:

1. **Numbers and removals are used only when the whole list in the file is the one that was read:** as many entries, in the same order, each with the same known content and the same unknown details. Else the whole list is
   left as it is and named in the report (owner, 2026-12-30). Values are compared as read and not as text: `55,42.5N` is `55.7083333333333` with a stated tolerance, and `125/10` is `12.5`.
2. **A known field that could not be read counts as an unknown detail** in every rule: a list whose old entry has one, and no pair, is left as it is.
3. **The engine removes every known field that is not given.** So its own fields in each old entry are compared with the reading. A field that only the file has, or has twice under two namespaces' names, makes the list be left as it is.
4. **A position is never half saved.** When the list of places is left as it is but the edit sets or removes the image's position, only the position in the file's first entry is changed. The position always goes in the
   file's first entry, since that is the only one the reading looks in (`location_position`, `reconcile.rs`), also when that entry has only unknown details.
5. **Three outcomes for a property:** changes for the engine, left as it is, or cannot be given (the engine calls it unchangeable, or an entry has another form than the table's), and then ExifTool makes the whole write.
6. **The report** gives a detail that is a list or a structure in a readable form too, not only one text.
7. **Tests:** an entry added, removed or moved by another program since the reading, also among entries that look alike; a wrong date in an entry without a pair; a field with a known name in another namespace; a position together with a
   list that is left; and over many made-up lists, every old field is kept, changed or removed by the edit, or in the report, and never in another entry.

Changed by T725's cold read: point 1 compares the window's reading with the write's own, both ExifTool's, exactly; points 3 and 4 as T725 has them. For **4b**: the function gets the write's own reading; when ExifTool is to make the write, the
properties that were to be left are put back as they were read (`Metadata::restore`), the position too, and the write is planned anew.

From T728's build (`write_planned`, `WriteNote`):

- **4c, turning it on:** `Settings::edit_options()` always gives ExifTool; it is to give RawStride unless `exiftool_writes_sidecars` is set. Three tests in `settings.rs` pin today's answer and change with it.
- **4c, the note** (done in T730: every answer carries it, and `WriteNote::to_tell` decides what is told): the worker and both of the import's writes take it and drop it; the worker's events have no field for it. It can have something to tell although nothing was written (`writer` is then `None`). After ExifTool took over, `kept` is empty and what was left has no texts, only the property. `LeftReason::WouldBeLost` needs a text.
- **Licensor's list type:** `exiftool_reads_the_same_from_the_values_and_the_arguments` failed once of more than twenty runs, because ExifTool's warning that it fixed Licensor's list type was missing. Not explained; to be looked at with that task.
- **The chain's 5:** a refused write is made twice, so it takes longer; how much is measured there.

From T727's build (`sidecar_write.rs`, `write_own_from`):

- **4b2:** only `OwnWriteError::Refused` may lead to a write by ExifTool, never `Failed`. That write leaves out what `Refusal.left` names. It can use the same `Before` and the same values: the comparison before its replace sees a change by another program. Something left over (`left_over`) stops a second attempt.
- **4b2 and 4c:** after `RefusalReason::Copy` the report's `kept` is of a write that was not made. After `Unchanged` there can still be something to tell: all that was asked for may have been left.
- **4b2, known limits then:** of two unknown details with the same name ExifTool gives either one, so `verify_copy` now and then refuses a right copy; the sidecar is untouched and ExifTool makes the write. ExifTool does not see a list's type, and `verify_copy` lets some keys change (`MetadataDate`
  among them), so for those only the engine's own check stands.

From T726's build (the metadata window's numbers):

- **4b:** after a paste, a loaded template or a chosen conflict value over old rows nothing is said of where the entries come from. If an old entry holds an unknown detail, the list is then left as it is (`NoPair`), so the paste is not saved in that list. The same when the user
  pastes and then removes every row.
- **4c:** the notice must say plainly that the pasted places, persons or artworks were not saved, for which image, and what to do: remove the old ones first, then paste.

From T725's build (`sidecar_settle.rs`, `settle`):

- **3b3:** until the window sends numbers, a changed entry with an unknown detail has no pair, so its list is left as it is. So 3b3 comes before 4b.
- **4b:** the engine makes the changes once as a trial inside `settle`; 4b takes those bytes or makes them again. When ExifTool is to make the write, the properties in `left` are put back, and the position when `is_position_left` says so.
- **4b:** clearing a property that shows nothing (only unknown details, or a list the reading refused) is no change, as today, so what is hidden stays. It is said nowhere.
- **4b, known limits then:** a field that is an empty list inside a place, a person or an artwork is not in ExifTool's answer, so the list is left as it is (`OtherFields`). Of two unknown details with the same name ExifTool gives either one, so
  another program's change of such a detail may not be noticed; what the file has is kept.
- **4c:** an entry that shows no text has no name in the report. The report also names the positions of later places, which a change of the places' texts takes away today.

From T724's build:

- **3b2:** an edit without numbers, or with numbers that cannot be right, gives every field as new, also those nobody edited. 3b2 must pair the entries, and compare their fields with the old ones, before the values are used.
- **3b2:** a place that is removed and added again with the same texts is no change today, so nothing is written and the old details stay. That is said in the task, or changed.
- **3b2:** a position can now stand after a first place with only unknown details; point 4 above settles it. The engine refuses an old entry with nothing at all in it, so ExifTool makes that write.
- **3b3:** the window sends `Edit::Numbered`, and `BatchEdits::lists` (`editor.rs`) must then count it.
- **4b:** the property table has Licensor as an unordered list, and the engine writes it so. ExifTool then warns that it fixed the list type when it writes that file, a warning the safe write refuses. Which type is right is
  looked up in the PLUS specification, and tested with a file the engine wrote and ExifTool then changes.
- **4b:** ExifTool leaves out the Identifier of a Product in the Image, with a warning that it is not a list; the safe write refuses that warning too, so such an edit is probably not saved today (not tried in RawStride). The new
  values hold it. For a JPEG, TIFF or DNG it stays until H6 and H7.

Today's fault, seen by the cold read with ExifTool: when a template sets City and a later place has only unknown details, an empty entry is left in its place, and RawStride then cannot read the list. It goes with 4b.

### 4b and 4c in three tasks (owner, 2026-12-31)

- **4b1** (T727, done 2026-12-31): RawStride writes the copy and it is checked; nothing uses it.
- **4b2** (T728, done 2026-12-31): what follows a refusal (ExifTool writes, with the lists that were to be left put back), the line in `settings.txt` (Q-E26), and all five writes and the import. Still off.
- **Licensor's list type** (T729, done 2026-12-31), a small task before 4c: the property table said `Bag`, PLUS specifies `Seq`. Only the engine uses it (`values.rs`, `check_values.rs`). ExifTool warns, and the safe write refuses, when Licensor itself is set or cleared in a file with a `Bag`; other changes give no
  warning (T727's cold read). It departs from the note at `list_kind` and from ADR 0007 §3 (types follow IPTC), so both get a line. The PLUS page is opened first: so far its type is known from a web search only.
- **4c**, two tasks (owner, 2026-12-31): the notices (T730, done 2026-12-31), and then it is turned on (T731, done 2026-12-31). It is not turned on before them: else a list that was left would not be told.

## Edge cases gone through (`reviewing.md` §6)

| Case | Where |
|---|---|
| One image and a batch | Each sidecar is its own safe write, as today; task 4's line once per batch |
| The import with a template | The same way in (`apply_template_file_safely`); task 4 |
| No sidecar, and nothing to save | No sidecar is made, as today (`edit.rs`) |
| A write that fails halfway | The journal, as today; tests in task 4 |
| The file changes or disappears meanwhile | Q-E25 and Q-E32, task 4a |
| A sidecar shared by two images (`A001.CR2`, `A001.ARW`) | As today (`known-limits.md`); Q-E25 now notices it |
| What the user sees when it goes wrong | Q-E24's line, or today's failed write with its reason |

## Not in H2

Reading in Rust (H3), the template files (H3b), embedded metadata (H6, H7), the check without ExifTool (H8),
and lists with qualifiers (Q-E28).
