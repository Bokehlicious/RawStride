# ADR 0023: All camera data in the inspector

- Status: **accepted by the owner (2026-11-17):** every question answered, all proposals approved
  (§3). Nothing is built, installed or added as a dependency by this ADR. Each step in §4 becomes
  its own task, with its own approval and commit. The steps' questions A1-Q1–A3-Q3 were answered
  by the owner on 2026-11-29, all as proposed (§3.1). **Done (2026-11-29):** A1–A3 built
  (T369–T372) and hand-checked by the owner; Serial Number in Info comes with ADR 0020 C1.
- Date: 2026-11-17
- Related:
  - ADR 0017 §2.1 and U2 (the inspector's Info and Metadata sections), U2-Q2 (Info's seven
    values), **amended by this ADR** (§2.5); U7c-Q3 (the histogram's cache rules); T103 (the rules
    for a panel that follows the current image);
  - ADR 0007 (the metadata worker and ExifTool; camera data is never edited, ADR 0017 §2.3.1);
  - ADR 0020 C1 (the body serial number).

## 1. Context

- The inspector's Info shows seven values from `pw_raw::inspect` (U2-Q2). The Metadata section
  shows the XMP and IPTC of the image and its sidecar. Nothing shows the rest of what the camera
  wrote: exposure program, metering, flash, focus, white balance, the camera's own maker notes,
  the colour profile.
- The metadata read with ExifTool (`read.rs`) reads XMP and a fixed list of about ten Exif and
  IPTC tags, without print conversion. No call reads every tag today.

## 2. Decision

### 2.1 Where

- A collapsible section **"All Camera Data"** in the inspector under Metadata, and in the
  preview's right column under Clipping (A-Q1). Collapsed at first; its state is remembered in
  `settings.txt`, apart for the inspector and the preview, as the other sections are.

### 2.2 Reading

- ExifTool reads every tag of the image file: JSON, every tag also when repeated, group 1 names,
  with print conversion so the values are readable (A-Q2). The request runs on the metadata worker.
- Read only while the section is open, by T103's rules for a panel that follows the current image:
  a 200 ms wait, at most one read at a time, old answers discarded (A-Q2).
- **Only the image file's tags**, maker notes, Composite, ICC and File included. The sidecar's XMP
  is already in the Metadata section and is not repeated (A-Q3).
- **Cache** (A-Q11): the last 64 lists in memory, by U7c-Q3's rules: another folder empties it, a
  changed file is read again.
- **Without ExifTool** the section shows the same text as the Metadata section does then (A-Q9).

### 2.3 Groups, names and values

- **Groups** are ExifTool's group 1 names, in a fixed order: File, IFD0 and ExifIFD, the camera's
  maker notes, Composite, then the others (XMP-…, IPTC, ICC_Profile, …). Each group can be
  collapsed (A-Q4).
- **Names and values** are ExifTool's English tag names and readable values as given (for example
  "1/250", "Auto"); the raw number is not shown (A-Q5).
- **Binary data** (previews, thumbnails, raw maker data) is shown as "(binary data, {n} bytes)" and
  never extracted (A-Q6).
- Nothing can be edited; camera data is never edited (A-Q8, ADR 0017 §2.3.1).

### 2.4 Search and copy

- A search box in the section filters on tag name and value, without regard to case (A-Q7).
- **"Copy"** puts the rows shown as text on the Windows clipboard, one tag per line
  (`{group} {name}: {value}`) (A-Q7).

### 2.5 More rows in Info (amends U2-Q2, owner 2026-11-17)

- Info adds **Exposure Compensation** and **Image Size**, from `pw-raw`, which reads both already;
  and the camera's **Serial Number** when ADR 0020 C1 is built. Everything else is in the full list
  (A-Q10). Image Size is `pw-raw`'s sensor size, as ExifTool's Image Size (A3-Q1, §3.1).

## 3. Questions (answered by the owner, 2026-11-17: every proposal approved)

| # | Question | Answer (as proposed) |
|---|---|---|
| A-Q1 | Where | A section "All Camera Data" under Metadata in the inspector and under Clipping in the preview; collapsed at first, remembered |
| A-Q2 | Reading | ExifTool, every tag of the image file with readable values, on the metadata worker, only while the section is open, by T103's rules |
| A-Q3 | What | Only the image file's tags (maker notes, Composite, ICC, File included); the sidecar's XMP stays in Metadata |
| A-Q4 | Groups | ExifTool's group 1 names in a fixed order, each collapsible |
| A-Q5 | Names and values | ExifTool's English names and readable values as given; no raw numbers |
| A-Q6 | Binary data | "(binary data, {n} bytes)", never extracted |
| A-Q7 | Search and copy | A search box over name and value; "Copy" of the rows shown to the clipboard |
| A-Q8 | Editing | None |
| A-Q9 | Without ExifTool | The Metadata section's text |
| A-Q10 | Info | Exposure Compensation and Image Size added; Serial Number after ADR 0020 C1; U2-Q2 amended |
| A-Q11 | Cache | The last 64 lists, by U7c-Q3's rules |
| A-Q12 | Steps | A1–A3 as §4 |
| A-Q13 | Not included | As §5 |

