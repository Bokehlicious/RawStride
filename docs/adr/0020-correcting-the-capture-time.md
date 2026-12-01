# ADR 0020: Correcting the capture time

- Status: **accepted by the owner (2026-11-17):** every question answered, all proposals approved
  (§3). Nothing is built, installed or added as a dependency by this ADR. Each step in §4 becomes
  its own task, with its own approval and commit. **Done (2026-12-01):** C1–C5 built (T373–T377,
  T379–T382, T384–T392) and hand-checked by the owner.
- Date: 2026-11-17
- Related:
  - ADR 0007 §4 (storage per file type), §6.3 (writing Exif), §7 (date, time and time zone) and
    Q12, **amended by this ADR** (§2.8);
  - ADR 0007 §9.5 (the safe write and batches), ADR 0017 U12c (the batch confirmation and summary)
    and U14 (sorting by capture time);
  - ADR 0017 §7.2: the GPS ADR, which will match a GPX track against the corrected capture times.

## 1. Context

- A camera's clock is often wrong: never set, not moved to summer time, or left on the home time
  zone after a journey. With two cameras on one job, their images also sort in the wrong order
  against each other.
- ADR 0007 §7 and Q12 left a manual correction out of scope, with one rule for when it came: it
  would be the only way DateTimeOriginal ever changes, and only on the user's explicit command.
  This ADR is that command.
- A manufacturer RAW file is never changed (ADR 0007 §4), so for RAW the corrected time can live
  only in the sidecar. `pw_raw::inspect` reads the make, model and DateTimeOriginal but not the
  camera's serial number.

## 2. Decision

### 2.1 The correction

- One window, **"Adjust Capture Time…"** in the Image menu, without a key (C-Q13), gives the
  correction in one of two ways (C-Q1):
  - **a shift**: days, hours, minutes and seconds, forwards or backwards;
  - **a known time**: "this image was taken at …" for the current image, and the window computes
    the shift (for example from a photo of a clock).
- The same shift is added to every chosen image. Sub-seconds are kept as they are.

### 2.2 Which images

- The marked images, otherwise the current one (C-Q2; ADR 0014 §2.7).
- The window lists the cameras among them with each one's number of images, each with a check box;
  only the ticked cameras' images are shifted (C-Q2).
- **A camera** is its make, model and body serial number; when an image has no serial number, make
  and model (C-Q3). Reading the serial number is a small addition to `pw-raw` (C1).
- An image without a capture time is left out and counted in the summary.

### 2.3 What is written

- **Manufacturer RAW** (ARW, RW2, …): the sidecar gets `exif:DateTimeOriginal` with the corrected
  time (with `exif:SubSecTimeOriginal` and the time zone when they exist). The embedded Exif is
  never changed (C-Q4; ADR 0007 §4).
- **JPEG, TIFF and DNG**: Exif DateTimeOriginal and DateTimeDigitized (CreateDate) are written in
  the file by the safe write with ExifTool, and the XMP forms are kept in step (C-Q5). The
  digitized time follows only when it equals the old capture time or the Exif time (C3-Q6, owner 2026-11-30).
- **Never changed**: ModifyDate, the GPS time stamp, sub-seconds (C-Q5).

### 2.4 Time zone

- An optional time-zone field in the window (for example `+02:00`), written as
  OffsetTimeOriginal (in XMP: the time with its offset). Empty: no zone is written, as ADR 0007 §7
  requires (no zone invented). The zone can also be set alone, without shifting the time (C-Q6).

### 2.5 Date Created

- IPTC Date Created (`photoshop:DateCreated`) is shifted by the same amount when it was equal to
  the old capture time. Otherwise the user wrote it, and it is left as it is and named in the
  summary (C-Q7).

### 2.6 How RawStride reads the corrected time

- When the XMP (sidecar or embedded) has `exif:DateTimeOriginal`, it is the capture time for Info,
  sorting (U14) and every other use, before the embedded Exif (C-Q8; XMP wins, ADR 0007 rule 4).
- For a manufacturer RAW, a difference between that XMP value and the embedded DateTimeOriginal is
  **not a conflict**: it is a correction. Info shows the time with "corrected", and the original
  time in the tooltip.
