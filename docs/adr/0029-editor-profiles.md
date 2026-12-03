# ADR 0029: Editor profiles: what an editing program leaves beside the images

- Status: **accepted by the owner (2026-11-19):** every question answered as proposed (§4).
  Nothing is built, installed or added as a dependency by this ADR. Each step in §5 becomes its
  own task, with its own approval and commit.
  - **Step P0 done (2026-11-19):** the owner's test with DxO PhotoLab 10.3, written into §1.1;
    P-Q3, P-Q6 and P-Q12 now carry what it showed, §2.8 is new, and two changes to the metadata
    writing went to ADR 0007 revision 26.
  - **P1 written (2026-12-03):** the owner answered P-Q14 and P-Q15 (§4); the line format and the
    pattern rules are in §2.1.1.
  - **P2 written (2026-12-03):** the owner answered P-Q16–P-Q19 (§4) as proposed; the profile
    section is described in §2.1.2.
  - **P3 written (2026-12-03):** the owner answered P-Q20–P-Q25 (§4) as proposed; the matching,
    the marks and the inspector's section are described in §2.3.1.
  - **P4 decided (2026-12-03):** the owner answered P-Q26–P-Q32 (§4) as proposed; the
    confirmation, the hidden exports and the switch in the preview are described in §2.3.2.
    Written as T417 → T418 → T419 → T420 → T421 (2026-12-03); P-Q33 answered by the owner the
    same day, after the chain review.
  - **Done (2026-12-03):** P1–P4 hand-checked and approved by the owner; P4's last point (the
    preview following a new export) passed after T422, which found no fault in the code.
- Date: 2026-11-19
- Related:
  - ADR 0019 (opening images in another program): the program list (§2.1) that this ADR extends,
    and §2.7 (RawStride does not watch what the other program writes);
  - ADR 0017 §2.6, U9-Q10 and R2: the companion suffix list (`dop`, `pp3`, `on1` by default) and
    the file names DxO PhotoLab was seen to write (`<base>.<ext>.dop`);
  - ADR 0021 (renaming, copying and moving): edit files of the companion list follow their image;
  - ADR 0026 (a folder that follows changes on disk): when a new edit file or export is seen;
  - ADR 0007 §9 (the safe write) and ADR 0013 (ratings and labels in XMP), which the editing
    program is expected to read;
  - ADR 0030 (the catalog): written separately on the owner's decision
    (2026-11-19), since this ADR needs no catalog;
  - [clean-room.md](../clean-room.md): the functions are described from RawStride's own needs; the
    file names are interoperability facts read on the owner's own files.

## 1. Context

What exists today (code and ADRs read 2026-11-19):

- ADR 0019 E1–E3 are done and hand-checked: up to five programs with a name and a path, "Open in
  {name}" and Ctrl+E send the marked images to a program in one start (T200–T203).
- After that RawStride knows nothing about what the program did. An edited image looks the same in
  the contact sheet as one never touched, and an exported JPEG lies in the folder (or elsewhere)
  without any link to its original.
- The companion suffix list already moves and renames an image's edit file with it (U9b, ADR 0021),
  but nothing shows whether an edit file exists.

The owner's goal (2026-11-19): cull and rate in RawStride, edit in DxO PhotoLab, and see the result
back in RawStride, at least approximately: which images are edited, which are exported, the export
beside its original, and a warning when the export is older than the edit. The owner may change to
Capture One later, so the link must not be built for DxO PhotoLab alone.

### 1.1 What step P0 showed (2026-11-19)

The owner's test with DxO PhotoLab 10.3, on copies of the owner's ARW files and a Ricoh GR III DNG
in `D:\PhotoWorkflowData\P0-dxo`; every file was compared before and after each step (clean-room
level C: what the program writes).