### 3.1 A1–A3's questions (answered by the owner, 2026-11-29, all as proposed)

The details of the steps, with the edge cases of `docs/tasks/README.md` ("Edge cases before the
tasks") where they apply. The section only reads: nothing is written, so a write that fails, a
batch and a value the user typed do not apply; with several images marked, the section and Info
show the current image, as Info does today.

What the files and the code say (reviewer, 2026-11-29, ExifTool 13.64 on the owner's test-data
folder and a code read):

- **The number of tags** with `-j -a -G1`: Sony ILCE-1 ARW 303 (110 of them in the group Sony),
  Panasonic RW2 237, Fujifilm RAF 184, a phone DNG 101, a Sony JPEG 232, a TIFF saved by an image
  editor 307 (with its XMP, IPTC and ICC profile). **Corrected by the reviewer while writing T369
  (2026-11-29):** without the copy number (group family 4) ExifTool's JSON gives a tag repeated
  within one group only once; with `-j -a -G0:1:4` the ILCE-1 ARW has 316 tags (keys such as
  `EXIF:IFD0:Copy1:SubfileType`) and the Sony JPEG 245, so A1-Q3's "none is lost" needs `:4`. One read takes about 40 ms per ARW in a running
  ExifTool (24 ARW files in 1.3 s, 0.36 s of it the program's start).
- **The groups** (group 1): the maker note's groups have makers' own names (Sony with SR2,
  SR2SubIFD and SR2DataIFD1–9; Panasonic; FujiFilm and RAF), which only group 0 (`MakerNotes`)
  marks as maker notes: `-G0:1` gives keys such as `MakerNotes:Sony:FocusMode`. File's tags are
  in two group-1 groups, `System` (file name, folder, size, dates, permissions; the access date
  changes at every read) and `File` (type, MIME type, image size of a JPEG). The group `ExifTool`
  holds ExifTool's version and, for a file it cannot read, its `Error` (a file of random bytes:
  "File format error"; then only the `System` tags besides).
- **The values:** strings, numbers, and **lists** as JSON arrays (the TIFF's
  `XMP-xmpMM:HistoryAction`); values up to about 400 characters (Fujifilm's lens correction
  parameters, an ICC profile's copyright). Binary data is given as `(Binary data 578292 bytes,
  use -b option to extract)`. No tag was repeated within one group in these files.
- **The sizes for Info:** `pw-raw`'s width and height are the sensor image's, with its borders
  (ILCE-1 8672 × 5784, the same as ExifTool's Composite `ImageSize`), in the sensor's orientation.
  Exif's own `ExifImageWidth`/`Height` give the embedded JPEG's size in RW2 (1920 × 1440) and RAF
  (4416 × 2944) and are missing in DNG. Exposure compensation is 0 in every one of the owner's ARW
  and RW2 files.

| # | Question | Answer (as proposed) |
|---|---|---|
| A1-Q1 | What is read | Every tag ExifTool knows in the image file: `-j -a -G0:1`, print conversion (no `-n`), no unknown tags (`-u`), no binary data extracted (`-b`). `SourceFile` and the group `ExifTool` (its version) are dropped; `System` is kept as part of File. **Changed by the owner, 2026-11-29 (after the reviewer's check while writing T369):** `-G0:1:4`, so a repeated tag is not lost (A1-Q3); of the group `ExifTool` only `ExifToolVersion` is dropped, so its `Error` and `Warning` about the file are shown as rows. |
| A1-Q2 | Which files | Every file the folder shows (ARW, RW2, RAF, DNG, JPEG, TIFF, …); no filter on the extension, unlike the focus point. |
| A1-Q3 | The values | A list is one row, its parts joined with ", "; a long value wraps; binary data is shown as `(binary data, {n} bytes)` with the number as ExifTool gives it; a tag repeated within one group is a row of its own (none is lost). |
| A1-Q4 | When it goes wrong | A missing or damaged file gives the error as text; a file ExifTool does not know gives only the File groups. |
| A2-Q1 | Groups | In this order: System and File, IFD0, ExifIFD, the maker note's groups (group 0 `MakerNotes`) in the file's order, Composite, then every other group in the file's order. The heading has the number of rows, for example "Sony (110)". Every group is open at first; a group collapsed stays collapsed for the session (by its name, also for the next image), not saved. |
| A2-Q2 | Search | On name and value, without regard to case; a group without a match is hidden; when nothing matches, "No tags match the search." The search text stays when the image changes and is not saved; the inspector and the preview each have their own box. |
| A2-Q3 | Copy | Copies every row that matches the search, the rows of collapsed groups included, as `{group} {name}: {value}`, one per line. Greyed out when no row matches. |
| A2-Q4 | What the user sees | While a read waits or runs: "Reading camera data…"; when it fails: "The camera data could not be read: {reason}"; without ExifTool the Metadata section's text (A-Q9). **Changed by the owner, 2026-12-16 (after ADR 0028 L4's hand check):** while it reads, the section keeps the height it last had in its place, the reading text at the top of an empty area, so a column scrolled to its end does not jump (as ADR 0028 L4-Q11); the first image a place shows in the session has one line as before (T586). |
| A2-Q5 | Cache | One cache shared by the inspector and the preview, the last 64 lists (A-Q11); another folder empties it; a file whose modified time or size has changed is read again; when RawStride itself writes to the shown image (for example a rating in a JPEG or a TIFF), it is read again while the section is open. |
| A2-Q6 | Look | Two columns, name and value; the names in the label colour of the Metadata section; a value can be selected and copied with Ctrl+C. |
| A3-Q1 | Image Size | `pw-raw`'s width and height as they are, the same as ExifTool's Image Size in the list (the sensor image with its borders, for example 8672 × 5784), not turned by the orientation; written `8672 × 5784`. Exif's own pixel size is not used. No change in `pw-raw`. |
| A3-Q2 | Exposure Compensation | One decimal with a decimal comma: `+0,7 EV`, `-1,3 EV`, `0 EV`. A value 0 is shown; only a missing value gives no row (U2-Q2). **Changed by the owner, 2026-11-29:** a **decimal point**, as Info's other numbers have had since T116/T117 (`24.5 mm`, `f/2.8`): `+0.7 EV`, `-1.3 EV`, `0 EV`; the sign is that of the rounded value. |
| A3-Q3 | The order in Info | Exposure Compensation after ISO; Image Size last, after Taken. |

**Readings made while T369–T372 were written (reviewer, cold reads and chain review,
2026-11-29; approved by the owner with the tasks):**

- A1-Q1 and A2-Q1: `System` is a group of its own, first, then `File`. The group `ExifTool`
  (once its version is dropped, only ExifTool's `Error` or `Warning` about the file) comes before
  them, so a damaged file says so at the top.
- A-Q9 and A2-Q4: without ExifTool the section shows the same reason as the Metadata section, in
  its own sentence, "The camera data could not be read: {reason}". The waiting text is written
  "Reading camera data …", as "Reading metadata …".
- A2-Q1: a group's collapsed state is kept apart for the inspector and the preview, as the search
  box is (A2-Q2).
- A2-Q5: a file changed outside RawStride is read again when it is shown anew; until its new rows
  come the section says "Reading camera data …" (the old file's rows are never shown for another
  file under the same name; also after a delete). After RawStride's own write the old rows stay
  until the new ones come. A file changed by another program **while it stays shown** keeps its
  rows until it is shown anew or the folder is reloaded, as the histogram (U7c-Q3): a known
  limit.
- A-Q7: in Copy a line break inside a value becomes a space, so each tag is one line.

## 4. Steps

Each step ends with `.\tools\check.ps1`; the owner's hand check comes after A2.

| Step | Content |
|---|---|
| **A1** | The read in `pw-metadata`: every tag of one file with readable values and group names, binary values as their size; a new request to the metadata worker; tests on the test files (a RAW with maker notes, a JPEG, a TIFF, a DNG) |
| **A2** | The section in the inspector and the preview's right column: the reader with T103's rules and the cache, the groups, the search box, "Copy"; texts and glossary |
| **A3** | Exposure Compensation and Image Size in Info (and Serial Number after ADR 0020 C1) |

## 5. Not included

- Editing Exif or maker notes.
- Exporting the list to a file.
- Comparing the data of two images.
- RawStride decoding maker notes itself.
- Names of RawStride's own or Swedish tag names.
- GPS on a map (the GPS ADR).

## 6. Consequences

- Everything the camera wrote can be read next to the image, searched and copied, without another
  program.
- The cost is one ExifTool read per image, only while the section is open.