- **Written by another program (seen 2026-11-19, ADR 0029 P0):** DxO PhotoLab 10.3 writes
  `exif:DateTimeOriginal` into XMP whenever it writes metadata, with the camera's own time: in an
  ARW sidecar with sub-seconds and zone (`2026-10-27T14:28:37.252+02:00`), in a DNG without them.
  Such a value must not show as "corrected": an XMP time equal to the embedded one in date and
  local time (to the second) is no correction, whatever sub-seconds or zone it adds. To be
  handled in C2.

### 2.7 Safety

- **Before writing** (C-Q10), the window lists file, old time and new time for the first images,
  and "{n} images, {k} files changed"; for JPEG, TIFF and DNG it says that the file itself is
  changed. Buttons "Apply" and "Cancel" (Cancel the default).
- The write is a batch under ADR 0007 §9.5, each file its own safe write, with the summary of
  ADR 0017 U12c: written, failed with reasons, skipped (no capture time, Date Created left as it
  was).
- **The original time is not kept** in a field of its own (C-Q9): for RAW it stays in the file;
  for JPEG, TIFF and DNG it is overwritten. A correction is undone by shifting back by the same
  amount, **except** (C3-Q17, owner 2026-11-30): a Date Created or digitized date the user had set
  to the corrected time is not moved by the first shift but is by the one back; Exif and XMP times
  that differed stay equal; a digitized value equal only to the Exif time does not get its own value
  back; an added zone or XMP time stays; an IIM Time Created without a zone stays removed. Keeping the original would need a RawStride namespace, which RawStride does not have (ADR 0007
  D1 dropped, 2026-11-18); it gets its own decision if it is ever wanted.

### 2.8 Changes to ADR 0007 (written there with this ADR, 2026-11-17)

- §6.3: "DateTimeOriginal is never written" gets the exception of this ADR.
- §7 and Q12: the manual correction is no longer out of scope; it is this ADR, and the rule that it
  is the only way DateTimeOriginal changes, and only on the user's explicit command, stands.
- Rule 4 and §6.4: a sidecar `exif:DateTimeOriginal` that differs from a RAW's embedded value is a
  correction, not a conflict (§2.6).

## 3. Questions (answered by the owner, 2026-11-17: every proposal approved)

| # | Question | Answer (as proposed) |
|---|---|---|
| C-Q1 | How the correction is given | Both a shift (days, hours, minutes, seconds, ±) and a known time for the current image, in one window |
| C-Q2 | Which images | The marked, otherwise the current one; the window lists the cameras with counts, a check box each |
| C-Q3 | What a camera is | Make, model and body serial number; make and model when there is no serial number; `pw-raw` reads the serial number (C1) |
| C-Q4 | Manufacturer RAW | `exif:DateTimeOriginal` (with sub-seconds and zone when they exist) in the sidecar; the embedded Exif never changed |
| C-Q5 | JPEG, TIFF, DNG | Exif DateTimeOriginal and DateTimeDigitized in the file by the safe write, XMP kept in step; ModifyDate, GPS time and sub-seconds never changed. DateTimeDigitized only when it equals the old time (changed by C3-Q6, owner 2026-11-30) |
| C-Q6 | Time zone | An optional field written as OffsetTimeOriginal; empty writes no zone; the zone can be set alone |
| C-Q7 | Date Created | Shifted when it equalled the old capture time, otherwise left and named in the summary |
| C-Q8 | Reading | XMP `exif:DateTimeOriginal` before the embedded value everywhere; for RAW not a conflict; Info shows "corrected" with the original in the tooltip |
| C-Q9 | The original time | Not kept in a field of its own now; undone by shifting back; the confirmation says JPEG, TIFF and DNG are changed in the file |
| C-Q10 | Before writing | A list of file, old and new time, a count; "Apply" / "Cancel"; a batch under ADR 0007 §9.5 with U12c's summary |
| C-Q11 | At import | Not in this ADR (§5) |
| C-Q12 | GPS | The GPS ADR uses the corrected time; no GPX matching here |
| C-Q13 | The command | "Adjust Capture Time…" in the Image menu, no key |
| C-Q14 | Steps | C1–C5 as §4 |
| C-Q15 | Not included | As §5 |

### 3.1 C1's questions (answered by the owner, 2026-11-29: every proposal approved)