| # | Question | Result |
|---|---|---|
| 1 | Images from different folders | Two "Open in" from two tabs in a row: the program receives the images of both |
| 2 | RawStride's rating and label | Read from the XMP sidecar the first time the program sees an image |
| 3 | RawStride's reject (`xmp:Rating` −1) | **Not read:** the image shows no rating at all. The program's own reject is **not written** to XMP either (only to its `.dop`), so a reject never crosses in either direction |
| 4 | Only viewing an image | Nothing written: no `.dop`, no XMP change |
| 5 | Export with the owner's preset | `{base}_DxO.jpg` in the image's own folder. The JPEG carries `xmpMM:PreservedFileName` = the original's file name, and the rating and label |
| 6 | `.dop` and export times | The `.dop` is written about 2.2 s **after** the export; a later edit makes it minutes newer |
| 7 | The program's setting "Synchronize metadata with XMP sidecar files" **off** | XMP read only the first time; later changes in RawStride reach the program only through its manual "read metadata from file" command; its "write metadata to disk" then wrote its old values over the file, and **a keyword and a title written by RawStride were lost** |
| 8 | The same setting **on** | The program writes rating, label, keywords and title to XMP by itself and keeps RawStride's fields, but reads a change only when the file's modification time is newer than its own `.dop`. RawStride set the old time back on every write (ADR 0007 §9.4), so its changes were ignored until the time was changed by hand |
| 9 | Keywords | The program also writes the keywords to `lr:hierarchicalSubject` and reads them back from there; RawStride left that property unchanged (ADR 0007 §8), so a keyword renamed in RawStride came back beside the new one |
| 10 | DNG | Same as 8 and 9. The program writes into the DNG itself (no sidecar), image data unchanged; it adds Exif Rating and RatingPercent, `xmp:RatingPercent`, `exif:DateTimeOriginal` in XMP, a Location Shown city copied from the city, and an Image Creator name copied from the creator |

What follows: the program's synchronisation setting must be on (§2.8); ADR 0007 revision 26 gives
written files a new modification time and keeps a flat `lr:hierarchicalSubject` and the rating
percentages equal to RawStride's values (decided by the owner, 2026-11-19).

## 2. Decision

### 2.1 An editor profile

An **editor profile** is a short description, kept in the settings, of the files an editing program
leaves behind. It has three parts:

1. **The program**: one of the programs in the ADR 0019 list (P-Q2).
2. **The edit file rule**: where the program keeps its edit for an image, written as a name
   pattern relative to the image, for example `{file}.dop` for DxO PhotoLab (R2: `IMG_1.ARW` →
   `IMG_1.ARW.dop`).
3. **The export rule**: where and under which name the program's exported images land, for example
   `{base}_DxO.jpg` in the image's folder (the owner's preset, P0), or `{base}.jpg` in a
   subfolder (P-Q3). An export found by the pattern is confirmed by its `xmpMM:PreservedFileName`
   when it has one (§2.2).

Patterns use a few placeholders (`{file}` the image's full file name, `{base}` without the
extension, `{ext}` the extension) and may start with a relative subfolder (P-Q1). RawStride ships a
filled-in profile for DxO PhotoLab, adjusted to what P0 shows; other programs are described by
the user with the same patterns, with no code per program.

Several profiles may be active at once (one per program), so the edits made in one program stay
visible after a change to another.

#### 2.1.1 The profile in `settings.txt` and its patterns (step P1, 2026-12-03)

- A profile is **active** when it has at least one of the two rules; a program without a rule has
  no profile, and nothing changes for it.
- The profile is kept on the program's own line (P-Q2), as two more fields:
  `external_program = <name> | <path> | <edit file rule> | <export rule>`, a rule left empty when
  only the other one is set. A program without a profile keeps today's two fields, so a file
  without profiles is written as before. A line with three fields, or more than four, is bad and
  ignored as today; a rule that breaks the pattern rules below is dropped with a problem in the
  log, and the program is kept.
- **A pattern** is a file name template, optionally after relative subfolder names separated by
  `\` or `/` (written back with `\`). The file name holds `{file}` or `{base}` (or both), may
  hold `{ext}`, and no other `{` or `}`. Subfolder names hold no placeholder and are not `.` or
  `..`. No part is empty, holds a character Windows forbids in a file name
  (`< > : " | ? *`) or a control character, or starts or ends with a space or ends with a `.`. A pattern without a subfolder that would name the image
  itself (`{file}`, `{base}.{ext}`) is refused.