**The survey (2026-11-29, ExifTool 13.64 on the owner's test files):** of nine cameras, only the
Canon EOS-1D X Mark II (CR2) and the Fujifilm X-T30 (RAF) write Exif BodySerialNumber (0xA431,
ExifTool's `ExifIFD:SerialNumber`). Olympus E-M1 Mark II, OM-1 and Ricoh GR III (DNG) write a
serial number only in their maker notes; Sony ILCE-1 and ILCE-7RM4A and Panasonic DMC-GM1 write
only an internal number there, not the body's serial number; the Xiaomi files have none. No DNG
has CameraSerialNumber (0xC62F). The owner's two Sony bodies are different models, so make and
model already tell them apart.

| # | Question | Answer (as proposed) |
|---|---|---|
| C1-Q1 | Where the number is read | `pw-raw` reads Exif BodySerialNumber (0xA431) in the Exif IFD and, when it is missing, DNG CameraSerialNumber (0xC62F) in IFD0; no maker note is read. A camera without either is make and model (C-Q3). Two bodies of the same model without the Exif number are not told apart: a known limit, a task only if seen in use |
| C1-Q2 | The value | As stored, without surrounding spaces or NUL padding; an empty value or one of only zeros counts as no serial number |
| C1-Q3 | Info | A row **Serial Number** right after Camera, only when the file has the number (amends U2-Q2 with ADR 0023 A-Q10); the term in the glossary |
| C1-Q4 | The filter's Camera | A body with a serial number is the camera text followed by the number in parentheses, `Canon EOS-1D X Mark II (043011000327)`, made by a text function (rule 13); "contains X-T30" still finds every X-T30 body. A serial number without make and model gives no Camera value. A body that writes the number in one file type and not in another (for example RAW and not JPEG) is two values in the list: a known limit, taken up again by C4's grouping by camera |
| C1-Q5 | Tasks | A chain of two layers: `pw-raw` (the field and its tests, also on the test files), then `pw-loupe` (the Info row, the filter's Camera, the texts and the glossary); the owner's short hand check of Info and the filter after the second |

### 3.2 C2's questions (answered by the owner, 2026-11-29: every proposal approved)

**The survey (2026-11-29, a code read):** nothing in RawStride reads XMP `exif:DateTimeOriginal`
yet. Info's Taken row and the sort by capture time take the embedded value from `pw_raw::inspect`
(the sort's capture reader, which also gives the filter's Capture Date, ADR 0022); the date
variables (ADR 0017 U13b) and the Date Created suggestion (ADR 0007 §7) take it from `pw-metadata`'s
ExifTool read (`read.rs`). The folder's batch read (`read_folder_values`), which reads the ratings
and `XMP-tiff:Orientation` in one ExifTool call (ADR 0024 O1), is where the XMP value is added.

| # | Question | Answer (as proposed) |
|---|---|---|
| C2-Q1 | Where the XMP time is read | In the folder's batch read, in the same ExifTool call as the ratings and the orientation: `XMP-exif:DateTimeOriginal` from the sidecar (RAW) or from the file's embedded XMP (JPEG, TIFF, DNG). Read again when the folder is opened again and on Reload Folder (F5). Without ExifTool the embedded time is used, as before |
| C2-Q2 | The value's form | `YYYY-MM-DDThh:mm[:ss[.fraction]][zone]` is taken; missing seconds are 00. A date alone, a malformed value or one of only zeros is ignored: the embedded time is used, with no notice |
| C2-Q3 | When it is "corrected" | The XMP time is used whenever it is there, also when it equals the embedded one. It is shown as corrected only when its date and local time, to the second, differ from the embedded DateTimeOriginal; sub-seconds and zone do not count (DxO PhotoLab, §2.6). The same rule for every file type, and no conflict notice. After C3 a JPEG's, TIFF's or DNG's Exif and XMP times are equal, so a correction RawStride made in the file shows no "corrected" (the original is overwritten, C-Q9) |
| C2-Q4 | An XMP time and no embedded one | The XMP time is used, shown without "corrected" (there is no original to show) |
| C2-Q5 | Info | The Taken row shows the time in use; a corrected one as `2026-10-30 15:03:12 (corrected)` with the tooltip `Camera time: 2026-10-30 14:03:12`. The texts by functions in `inspector_text.rs` (rule 13), the terms in the glossary. Until the folder read has come back the embedded time is shown, and it changes when the read arrives (as the orientation in ADR 0024 O1) |
| C2-Q6 | Sorting and the filter | The sort by capture time and the filter's Capture Date (ADR 0022) use the time in use; both wait for the folder read, as the sort by rating does (U14-Q4). Times are compared as local time without the zone, as before |
| C2-Q7 | The date variables and the Date Created suggestion | `read.rs` takes the XMP time before the Exif one; sub-seconds and zone from the XMP value when it has them, otherwise SubSecTimeOriginal and OffsetTimeOriginal as before |
| C2-Q8 | The import | The folder and file name templates (`pw-ingest`) keep reading the embedded time from the source (a memory card has no sidecars; a shift at import is §5, C-Q11): a known limit. The import's metadata template with `{date}` follows C2-Q7 |
| C2-Q9 | Changes while the folder is open | A sidecar another program changes is read on Reload Folder (F5). Updating the kept value after RawStride's own write is C5's (in its step's row) |
| C2-Q10 | Tasks | A chain: `pw-metadata` (the batch read, the value's parsing, the "corrected" rule, `read.rs`), then `pw-loupe` (the kept times, the sort and the filter), then `pw-loupe` (the Info row, the texts and the glossary); all Opus; a cold read each and a chain review; the owner's short hand check after the last, on a copy with a changed sidecar the reviewer prepares; no `latency.ps1` (the view is not changed) |

### 3.3 C3's questions (answered by the owner, 2026-11-30: every proposal approved)

**The survey (2026-11-30, a code read, and writes on copies of the owner's files with ExifTool
13.64):** a Xiaomi 17 Ultra DNG has DateTimeOriginal in IFD0 and no Exif IFD; `pw-metadata` does not
read it there, and `pw-raw` takes the embedded preview's time, one second later in two of five
files. A Xiaomi JPEG answers every Exif write with `[minor] Entries in IFD0 were out of sequence.
Fixed.`, which the safe write refuses. A new OffsetTimeOriginal is refused too in a file with
ExifVersion 0221 (one more validation warning) and in a Xiaomi DNG (ExifTool adds an Exif IFD with
ComponentsConfiguration and ColorSpace). `xmp:CreateDate` is often there, mostly equal to the
capture time, sometimes following a Date Created the user wrote. Sony, Ricoh and DxO files and the
TIFFs gave only accepted warnings (D17, D18).

| # | Question | Answer (as proposed) |
|---|---|---|
| C3-Q1 | A time in IFD0 | `pw-raw` and `pw-metadata` read DateTimeOriginal from the Exif IFD, otherwise from IFD0, otherwise (`pw-raw` only) from the embedded preview as before. C3 writes it where it is. A Xiaomi DNG may show a time one second other than before, also in the import's templates |
| C3-Q2 | What the write is given | The image, the **expected old local time** (what the user was shown), the shift in seconds and an optional zone. The file is read again; when its time is not the expected one, the image is refused and nothing is written |
| C3-Q3 | The old time | The time in use by C2: XMP first, otherwise Exif. Missing or unreadable: the image is left out ("no capture time") |
| C3-Q4 | Manufacturer RAW | `exif:DateTimeOriginal` in the sidecar, made when missing. Sub-seconds and zone are **in the value** (`…T15:28:37.252+02:00`), from the XMP or otherwise from Exif, as C2 reads them; no `exif:SubSecTimeOriginal` of its own (makes C-Q4 clear) |
| C3-Q5 | JPEG, TIFF, DNG | An existing Exif DateTimeOriginal and an existing XMP `exif:DateTimeOriginal` both get the new time, also when they differed. A missing form is not created (ADR 0007 §6.3), except by C3-Q8 |
| C3-Q6 | DateTimeDigitized (**changes C-Q5**, which always wrote it) | `ExifIFD:CreateDate`, `exif:DateTimeDigitized` and `xmp:CreateDate` get the new time when they exist and equal the old time or the Exif time (local, to the second), with their own sub-seconds and zone. Otherwise they are left (scanned film; a date the user wrote). Never created |
| C3-Q7 | A shift without a zone | The existing zone is kept. The shift is of the local time, without summer time rules |
| C3-Q8 | A zone given | Written to Exif when OffsetTimeOriginal exists or ExifVersion is at least 0231, and to the XMP time when there is one. **Otherwise it is written in XMP `exif:DateTimeOriginal`, made for it** (a Xiaomi DNG, older Exif). ExifVersion and OffsetTime are never changed. OffsetTimeDigitized and the zone of C3-Q6's XMP fields follow only when the field exists, has a zone already and follows by C3-Q6 |
| C3-Q9 | Date Created | "Equal" is the same date and local time to the second; sub-seconds and zone do not count. Then it moves, keeps its sub-seconds and gets the zone when one is given. A date alone, minutes only, another time or an open conflict: left, and named. Empty: stays empty, not named. Written by the ordinary write plan (IIM and its checksum) in the **same** transaction |
| C3-Q10 | IIM Digital Creation Date (2:62, 2:63) | Not changed: a known limit |
| C3-Q11 | The Xiaomi JPEG's warning | `Warning: [minor] Entries in IFD0 were out of sequence. Fixed.` is accepted by name (ADR 0007 D19). A rotation and the IFD0 fields can then be written in a Xiaomi JPEG too. **Amended by the owner, 2026-11-30:** the write is sent with `-a`, so ExifTool prints every warning and not only the first, and the same line for ExifIFD, GPS and IFD1, which the file also has, is accepted too (D19 as amended) |
| C3-Q12 | Limits | A new time outside the years 0001–9999, or a zone outside `-14:00`–`+14:00` (whole minutes): refused, nothing written. Nothing to change: unchanged, no write. A RAW shifted back: the value stays, equal to the Exif one, and is shown without "corrected" |
| C3-Q13 | Errors and the batch | Each file is its own transaction; one error stops nothing else; an interrupted write leaves the file as it was. The answer is written (old and new time; Date Created moved, left or none), unchanged, no capture time, changed since shown, out of range, or the error. A retry on a file already shifted is refused by C3-Q2, so **nothing is shifted twice** by a retry with the same expected time (made clear by C3-Q15) |
| C3-Q14 | Tasks | A chain of four, all Opus: `pw-raw` reads IFD0's time; `pw-metadata`'s IFD0 reading, time arithmetic and D19; the write; the worker's request and event (and what `pw-loupe` needs to build). A cold read each, a chain review, an independent review of the diff of the last three. No hand check of its own (it follows C5) |
| C3-Q15 | A batch cut off (found by the chain review; answered 2026-11-30) | A new command after the times are read again is a new shift: after a crash some images are shifted and some are not, and marking them all again shifts the done ones twice. A known limit; no journal of the batch. When the program is closed during a batch, C5's summary names the images not done |
| C3-Q16 | Two RAWs with one basename (`TN1.ARW`, `TN1.NEF`; answered 2026-11-30) | They share a sidecar, so both are left out of the shift and named in the window (C4). That the folder read gives the sidecar's time to only one of them is a known limit. RAW+JPEG and RAW+DNG are not concerned |
| C3-Q17 | Shifting back (answered 2026-11-30) | Accepted that it does not always restore everything (§2.7): a known limit, since avoiding it needs the original kept (C-Q9) |
| C3-Q18 | A Date Created in the XMP that is a list, a malformed form (found by T381's second cold read; answered 2026-11-30) | Left, and named, also when IIM or a RAW's camera XMP gives a value; the rest is written. Writing it makes ExifTool answer a warning the safe write refuses, so the whole shift would fail |
| C3-Q19 | An XMP date with a qualifier (`rdf:value` and another field; as C3-Q18) | Counts as malformed: the image is refused as unsupported for `exif:DateTimeOriginal`; `exif:DateTimeDigitized` and `xmp:CreateDate` are left; Date Created is left, and named. ExifTool 13.64 writes a second element, keeps the old time and gives no warning. **Extended by the owner, 2026-11-30 (T381's review):** every key ExifTool gives that is the tag's name with more text after it is such a qualifier (also `DateTimeOriginal_x`), except a `-<language>` ending, and it counts also when the tag itself has no value |
| C3-Q20 | `Z` and a given `+00:00` (as C3-Q18) | The same zone: `Z` is kept, and nothing is written for the zone's sake |
| C3-Q21 | An XMP date as a resource with only `rdf:value` (found by T381's review; answered 2026-11-30) | A known limit. ExifTool's answer looks like an ordinary text; ExifTool 13.64 writes the new time beside the old one, gives no warning, and reads the new one back. Finding it needs a check of the written copy in `verify.rs`. **Extended by the owner, 2026-11-30 (T381's second review):** the same for a qualifier that ExifTool gives no key of its own: one of the rdf namespace (`rdf:type`) or with a non-ASCII name |
| C3-Q22 | An XMP time without seconds beside an Exif time with them (as C3-Q21) | A known limit: by C3-Q3 and C3-Q5 the Exif time gets the XMP's, with `:00`, and shifting back does not restore its seconds. **Extended by the owner, 2026-11-30 (T381's second review):** a RAW's XMP time without seconds gets `:00` and Exif's sub-seconds (`…T00:28:00.252`) |
| C3-Q23 | An XMP `exifEX:OffsetTimeOriginal` (as C3-Q21) | A known limit: neither read nor written, so it keeps its zone when another is given; a task of its own if it is seen in use |

### 3.4 C4's questions (answered by the owner, 2026-11-30: every proposal approved)

**The survey (2026-11-30, a code read):** each tab keeps both capture-time reads in `CaptureTimes`
(`sort.rs`; XMP first, as C2), and the make, model and serial number of each image in its filter
values (`ExifSummary`, from the sort's read). The images a command acts on are
`Selection::targets` (`selection.rs`). The shell's write reasons (`WriteReason` in `editor.rs`) name
ExifTool in one text, which §4 point 1 forbids for C4. RAW and JPEG files of one shot are separate
images in a tab.

| # | Question | Answer (as proposed) |
|---|---|---|
| C4-Q1 | Which images | The visible marked images, otherwise the current one (`Selection::targets`, C-Q2), in the tab's order. The time used is C2's (XMP first, otherwise Exif); it is also the expected old time sent to the write (C3-Q2) |
| C4-Q2 | Images left out | No capture time (counted); a file type that cannot be written (counted); two RAWs with one basename, in any case (C3-Q16, named); a new time outside the years 1–9999, that is `shift_local` gives none (named). Only the rest can be shifted |
| C4-Q3 | Times not read yet | The window waits until both reads (Exif and XMP) of every chosen image have come back, showing "Reading capture times: {i} of {n}"; Apply cannot be pressed meanwhile |
| C4-Q4 | A camera (**takes up** the known limit "one body as two cameras", C1-Q4) | Images are grouped by make and model. The serial number splits a group only when the chosen images have **two or more different** serial numbers for that make and model; the images without a number then form a group of their own, "(no serial number)". Images with neither make nor model are "Unknown camera". Groups in alphabetical order, Unknown camera last; all ticked at the start |
| C4-Q5 | The shift | Days, hours, minutes and seconds take whole numbers ≥ 0 (also more than usual, for example 90 minutes), with forwards or backwards. Shown without empty parts, for example "+1 h 30 min" |
| C4-Q6 | A known time | Typed as `YYYY-MM-DD hh:mm:ss`, as Info shows it. The shift is the known time minus the current image's time, in seconds, as local time. The current image must have a time and be one of the images shifted (its camera ticked, not left out); otherwise the mode cannot be chosen and the window says why |
| C4-Q7 | The time zone | `+hh:mm` or `-hh:mm`, from −14:00 to +14:00 in whole minutes; empty is no zone. With a zone alone and a shift of 0, the list shows the zone beside the new time. A shift of 0 and no zone is nothing to change: Apply is greyed |
| C4-Q8 | The list before writing | The first **10** images: file name, old time, new time (with its zone when one is given), then "and {m} more". The new time is computed by C4 itself with `shift_local` (§4 point 4) |
| C4-Q9 | The count | "{n} images: {s} sidecars and {f} image files will be changed", and, when JPEG, TIFF or DNG files are among them, a sentence that those files are changed and their old time is not kept (C-Q9) |
| C4-Q10 | Date Created and the digitized time in the confirmation | The shell does not know beforehand which images have them, so the rule is said in **one sentence** for all images: they move only where they equal the capture time; the others are left and named in the summary. What happened to each image is in C5's summary. **Changed by the owner, 2026-12-01 (the independent review of C5's diff):** the summary names only a Date Created that was left, not a digitized time (the write does not report it), and the sentence says so (T392) |
| C4-Q11 | RAW+JPEG pairs | Only the chosen images are shifted; a partner is not added. The window says "{n} images have a RAW+JPEG partner that is not chosen", so the user can cancel and mark it |
| C4-Q12 | The answers' texts | A text module of their own (`capture_time_text.rs`): written (old → new; Date Created moved or left), unchanged, no capture time, "changed since it was shown (now {found}); press F5 and try again", out of range; the errors in the shell's own words ("the metadata tool …"), never ExifTool's name or an error's own text (§4 point 1); a text per kind of notice (§4 point 2); the terms in the glossary |
| C4-Q13 | Tasks | A chain of two in `pw-loupe`: T384, the logic (the choice, the groups, the shift, the known time, the zone, the list), Opus (many cases and states); T385, the texts and the glossary, Sonnet. A cold read each; no chain review (nothing written or run at the same time); no hand check and no change-log line (nothing a user sees before C5) |

### 3.5 C5's questions (answered by the owner, 2026-12-01: every proposal approved)

**The survey (2026-12-01, a code read):** C4's logic and texts are in `capture_shift.rs` and
`capture_time_text.rs`; the shell ignores `CaptureTimeWritten` (`metadata.rs`). `MetadataCache`
has one batch slot, shared by "Apply to All Marked" and the template batch (`EditorBatch`), with
`write_pending`, the exit wait and its list of images not done (`finish_pending_writes`). A
template batch's summary is an `rfd` message box of at most a fixed number of lines.

| # | Question | Answer (as proposed) |
|---|---|---|
| C5-Q1 | The menu item | Image ▸ "Adjust Capture Time…" right after Rotate Right, no key (C-Q13), not in the right-click menu; it acts in both views. Greyed when no image is targeted, or while any metadata batch (Apply to All Marked, a template, a capture-time shift) runs |
| C5-Q2 | The window, and values kept fixed | A modal window (as the delete confirmation): nothing else can be done while it is open. It takes the chosen images (`Selection::targets`) when it opens and keeps them. The cameras, their ticks and the list are shown only once every read is in (C4-Q3); from then on nothing that arrives later changes the window's images or values. A file changed meanwhile is caught by the write's check (C3-Q2, "changed since it was shown; press F5"). This answers T384's review (a `CameraKey` going from `Any` to `Number`) |
| C5-Q3 | Reads not done; no metadata tool | The window asks for the chosen images' missing reads and shows "Reading capture times: {i} of {n}". An XMP read that cannot run (the folder read failed, no metadata tool) counts as read, and the embedded time is used. Without the metadata tool each write fails with the shell's own text in the summary; the shell tests no engine-specific condition (§4 point 3). Cancel works at all times, also while reading |
| C5-Q4 | The window's content | From the top: the cameras, each with its count and a check box (shown also for one camera); the way, Shift or Known time; Shift has Forwards/Backwards and the fields days, hours, minutes and seconds, with the shift shown as text ("+1 h 30 min"); the time zone; each field's error beside it; the list (10 rows, "and {m} more"); the images left out; C4's sentences (count, image files changed, Date Created, RAW+JPEG partners); Apply and Cancel, Cancel the default, Esc cancels. The plan is made again only when a field or a tick changes, never every frame. **Made clear by the owner, 2026-12-01 (T388's review):** only an error in the chosen way's own fields, or in the time zone, stops Apply, not one in the other way's hidden fields |
| C5-Q5 | The known time | Its field starts with the current image's time. Switching between the ways keeps both ways' fields. When the current image cannot be the reference (its camera unticked, left out, no time; C4-Q6), the way is blocked, the reason is shown and Apply is greyed |
| C5-Q6 | Apply | `expected` is fixed per image when Apply is pressed (the plan's rows). The window closes and the batch runs in the background, "Changing capture times {i} of {n} …" in the status line. It shares the one batch slot with the other batches. The writes are sent in the tab's order, with the same absolute path as the image's other writes (T382), waiting while the worker's queue is full |
| C5-Q7 | While the batch runs | An image whose write has not answered cannot be moved, deleted or opened in another program until it has: the move or delete waits for it as for a rating write (`is_pending`; the other batches hold only "Open in", found by T386's cold read, 2026-12-01). Rating, label and rotation are allowed (the worker keeps one image's writes in order). F5 and closing the tab are allowed; the batch goes on |
| C5-Q8 | After each answer | **Written**: the image's kept times, the XMP one and, for JPEG, TIFF and DNG, also the embedded one, become the new time (with its zone) at once, in the sort, the filter's values (ADR 0022) and Info; an embedded read begun before the answer is dropped. **Unchanged**: nothing. **Changed, NoCaptureTime, OutOfRange or an error**: the image's times are read again. A tab sorted by capture time is sorted again once, when the batch ends (U14-Q5 does not reorder by late values), so the grid does not jump during the batch. **Made clear by the owner, 2026-12-01 (T387's review):** this holds also for an image whose tab is not the active one when its answer comes (T390) |
| C5-Q9 | The summary | When every image was written and nothing needs naming: the status line only, "Capture time changed for {n} images". Otherwise a window of its own (egui, scrolling; not `rfd`, the list may be long): "{w} of {n} images changed", then in the tab's order the images refused or failed with their reasons, Date Created left as it was, the notices with the file's name, the number unchanged, and the images the window left out (no capture time, unsupported, shared sidecar, out of range). Written images are counted, not listed one by one. **Made clear by the owner, 2026-12-01 (T389's review):** the summary waits while another dialog is open; of the summary and a delete confirmation, the one shown first stays and the other waits. A file or folder dropped on the window is not opened while there is a summary |
| C5-Q10 | Try again | The summary has "Try Again" for the images that failed with an error; they are sent again with their own `expected`, safe by C3-Q2. A `Changed` whose `found` is `expected` + the shift counts as written, in the batch and in a retry |
| C5-Q11 | Exit during the batch | As the other batches: the program waits up to its limit, then lists the images not done (C3-Q15) |
| C5-Q12 | Texts | Every new text in `capture_time_text.rs` (rule 13); the new terms (for example Forwards, Backwards, Try Again) in the glossary |
| C5-Q13 | Tasks | A chain of four in `pw-loupe`, all Opus: the batch in `metadata.rs` (sending, answers, pending writes, the exit list); the kept times, the sort, the filter and Info after the answers; the window and the menu item; the summary, Try Again and the status line. A cold read each, a chain review, an independent review of the diff; the owner's hand check after the last (§4's list, a Xiaomi JPEG rotated, DxO writing a shifted ARW's metadata); a change-log line at the Done; no `latency.ps1` (the view is not changed) |

## 4. Steps

Each step ends with `.\tools\check.ps1`; the owner's hand check comes after C5.

| Step | Content |
|---|---|
| **C1** | `pw-raw` reads the body serial number (Exif BodySerialNumber, where it exists), with tests on the test files |
| **C2** | Reading: the capture time from XMP `exif:DateTimeOriginal` first (Info, sorting); for RAW no conflict against the embedded value; "corrected" in Info (§2.6) |
| **C3** | Writing in `pw-metadata`: the sidecar for RAW, the file with ExifTool for JPEG, TIFF and DNG, Date Created by §2.5, the time zone by §2.4; through the safe write |
| **C4** | Plain Rust in the shell: the shift from a known time, the images grouped by camera, the new times, the preview list's content, the texts (rule 13) and the glossary |
| **C5** | The window, the menu item and the batch with its summary (C5-Q1–C5-Q13, §3.5); independent code review; the owner's hand check (two cameras in one folder, one shifted; a RAW and a JPEG; a time zone; Date Created written by hand left alone; sorted by capture time afterwards; another program reading the corrected time from the sidecar) |

**For C4 and C5 (owner, 2026-11-30): keep the shell independent of the write engine**, so that ADR 0032
(replacing ExifTool) and ADR 0033 (replacing LibRaw) change nothing here. When the tasks are written:
1. **C4's texts** map the write error to the shell's own wording ("the metadata tool …"). They never
   print ExifTool's name or an error's own text, so a variant such as `ExifToolTooOld` can change
   or go without the texts changing.
2. **C4 shows the report's notices** through its own text function that matches on the notice's
   kind. Raw strings from the write layer are not passed on to the window.
3. **C5 (`pw-loupe`) imports nothing from the engine's modules** and tests no engine-specific
   condition ("too old", "no setup"). It uses only `CaptureTimeChange`, `CaptureTimeReport` and
   `Event::CaptureTimeWritten` (T381, T382).
4. **C4 computes the new times itself** with T380's `shift_local`, for the preview list; the write
   only confirms them. The list therefore does not depend on how the write is made.

## 5. Not included

- A shift per camera in the import dialog, so the import's folder and file templates use the
  corrected time (C-Q11); a later ADR (GPS or import).
- Matching a GPX track (the GPS ADR).
- Setting a time on an image that has none.
- ModifyDate and the GPS time stamp.
- Keeping the original time in a namespace of RawStride's own.
- Videos (ADR 0005 choice 5).

## 6. Consequences

- Images from several cameras sort in true order, and the GPS ADR gets correct times to match.
- DateTimeOriginal changes for the first time in RawStride, only on this command; JPEG, TIFF and
  DNG files are changed, RAW files never.
- RawStride reads the capture time from XMP before Exif, so other programs that read the sidecar
  see the same time.