- **The shipped DxO PhotoLab profile** (P-Q14): edit file `{file}.dop`, export `{base}_DxO.jpg`.
  It is never put on a program by itself; P2's profile section has a button that fills it in.
- **The edit file suffix** (P-Q8, P-Q15): an edit file rule without a subfolder of the form
  `{file}.<s>` or `{base}.<s>`, with `<s>` a valid companion suffix, gives the suffix `<s>`
  (lower case). When the settings are read, and when the Settings window is saved, each active
  profile's suffix is added to the end of the companion list if it is not there.

#### 2.1.2 The profile section in the Settings window (step P2, 2026-12-03)

- On the page External Programs, each program's row has two fields under its path, **Edit File**
  and **Export**, holding the rules as patterns (§2.1.1, written back with `\`). An empty field
  is no rule; both empty is no profile.
- A field whose pattern breaks the rules shows the reason in a line under it while it is typed.
  While any field is bad, **Save is greyed**, with a tooltip saying a pattern on the page External
  Programs is not valid; nothing is dropped quietly (P-Q16). Cancel leaves the settings as they
  were.
- Each row has a button **Use DxO PhotoLab Profile** that fills both fields with the shipped
  profile (`{file}.dop`, `{base}_DxO.jpg`), over what they held (P-Q14, P-Q17). Cancel undoes it.
- Under a row whose two rules are exactly the shipped DxO PhotoLab profile, a small text says that
  DxO PhotoLab's setting "Synchronize metadata with XMP sidecar files" must be on (§2.8, P-Q18).
- A note under the list names the placeholders and says that an edit file's suffix is added to
  Companion File Suffixes on Save; the field on the page General shows it the next time the
  window opens, not while it is open (P-Q15, P-Q19).
- Moving a program up, removing it or adding one moves, removes or adds its two fields with it.

### 2.2 Only names, never contents

RawStride finds edit files and exports **by name**, in the folder listing it already reads. It
never opens, parses or changes an edit file (P-Q10): their formats belong to their programs, and
nothing in them is needed. The time an edit file was last changed (its mtime) is the only thing
read about it. An export is an ordinary image: its `xmpMM:PreservedFileName`, read with the rest
of its metadata, confirms which original it belongs to, and an export whose value names another
file is not linked.

### 2.3 What the user sees

- **Marks in the contact sheet** (P-Q5): a small mark in the cell for "edited" (an edit file
  exists), "exported" (an export exists) and "export older than the edit" (§2.5). No mark without
  an active profile, so nothing changes for a user without one.
- **The inspector** names the profile, the edit file and the export, with their times.
- **Original ↔ export in the preview** (P-Q7): a key and a View menu item switch the preview
  between the original and its export, so the result can be assessed with RawStride's own view and
  zoom. The status line says which one is shown.
- **The export in the tab** (P-Q4): an export in the image's own folder would today be listed as an
  image of its own, since `IMG_1_DxO.jpg` does not pair with `IMG_1.ARW` as RAW+JPEG does. The
  proposal is that an export found by a profile is shown under its original and not as a cell of
  its own, with a View setting to list exports as their own images again.

#### 2.3.1 Matching, the marks and the inspector (step P3, 2026-12-03)

- **Matching** (P-Q21): each image of a tab is matched on its own (the two files of a RAW+JPEG
  pair too) against every active profile, in the program list's order. A rule's filled-in name
  is looked for among the file names of the image's folder, or of the rule's subfolder, without
  regard to case. A filled-in name that is the image's own name (also when only its case
  differs, as `{base}.arw` for `IMG_1.ARW`) is never a match. A rule naming a Windows reserved
  name (`CON`, `NUL` …) is simply never matched. With `{base}` rules the two files of a pair find
  the same export, and both show it; P4's confirmation settles that (P-Q22).
- **The marks** are the union over the profiles: **edited** when any profile's edit file is
  found, **exported** when any export is found, **export older than the edit** when, for one
  profile, its edit file's mtime is more than 60 s later than its export's (§2.5). A file whose
  mtime cannot be read counts as found, but gives no age.
- **The confirmation by `xmpMM:PreservedFileName`** (§2.2) is not part of P3 (P-Q22): P3 links by
  name only. P4 adds it, where an export is shown under its original and a wrong link would
  hide an image.
- **Where the marks are drawn** (P-Q20): at the right end of the row under the thumbnail (the
  label bar), in the contact sheet and the filmstrip; they never cover the image or the
  thumbnail buttons, and the file name is cut before them. They are drawn shapes, no font
  glyphs: a pencil for edited, an arrow out of a box for exported; an export older than its
  edit is the arrow in the warning colour with a "!" beside it, so it is not told by colour
  alone. A tooltip over the marks says what they mean. In a cell too small for the stars and
  the marks, the marks are left out (the inspector still names the files).
- **When they follow the disk** (P-Q23, the detail of P-Q11): the folder watcher (ADR 0026) also
  counts a file whose name ends in an active profile's edit file suffix (`.dop`), so a new or
  changed edit file is seen without Reload Folder; such a change also lists the tab, as any
  watch event does. The names are read again at every listing of the folder, after every watch
  event for it, and after RawStride's own moves, deletes and imports into it. An export
  subfolder is not watched: an export there is seen at the folder's next listing or watch
  event (Reload Folder, or any change in the folder). A folder whose watch is not running
  follows when its tab is made active and at Reload Folder (ADR 0026 F-Q3). A subfolder that
  cannot be read gives no marks from it and a line in the log, no message.
- **The inspector** (P-Q24): a section of its own, **Edits**, after Info, drawn only while a
  profile is active, open by default, its state kept as the other sections'. For each program
  with a match: the program's name, the edit file and the export with their times (a subfolder
  named with the file), and "The export is older than the edit." in the warning colour when the
  age rule says so; without a match for any program, one line saying none was found.
- **The View setting** (P-Q25, the setting of P-Q5): **Edit Marks on Thumbnails** in the View
  menu, after Buttons on Thumbnails, on by default, kept as `edit_marks` in `settings.txt`.
- Nothing is written, so a batch, a write failing halfway and a typed value do not apply. Images
  an import places in an open tab are matched as at any listing.

#### 2.3.2 The confirmation, exports under their original and the switch (step P4, 2026-12-03)

- **The confirmation** (P-Q26): a found export's `xmpMM:PreservedFileName` is read. A value that
  is the original's file name, without regard to case, confirms the link; no value, or a read
  that fails, leaves the link by name as in P3; a value naming another file breaks it: the
  original gets no export mark, no Edits line and no switch from that export, and the export is
  an image of its own. For a RAW+JPEG pair this settles P-Q22: DxO PhotoLab writes the RAW's
  name, so only the RAW keeps the export. The value of an export in the image's folder is read
  with the folder's ordinary metadata read; an export in a subfolder gets a small read of its
  own when the folder's names are read.
- **Which exports are hidden** (P-Q27): only an export in the image's own folder (one in a
  subfolder is never listed in the tab). It is hidden under its original only when its value
  confirms the original; an export without the value keeps its mark on the original but stays
  an image of its own, so a rule such as `{base}.jpg` never hides a camera's JPEG of a RAW+JPEG
  pair. Until the value is read, a name match hides the export; when the answer does not
  confirm the original, it is shown again. An export whose original is not among the tab's
  files is an image of its own. A hidden export is not matched as an original itself.
- **The current image hidden** (P-Q33): when the current image becomes a hidden export (a
  folder opened on the export file from Explorer, a drop or the command line; Show Exports as
  Own Images turned off; its value read), its original becomes the current image, not the
  nearest shown one.
- **The View setting** (P-Q28, the setting of P-Q4): **Show Exports as Own Images** in the View
  menu, after Edit Marks on Thumbnails, off by default, kept as `exports_as_images` in
  `settings.txt`. When on, exports are cells as before P4; the marks and the switch still work.
- **Hidden exports and the other commands** (P-Q29): the tab's count, Select All, the filter, the
  sort, Delete, the moves and Open in act on the shown images only. An original deleted or moved
  leaves its export behind, which is then shown as an image of its own (exports do not follow,
  P-Q8). An export written while the folder is open is hidden as soon as the watcher lists it,
  and its original gets the mark.
- **The switch in the preview** (P-Q30, P-Q7): **Show Export** in the View menu, a check item,
  key **Shift+R** (beside R, RAW ↔ JPEG), in the preview only (greyed in the contact sheet). It
  stays on while stepping, is turned off when the preview closes, and is not saved. The status
  line says which export is shown ("Export: IMG_1_DxO.jpg (DxO PhotoLab)"); for an image
  without an export the original is shown and the status line says "No export of this image;
  the original is shown." With several programs' exports, the first program in the list is
  shown. Zoom and position are kept at the switch; in the compare both sides switch, as with R.
  Ratings, labels, the inspector and Delete still act on the original: the export is only
  shown. An export that cannot be read gives the preview's ordinary error.
- **An export written again under the same name** (P-Q34, T423 → T424): with Show Export on, the
  preview (and the compare's held side) shows the new picture after the folder's next watch
  event, without a step or Reload Folder; zoom and position are kept. A grey point set on the
  old picture is dropped and the white balance goes back to the shot's, as at a step.
- **`latency.ps1`** (P-Q31): as in ADR 0027's steps, in `s6/a1`, once without a profile and once
  with the DxO PhotoLab profile active; every step seen and the median near the baseline
  (6.05 ms).
- **The 2,000-image folder** (P-Q32): P3's hand-check point 6 is not checked in P4; it went to
  `backlog.md` (the owner culls before editing, so such a folder with a profile is not met).
- Nothing is written, so a batch, a write failing halfway and a typed value do not apply. The
  notice of P-Q8 in the rename dialog belongs to ADR 0021 N3, which builds that dialog.

### 2.4 When it is read

- When a tab reads its folder, the profiles' patterns are matched against the names already
  listed; a subfolder of an export rule costs one more listing per folder, only when a profile
  names one. No file is opened.
- After "Open in {name}" nothing is watched (ADR 0019 §2.7). A new edit file or export is seen when
  the folder is loaded again, and by itself once ADR 0026 F2–F3 follow changes on disk (P-Q11).

### 2.5 An export older than its edit

- An export counts as **older than the edit** when the edit file's mtime is later than the
  export's by more than **60 seconds** (P-Q6). P0 showed the `.dop` written about 2.2 s after its
  export, so a margin of a few seconds would mark every fresh export as old; a real later edit
  made the `.dop` minutes newer. An edit made within a minute of the export is not marked.
- Known limits, to be stated in the user guide: copy tools that keep mtimes may make an old pair
  look current; a changed rating or label in the program also rewrites the `.dop` and so marks
  the export as old; a removed edit leaves no mark at all. Only viewing an image does not touch
  the `.dop` (P0).

### 2.6 Renaming and moving

- The edit file already follows its image through the companion list (U9b, ADR 0021). The
  profile's edit file suffix is added to the companion list automatically when it is not there
  (P-Q8), written into the list itself so that the Settings field shows what applies (P-Q15,
  §2.1.1).
- An export has its own name and is not a companion: renaming the original breaks the link by
  name, and the mark goes away. Whether exports follow a rename is P-Q8.

### 2.7 Capture One and programs that keep edits elsewhere

Some programs keep their edits outside the image's folder, in a session subfolder or in a
database of their own. A session subfolder can be described by the same patterns (a relative
subfolder); a database cannot, and such a program only gets the export rule. Capture One is not
part of the first steps (P-Q9): it is tested with the owner's files first, and added by an
amendment. Known in advance: since such edits do not lie beside the image, a rename or move in
RawStride breaks the editing program's own link to the image, so images are renamed and moved
before they are edited; a session works better than a database for this.

### 2.8 Metadata both ways with DxO PhotoLab

- **The program's setting "Synchronize metadata with XMP sidecar files" must be on.** With it off,
  the program keeps its own copy and can write it over RawStride's later changes (§1.1 row 7). The
  user guide says so, and the shipped DxO PhotoLab profile names the setting in Settings.
- With the setting on and ADR 0007 revision 26 done, ratings, labels, keywords and text go both
  ways for ARW sidecars and DNG files alike.
- **Rejects do not cross** (P-Q12, P-Q13): the program neither reads RawStride's `xmp:Rating` −1
  nor writes its own reject to XMP. A reject is made in RawStride; an image rejected in RawStride
  shows no rating in the program.
- Since revision 26 (P0b, done 2026-11-19) a change in RawStride reaches the program by
  itself; before it, only through the program's "read metadata from file" command.
- Fields the program adds by itself (Location Shown city, Image Creator name, `exif:DateTimeOriginal`
  in XMP) are kept by RawStride as any other value; the time is noted in ADR 0020.

## 3. What this costs [estimate, 2026-11-19, unmeasured]

| Part | Lines, tests included |
|---|---|
| Profiles in `settings.txt`, reading, writing, the DxO PhotoLab profile | 250–400 |
| The profile section in the Settings window | 250–400 |
| Matching patterns against a folder listing, the age rule | 250–400 |
| Marks in the contact sheet, the inspector rows | 200–350 |
| Original ↔ export in the preview, exports under their original | 300–500 |
| Texts, glossary, user guide | 100–200 |
| **Total** | **≈ 1,350–2,250**, about 5–8 tasks |

No new dependency.

## 4. Questions (answered by the owner, 2026-11-19; P-Q14–P-Q34 on 2026-12-03)

| # | Question | Answer |
|---|---|---|
| P-Q1 | **Form of a profile:** (a) built-in kinds only (DxO PhotoLab, later others, each in code); (b) name patterns with placeholders, edited by the user, with built-in filled-in profiles | (b): a new program needs no code; DxO PhotoLab ships filled in (as proposed) |
| P-Q2 | Is a profile a part of a program in the ADR 0019 list, or a list of its own? | A part of the program: the path is already there, and at most five programs means at most five profiles (as proposed) |
| P-Q3 | Where DxO PhotoLab's exports land and what they are called (same folder or subfolder, suffix) | **P0:** `{base}_DxO.jpg` in the image's folder with the owner's preset; the shipped profile uses it, confirmed by `xmpMM:PreservedFileName` (§2.1, §2.2) (as proposed) |
| P-Q4 | An export in the image's folder: its own cell as today, or shown under its original? | Under its original, with a View setting "Show Exports as Own Images" (off) (as proposed) |
| P-Q5 | The marks in the contact sheet: which, where, and are they on by default? | Three marks (edited, exported, export older than the edit) in a corner of the cell; on when a profile is active; a View setting to hide them (as proposed) |
| P-Q6 | The age rule: mtime of the edit file against the export, and its margin | **P0:** 60 s (§2.5). The alternative, remembering the edit file's time when the export is first seen, needs stored state and fits the catalog (ADR 0030) better (as proposed) |
| P-Q7 | Key and names for switching original ↔ export | Proposed in step P4, checked against the key map (U8) and the glossary (as proposed) |
| P-Q8 | Renaming and moving: the edit file suffix added to the companion list automatically? Do exports follow a rename or move? | Suffix added automatically; exports do not follow (they are the program's output), the lost link said in the rename dialog when exports exist (as proposed) |
| P-Q9 | Capture One in this ADR? | No: an amendment after a test with the owner's sessions (where edits and exports land, colour labels against XMP Label) (as proposed) |
| P-Q10 | Read the contents of edit files (for example to show the edit's settings)? | Never (§2.2) (as proposed) |
| P-Q11 | New edit files and exports seen without loading the folder again? | Through ADR 0026 F2–F3 when they are done; until then on "Load a folder again" (as proposed) |
| P-Q12 | Can the culling marks that RawStride writes (rating, label, reject) be read by DxO PhotoLab? | **P0:** rating and label yes, both ways (with the setting of §2.8 on); reject no, in neither direction (as proposed) |
| P-Q13 | Rejects between the programs: accept that they do not cross, or let RawStride write something the program reads (for example a reject also as a colour label or a keyword)? | Accept it: the reject is made in RawStride, and writing a second mark would break the owner's own label and keyword rules (as proposed) |
| P-Q14 | How does the shipped DxO PhotoLab profile get onto a program in the list: (a) a button in P2's profile section fills it in; (b) by itself, when the program's `.exe` has DxO PhotoLab's file name? | **Owner, 2026-12-03:** (a), as proposed: nothing is guessed from a file name, which a new version may change. P1 has the profile as data only |
| P-Q15 | How is the edit file suffix added to the companion list (P-Q8): (a) written into the list when the settings are read and saved, so the Settings field shows it; (b) added only when files are moved or deleted, the list unchanged? | **Owner, 2026-12-03:** (a), as proposed. A suffix removed from the field while its profile is active comes back; one left after its profile is removed stays in the list |
| P-Q16 | A pattern in the Settings window that breaks the rules, at Save: (a) Save greyed until it is fixed or emptied, the reason under the field; (b) saved without the bad rule? | **Owner, 2026-12-03:** (a), as proposed (§2.1.2) |
| P-Q17 | The DxO PhotoLab button (P-Q14): (a) one per program row, filling both fields over what they held; (b) the same, filling only empty fields? | **Owner, 2026-12-03:** (a), as proposed; Cancel undoes it |
| P-Q18 | Where the Settings window names DxO PhotoLab's setting "Synchronize metadata with XMP sidecar files" (§2.8): (a) under a row whose rules are exactly the shipped profile; (b) always under the button? | **Owner, 2026-12-03:** (a), as proposed |
| P-Q19 | The companion field on the page General: (a) shows the profile's suffix after Save (P-Q15), a note says so; (b) updated while the window is open? | **Owner, 2026-12-03:** (a), as proposed |
| P-Q20 | Where and how the marks are drawn in a cell | **Owner, 2026-12-03:** as proposed: at the right end of the label bar, in the contact sheet and the filmstrip; a pencil (edited), an arrow out of a box (exported), the arrow in the warning colour with a "!" (export older); a tooltip (§2.3.1) |
| P-Q21 | What counts as a match: case, the image itself, several profiles, RAW+JPEG pairs | **Owner, 2026-12-03:** as proposed: case ignored; never the image itself; the union over the profiles, the age per profile; each file of a pair matched on its own, both may show the same export (§2.3.1) |
| P-Q22 | The confirmation by `xmpMM:PreservedFileName` (§2.2): in P3, or in P4? | **Owner, 2026-12-03:** in P4, as proposed; P3 links by name only |
| P-Q23 | When the marks follow the disk: (a) the watcher also counts the edit file suffix; (b) only at Reload Folder | **Owner, 2026-12-03:** (a), as proposed; an export subfolder is not watched (§2.3.1) |
| P-Q24 | Where the inspector shows the matches | **Owner, 2026-12-03:** as proposed: a section Edits after Info, only while a profile is active (§2.3.1) |
| P-Q25 | The View setting of P-Q5: name and default | **Owner, 2026-12-03:** as proposed: Edit Marks on Thumbnails, on, `edit_marks` |
| P-Q26 | The confirmation by `xmpMM:PreservedFileName`: what links, what breaks a link, RAW+JPEG pairs | **Owner, 2026-12-03:** as proposed: the original's name confirms, no value or a failed read links by name, another name breaks the link; only the RAW of a pair keeps a DxO export (§2.3.2) |
| P-Q27 | Which exports are hidden under their original, and before the read | **Owner, 2026-12-03:** as proposed: only in the image's folder and only when confirmed; hidden by name until read, shown again when not confirmed; no original in the tab, no hiding (§2.3.2) |
| P-Q28 | The View setting of P-Q4: name, place and default | **Owner, 2026-12-03:** as proposed: Show Exports as Own Images, after Edit Marks on Thumbnails, off, `exports_as_images` |
| P-Q29 | Hidden exports and the count, marking, filter, sort, Delete, moves, Open in, the watcher | **Owner, 2026-12-03:** as proposed: all act on the shown images; an export left without its original is shown; a new export is hidden when listed (§2.3.2) |
| P-Q30 | The switch original ↔ export (P-Q7): name, key, how long it stays, what it shows | **Owner, 2026-12-03:** as proposed: Show Export, Shift+R, preview only, on while stepping, off when the preview closes; the status line names the export or says there is none; first program's export; both sides in the compare; ratings and the inspector stay on the original (§2.3.2) |
| P-Q31 | `latency.ps1` for P4 | **Owner, 2026-12-03:** as proposed: `s6/a1`, without and with the DxO PhotoLab profile, the median near the baseline |
| P-Q32 | P3's hand-check point 6 (a folder of about 2,000 images) | **Owner, 2026-12-03:** not checked; to `backlog.md`, since the owner has no such folder and culls before editing |
| P-Q33 | A folder opened on an export file hides it at once: which image becomes current? (found by the chain review of T417–T421) | **Owner, 2026-12-03:** as proposed: its original, also whenever the current image becomes a hidden export (§2.3.2) |
| P-Q34 | An export written again under the same name keeps its old picture (accepted in T421; made a task at the backlog sort after P4): what happens to a grey point set on the old picture? | **Owner, 2026-12-03:** the export is followed (T423 → T424); the grey point is dropped and the white balance goes back to the shot's, as at a step (§2.3.2) |

## 5. Steps

Each step ends with tests (GR11) and the owner's hand check; steps that change the preview also
with `latency.ps1`.

| Step | Content | Needs |
|---|---|---|
| ~~**P0**~~ | **Done 2026-11-19 (§1.1):** the owner's test in DxO PhotoLab, no code: images from several folders, ratings, labels and rejects, the export's folder and name, the `.dop` when only viewing, the program's XMP writing with its synchronisation off and on, ARW and DNG | ADR 0019 E2 (done) |
| ~~**P0b**~~ | **Done 2026-11-19, hand-checked by the owner the same day.** ADR 0007 revision 26 (the modification time, Q15, Q16; decided by the owner 2026-11-19): three tasks: T206 (`pw-ingest`, the import recognises a written file by its creation time) → T204 (the modification time) → T205 (Q15, Q16); needed for §2.8 | – |
| **P1** | Profiles in the settings: data, `settings.txt` lines, the shipped DxO PhotoLab profile, the companion suffix (P-Q8); two tasks, T409 → T410 (§2.1.1) | P0, P-Q1, P-Q2, P-Q14, P-Q15 |
| **P2** | The profile section in the Settings window; two tasks, T411 → T412 (§2.1.2) | P1, P-Q16–P-Q19 |
| **P3** | Matching when a folder is read; the marks in the contact sheet and the inspector; the age rule; four tasks, T413 → T414 → T415 → T416 (§2.3.1) | P1, P-Q20–P-Q25 |
| **P4** | Original ↔ export in the preview; exports under their original (P-Q4); the confirmation by `xmpMM:PreservedFileName` (P-Q22); `latency.ps1` (§2.3.2) | P3, P-Q26–P-Q32 |

Order: P0b first (done), then P1, P2, P3, P4; P2 and P3 may swap. Priority after the work already under way (ADR 0019
E4, ADR 0024 O1, ADR 0027 W1–W9), unless the owner places it otherwise.

**Placed in the step plan (owner, 2026-11-19):** last, after ADR 0027, in
[`adr-0018-0025-steps.md`](../tasks/plans/adr-0018-0025-steps.md) as order 10; the owner expects
to move it as the work goes on.

## 6. Not included

- Reading or changing edit files (P-Q10).
- Capture One and programs that keep edits in a database (P-Q9).
- Starting an export in the other program from RawStride.
- The catalog across folders and search (ADR 0030).

## 7. Consequences

- **ADR 0007:** revision 26 (from P0): a written file gets a new modification time; a flat
  `lr:hierarchicalSubject` and the rating percentages kept equal to RawStride's values.
- **ADR 0020:** DxO PhotoLab writes `exif:DateTimeOriginal` into XMP, which C2 reads before the
  embedded time.
- **ADR 0019:** each program in the list may carry a profile (P-Q2); §2.7 gets a pointer here.
- **ADR 0017:** the companion list gets the profile's suffix automatically (P-Q8); the View menu
  gets the settings of P-Q4 and P-Q5 and the switch of P-Q7.
- **ADR 0021:** the rename dialog tells when exports lose their link (P-Q8).
- **Settings and glossary:** the profile lines and the new texts.
- With no active profile nothing is matched or drawn, so V1–V8 are unchanged for a user without
  one.
