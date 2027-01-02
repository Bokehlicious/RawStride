# Known Limits Accepted for Good

Items of [`known-limits.md`](known-limits.md) that the owner accepted for good when an ADR's area
was gone through (`reviewing.md`, "Known limits after an ADR"). They are records of how RawStride
behaves and are not asked about again. One is read only when what it describes is seen in use; it
then becomes a task and is removed from here. Ordered by the same areas as `known-limits.md`
(moved here 2026-12-01; git history keeps where each was before).

## Metadata and the safe write (`pw-metadata`)

- **The camera's own value shows again after a clear.** *You notice:* you clear, for example, the stars, the copyright
  or the position of a RAW file together with another change, or clear one that you had set yourself; it is saved
  without a message, and the camera's value is then shown. *Details:* the value is in the RAW file, which is never
  written, and the sidecar cannot say that it is empty. The same with both writers, and before ADR 0032 H2. Cleared
  alone, with nothing in the sidecar, it is a failure with a message. (T733; accepted for good, 2027-01-02 (owner).)
- **Undo after X and another program's stars.** *You notice:* another program gives an image new stars in the
  same moment as you press X with moving to subfolders on; Ctrl+Z gives back the stars RawStride showed when you
  pressed X, not the other program's. Everything else that program saved is kept. (ADR 0032 Q-E39, T710;
  accepted for good, 2026-12-29 (owner).)
- **List entries in `Edit::Entries`** (**accepted for good, 2026-11-24**; reviewer and `/code-review` of T179, 2026-11-17; none is
  reached by T180's use):
  - *`same_value` compares list entries on the IIM prediction:* removing a keyword over 64 bytes
    and adding it cut to 64 bytes is no change and is lost without a notice (as for `Set`). Rare;
    a task if it is seen in use.
  - *Four blank tests:* `apply_entries` uses `trim()` for `add`, `Metadata::set` spaces only
    (`is_empty_text`), `iim::is_blank` spaces and NUL, `template.rs` its own `is_blank`; a
    NUL-only or tab-only entry is treated differently on each path. With the tidying below.
  - *Tidying:* the append rule repeats `template.rs`'s list Append (a shared helper);
    `entries_left_alone` works out afterwards what `apply_entries` skipped (one source would keep
    them in step); the separate empty-result branch beside the `Empty` fallback; `contains` in
    loops (quadratic, small at today's list sizes). U13 changed both files without it (T296,
    2026-11-23, removed the ingest template's modes and left this out on purpose; none of it
    became moot), so it waits for a task of its own (**kept** at the sort after U13c, 2026-11-23
    (owner)); none is reached from the window, whose list text is trimmed and has no empty
    entries.
  - *A comma in an entry* (chain review of T179 and T180; owner, ADR 0017 U12d-Q8): an entry
    with a comma ("Lund, Sweden") is split by the window's list text, so removing it removes
    nothing on the other images while the confirmation names it; a failed file of a batch can
    only be retried by making the change again. Known limits in ADR 0017; the comma needs another
    way to edit lists (since T108); a task if either is seen in use.
- **`ImageCheck`: a cleaner design** (**accepted for good, 2026-11-24**; `/code-review` of T177, 2026-11-17; for when `ImageCheck` is
  next changed): the stamp is part of the write, not of the release. A write-only hook (for
  example `ImageCheck::before_write`, called only by the safe write) would let `release` be the
  same for writes and moves, and `with_move_release` and the second closure could go.
- **A template file left in `.saving`** (**accepted for good, 2026-11-24**; T285's review, 2026-11-23): when ExifTool does not answer in time but writes the new file afterwards, `write_template_file` has already cleaned up, so the file (and the `.saving` subfolder of the templates' folder) stays. `.saving` is never listed among the templates, so nothing is loaded from it. A task only if it is seen in use.
- **Variables: the camera's tags in other groups** (**accepted for good, 2026-11-24**; T288's review, 2026-11-23; **kept** at the sort after U13b, 2026-11-23 (owner)): `{make}`, `{model}` and the date variables read `IFD0:Make`, `IFD0:Model` and Exif DateTimeOriginal (in the Exif IFD, otherwise in IFD0, as a Xiaomi DNG has it: T380, 2026-11-30). A RAW whose maker stores them elsewhere gives an empty `{make}` and `{model}` and no capture time (a date variable then fails that image). By ExifTool 13.64's tag list Panasonic RW2 has Make and Model in `IFD0`; where an RW2's DateTimeOriginal is was not seen, and no real file was checked. A task only if it is seen in use.
- **Variables: a structure's sub-field emptied by filling** (**accepted for good, 2026-11-24**; T288, accepted in its chain review, 2026-11-23; **kept** at the sort after U13b, 2026-11-23 (owner)): in a Set of a whole structure list from the metadata window (Location Shown, for example), a sub-field whose variable fills to nothing (`{make}` without a Make) is dropped from its entry, so that sub-field's old value leaves the entry too, as the window's Set replaces the whole list.
- **Variables: a Lang Alt inside a structure is not cleaned** (**accepted for good, 2026-11-24**; T288's review, owner 2026-11-23; **kept** at the sort after U13b, 2026-11-23 (owner)): a Lang Alt sub-field (Location Shown's Location Name, for example) whose `x-default` fills to nothing while another language has text keeps an empty `x-default` beside that language, and is written so. The metadata window's own Lang Alt fields send only `x-default`, so they are not affected (an empty one is no change). A task only if it is seen in use.
- **Variables: the §11 warnings count an escaped text** (**accepted for good, 2026-11-24**; T289, 2026-11-23; **kept** at the sort after U13b, 2026-11-23 (owner)): the metadata window's warnings look at the form's edits, where a text read from the file has its braces doubled (`variables::escape`), so an IIM length warning counts a keyword `{x}` from the file as the five bytes of `{{x}}`, and a typed text with its variables (`{date}`, not the date). A task only if a wrong warning is seen in use.
- **Variables: another program's brace in pasted text** (**accepted for good, 2026-11-24**; T289's review, 2026-11-23, ADR 0017 U13-Q9 amended; **kept** at the sort after U13b, 2026-11-23 (owner)): Paste All Fields counts as typing, for fields and for a structure list's shown sub-fields, so a text with another program's `{x}` copied and pasted is a variable error until it is written `{{x}}`. A text read from the file and left unchanged is kept as it is.
- **A position in a second Location Created entry can disappear.** *You notice:* after Apply to All
  Marked or Paste All Fields has changed an image's Location Created, coordinates that stood in its
  second or a later entry are gone. Only the first entry's position is kept, which is where the
  camera's is. It needs an image with several Location Created entries and coordinates in a later
  one, written by another program; the camera's own GPS tags are never changed. Nor does the
  catalog use a position that is only in a later entry (ADR 0007 §6.7, T546). (T544's review,
  2026-12-13; older than T544.) Accepted for good, 2026-12-13 (owner, at the sort after ADR 0028 L1).
- **Another position can show up when one is removed.** *You notice:* you empty an image's position
  and the image then shows a different one. It needs an image with several Location Created entries,
  written by another program: the first holding only a position, the next a position of its own. The
  emptied entry is dropped, so the next one counts as the image's. Emptying it again removes that
  one too. (T547's review, 2026-12-13.) Accepted for good, 2026-12-13 (owner, at the sort after ADR 0028 L1).
- **Other GPS details from another program stay.** *You notice:* after a position is changed or
  removed, another program still shows, for example, the GPS time or the compass direction that
  belonged to the old one. RawStride writes only latitude, longitude and altitude in XMP's GPS
  fields; `exif:GPSTimeStamp`, `exif:GPSImgDirection` and the others are left as they are. (T547,
  2026-12-13.) Accepted for good, 2026-12-13 (owner, at the sort after ADR 0028 L1).
- **A position with the compass letters first is not read.** *You notice:* the Position line says
  it cannot read "N59 E18" or "N 59.5 E 18.25", while "59N 18E" and "59.5, 18.25" are read. Typing
  the letters after the numbers, or putting a comma between the two, works. (T549's code, found in
  T551's code review, 2026-12-13.) Accepted for good, 2026-12-13 (owner, at the sort after ADR 0028 L1).
- **Other metadata work waits while positions are read for Apply to All Marked.** *You notice:*
  while the confirmation reads the other marked images' positions, other metadata, such as a newly
  selected image's fields or a rating, waits until the read is finished or cancelled, and a few
  more actions in that time can be refused because the queue is full. The read goes 50 images at a
  time; Cancel stops it after the current 50. Accepted by the owner, 2026-12-13 (ADR 0028 L1-Q5,
  T551's review). Accepted for good, 2026-12-13 (owner, at the sort after ADR 0028 L1).
- **A write to all marked images cannot be stopped.** *You notice:* once you press Write in the
  Apply to All Marked confirmation, the window shows "Writing … of …" and has no Cancel; every
  marked image is written. Cancel exists only before that, while the positions are read and in the
  confirmation itself. It has always been so; L1 did not change it. (The owner's hand check of
  ADR 0028 L1, 2026-12-13.) Accepted for good, 2026-12-13 (owner, at the sort after ADR 0028 L1).
- **A Location Created that cannot be read is replaced.** *You notice:* an image whose info panel
  says that Location Created could not be used has only the new place or position there after one is
  written. It needs a damaged value from another program. (T544 and T547's review, 2026-12-13.) Accepted for good, 2026-12-13 (owner, at the sort after ADR 0028 L1).
- **Images given a place earlier keep the camera's position in Location Created.** *You notice:* an
  image that an older RawStride gave a place, by a template, at an import or in the metadata
  window, has the camera's position stored as if you had set it. The position is the right one, but
  it counts as your own, not the camera's. *Details:* the file does not say who wrote it, so
  RawStride cannot tell them apart. (T553, 2026-12-13.) Accepted for good, 2026-12-13 (owner, at the sort after ADR 0028 L1).

## Delete to the Recycle Bin

- **A delete just under the Recycle Bin's size can still push older items out of it.**
  *You notice:* after a delete that RawStride let through, a few things deleted earlier are gone
  from the Recycle Bin. *Details:* the whole delete is compared with each drive's bin capacity
  (T623, ADR 0030 K-Q160), but the sum counts the files' sizes, while the bin also counts their
  space on disk and its own small file per item; what the bin already holds is not counted
  (owner, 2026-12-19, ADR 0030 K-Q175). Accepted for good, 2026-12-20 (owner, at the sort after ADR 0030 K9).
- **A sidecar made at the very moment of a delete can be left behind.** *You notice:* after a
  delete, an XMP or other sidecar that another program wrote into the folder during the delete is
  still there. *Details:* the delete keeps the folder's listing between images on NTFS (T612) and
  reads it again when the folder's modified time changes; a file made within the same clock tick
  (about 15 ms) after one of RawStride's own deletes does not change the stored time (ADR 0030
  K-Q167, owner, 2026-12-19). Nothing is lost; the file stays in the folder. Accepted for good, 2026-12-20 (owner, at the sort after ADR 0030 K9).
- **A disk lost in the middle of a large delete makes the end slow.** *You notice:* when the disk
  is disconnected while very many images are being deleted, the program is slow until every
  remaining image has failed. *Details:* each failed answer runs `mark_missing` and
  `is_catalog_offline`, one scan of the tabs per answer (ADR 0030 K-Q165, owner, 2026-12-19; left
  out of T615). Accepted for good, 2026-12-20 (owner, at the sort after ADR 0030 K9).

## Moves to `_rejected` and `_picked`

**Accepted for good, 2026-11-24** (owner, at the sort after ADR 0017's last step): every item below; not asked about again unless seen in use.

- **`relocate::companions`** (`/code-review` of T169, 2026-11-17; the moves are Windows only;
  until a Linux or macOS port):
  - *Case-sensitive file systems:* a file whose name differs from the image's only in case is
    skipped as if it were the image, so it does not move with the group.
  - *Links and read errors:* a sidecar that is a symbolic link or junction is not listed (it
    stays behind); one entry that cannot be read fails the whole listing.
- **From the review of T174** (`/code-review`, 2026-11-17; tidying the user does not see, and rare
  races a move's undo puts right):
  - *The undo's state lives in `main.rs`* (`MoveRun::Undo`, `UndoImage`) without unit tests,
    beside `Batch` in `moves.rs`; an `UndoRun` in `moves.rs` would make it testable. Also
    small: `forget_sort` after an undo clears every tab's sort, not only the listed tabs';
    `send_moves` builds the extension list each frame; the `tab.folder == None` branch in
    `undo_done` cannot run; `replace_tab_files` gives every tab of the active folder
    `ratings_ready` (their files and ratings are the active tab's).
  - *Left by T178* (its cold read): P then X within a frame moves the image to `_picked`
    though rejected (the Pick batch holds it); a RAW skipped (its reject write failed) while its
    JPG partner is sent goes along with the JPG to `_rejected`; a rating write whose answer
    never comes keeps its image's move waiting. From its review: a second P or X on an image
    whose move failed in the running batch is left out until that batch is done (`contains`
    holds it, since a failed answer may be a JPG its RAW partner moved along).
  - *Left by T183* (its cold read, 2026-11-17): a tab on `_rejected` or `_picked` made active
    while a batch runs is loaded again when the batch is done (its position, filter and
    inspector reset); a tab open on a `_rejected` folder that was deleted gives a listing error
    after every batch; an undo that partly fails is not pushed back, so its failed images can no
    longer be undone. From its review (`/code-review`, 2026-11-17): a move or a move back that
    fails and whose rollback also fails (files left in `_rejected` or `_picked`) relists neither
    that folder's tab nor the source tab when no other image of the folder succeeded
    (`relist_tabs` takes only the moved and restored images); the active `_rejected` tab loaded
    again (`load_active_tab`, `begin_load`) while a rating write of one of its images is in
    flight may show that rating as unread for a moment; `undo_done` forgets and follows every
    tab's sort twice when a `_rejected` or `_picked` tab is open, every finished batch with such a
    tab open re-sorts every tab (modification times read again), and `relist_tabs` resolves each
    folder with `same_folder` twice (its pre-check and `tabs_of_folder_mut`).
- **From the review of T170** (`/code-review`, 2026-11-17; not seen in the owner's hand check of
  U9b):
  - *A view core may open the file again between the release and the move:* the worker releases
    the image files one by one and then moves them; a render or prefetch in between opens a new
    session, and the move fails with "open in another program". The same gap exists before a
    safe write. If it is seen, a task holds the view cores' reopening of the group's files until
    the move's answer.
  - *The move's answer is text:* `Event::Moved` and `Event::MovedBack` carry `MoveError` as a
    `String`, so its `left` (files that could not be moved back) is lost for the undo list.
    ADR 0018 B-Q17 (owner, 2026-11-17): only the delete's answer gets a structured error now; the
    delete's `DeleteError` (T186) is the one to copy when the moves are next changed.

## Import: the template per shot (ADR 0026 F4)

- *A backup copy's lines repeat the destination's* (**accepted for good, 2026-11-24**; `/code-review` of T294, 2026-11-23, owner;
  **kept** at the sort after U13c, 2026-11-23 (owner)): the template is written to the destination copy and the backup copy, and each line of a
  failure or a notice names the file only (`file_name(target)`), so with a backup every notice
  (and every failure) shows twice, the same, and the two take two of the ten lines. A task only if
  it is seen in use.
- *The template is copied for each pooled write* (**accepted for good, 2026-11-24**; `/code-review` of T294, 2026-11-23, owner;
  **kept** at the sort after U13c, 2026-11-23 (owner)): with more than one write process,
  `submit_template` gives each job its own clone of the whole `TemplateFile` (up to 50 fields
  with lists) where an `Arc` would share one. Not measured; a task only if a large import is
  seen to slow down.
- *A template reader that stops while the import waits* (**accepted for good, 2026-11-24**; T295's review, 2026-11-23; **kept** at
  the sort after U13c, 2026-11-23 (owner)): when the template thread ends after it has taken the
  import's read at Start, no answer comes, and the dialog shows "Reading the metadata template…"
  with the form and Start greyed until the dialog is closed (closing drops the wait). The thread
  ends that way only on a panic, which the rules forbid; a task only if it is seen.
- *A template path that cannot be read back is not remembered* (**accepted for good, 2026-11-24**; T295's review, 2026-11-23;
  **kept** at the sort after U13c, 2026-11-23 (owner)): `import_template` is written to
  `settings.txt` only when the path reads back as it is (`parse_folder`), so a chosen file whose
  path is not valid Unicode or has spaces at an end is used while the program runs but is gone
  after a restart, without a notice. A file chosen in the open dialog has a full path, so this is
  rare.
- *A change for this import names the import's file, not the one loaded* (**accepted for good, 2026-11-24**; T298's review,
  2026-11-24; **kept** at the sort after T297 and T298, 2026-11-24 (owner)): when another file
  is loaded with Load… in the template window opened from the import dialog and Use for This
  Import is pressed, the row shows the import's own file as "{file} (changed for this import)",
  though the values came from the other file. This follows U13-Q21 (the row names the import's
  file); a task only if it confuses in use.
- *Edit… with a change for this import ignores what the load leaves out* (**accepted for good, 2026-11-24**; T298's review,
  2026-11-24; **kept** at the sort after T297 and T298, 2026-11-24 (owner)): the window is
  filled with `TemplateForm::load` of the template the form made at Use for This Import, and
  `load`'s list of what it could not put in the form is not shown. A field the form makes but
  cannot load back would be lost from the window without a notice; no such field is known, and
  tests cover file → form → template but not form → template → form for every field.

## Templates in the metadata window (ADR 0017 U13d)

Every item below **kept** at the sort after U13d (2026-11-24, owner); the first is a decision,
each of the others a task only if it is seen in use. **Accepted for good, 2026-11-24** (owner, at the sort after ADR 0017's last step): every item below; not asked about again unless seen in use. U13-Q24 stays as decided.

- *Load Template… and "Apply to {n} Marked"* (ADR 0017 U13-Q24, owner 2026-11-24; recorded at
  T300's Done): a loaded field counts as typed, so the batch follows the window's own rules
  (U12d-Q1): a list without + is replaced only on the window's image, while the other images get
  the entries the form added and lose those the window's image had; a list with + adds on every
  image. To replace whole lists on many images, the right-click menu's Apply Template is used.
- *A Location Created error after the first entry* (T300's review, 2026-11-24): Save as
  Template… saves only the first Location Created entry, but an error in any entry refuses it,
  and the error is named by its sub-field without the entry, as if it were in the first. A task
  only if it is seen in use.
- *Apply Template and moves* (T303's chain review, recorded at its Done, 2026-11-24): a move or
  delete of an image while a template batch still has it pending is not held back (moves wait
  only for rating writes); the write then fails and the image is listed as failed.
- *A stopped thread greys the submenu* (T303): a template thread or metadata worker that stops
  with Apply Template's request taken leaves the submenu greyed until the program restarts.
- *No undo* (T303): a template write, from the right-click menu or the import, has no undo.
- *Apply Template during an import* (T303): a template batch on a backup or `subst` tab of a
  running import may write a file the import is about to write.

## The metadata window's layout (ADR 0017 U10b)

(T278's brief and chain review, 2026-11-22; **kept** at the sort after ADR 0017 U10b, 2026-11-22
(owner): none was seen in the hand check, so each becomes a task only if it is noticed in use.)
**Accepted for good, 2026-11-24** (owner, at the sort after ADR 0017's last step): every item below; not asked about again unless seen in use.

- *The Paste button's count after a layout change:* when the layout is changed between Copy All
  Fields and Paste All Fields, the Paste button's tooltip still counts the copied items that are
  now hidden, while the paste skips them (U10b-Q4).
- *An older RawStride:* a version before T277 reading a `settings.txt` with the layout's lines
  gives one problem per line (unknown key) and drops the lines at its next save, so the layout
  is back to the default.
- *A hand-written order line* naming only some entries puts each left-out entry right after its
  default predecessor, which can move the named ones (`editor_section_order = licence` alone
  gives the default order); RawStride always writes every entry (T277's review).

## The key map (ADR 0017 U8)

(T279's review, 2026-11-22; **kept** at the sort after ADR 0017 U8, 2026-11-22 (owner): none was
seen in the hand check, so each becomes a task only if it is noticed in use.)
**Accepted for good, 2026-11-24** (owner, at the sort after ADR 0017's last step): every item below; not asked about again unless seen in use.

- *Alt+Tab can be given to an action:* the map refuses Tab and Shift+Tab (egui's focus) but not
  Alt+Tab, which Windows takes before RawStride sees it; such a key never acts.
- *A hand-written `keys.txt` with a clash:* the clashing line's action gets back those of its
  default keys that are free at that point, which can take a key a later line names; that line
  then clashes too (one problem each). A file RawStride saved never clashes.
- *Key names in the texts* (T280's review): a menu, hover text or label shows the arrows,
  Escape and `−` as symbols, every other key by egui's name ("PageUp", "Equals", "Backtick"),
  so a key the user gives may read less well than the defaults.
- *`keys.txt` is read only at start* (U8's hand check, kept by the owner at the sort): a
  `keys.txt` edited while RawStride runs is used only after a restart, and a later Save of a
  changed map on the page Keyboard Shortcuts writes the program's map over the hand edits. A
  Save that does not change the map leaves the file as it is (T281).
- *The heading row follows sideways one frame late* (T286, accepted when the task was written;
  **kept** at the sort after T286, 2026-11-23 (owner)):
  on the page Keyboard Shortcuts the heading row above the scroll area is shifted by the rows'
  horizontal offset of the last frame, so while scrolling sideways it lags the rows by one frame.

## The levels and the focus threshold (ADR 0027 W7)

- *A backend must stamp the values it was asked with* (**accepted for good, 2026-11-28**, W7's backlog sort): the view core judges a kept statistics entry, clipping map or focus map by its own `levels` or `threshold`, so a backend that returned `of_rgb8`'s `Levels::DEFAULT` at other levels would have the result asked again without end. The native backend and the test backends stamp them, and the `Backend` trait's doc says so.
- *The same image read twice after a change* (T357, accepted in W7's chain review; **accepted for good, 2026-11-28**, W7's backlog sort): while the preview reads the shown image again at the new levels, the inspector may read it too, since the preview's stale result does not count as fresh for it.
- *The EV histogram's left edge for R and B* (T359, accepted in W7's chain review; **accepted for good, 2026-11-28**, W7's backlog sort): the axis's 0 EV is the white level after the white balance, so for the red and blue channels its left edge (−E EV) differs from the counted deep-shadow level by the channel's white balance multiplier. Green, and the texts under the histogram, are exact.

## Correcting the capture time (ADR 0020)

- *Two bodies of the same model without an Exif serial number* (**accepted for good, 2026-12-01**; ADR 0020 C1-Q1, owner
  2026-11-29): `pw-raw` reads only Exif BodySerialNumber and DNG CameraSerialNumber, not the
  maker notes, so two Sony, Panasonic, Olympus/OM or Ricoh bodies of the same model are one
  camera in Info, the filter and C4's grouping. A task only if it is seen in use.
- *One body as two cameras* (**accepted for good, 2026-12-01**; ADR 0020 C1-Q4, owner 2026-11-29): a body that writes its serial
  number in one file type and not in another (for example RAW and not JPEG) is two values in
  the filter's Camera list.
- *An unreadable-date notice that mixes XMP and Exif* (**accepted for good, 2026-12-01**; T375's review, owner 2026-11-30): when
  the XMP time has no sub-seconds or no zone and the Exif field used in its place (C2-Q7) is
  malformed, Date Created gets no suggestion, and the notice shows the XMP time joined with the
  bad Exif text as read from Exif, also for a file without an Exif DateTimeOriginal. A task only
  if it is seen in use.
- *An XMP capture time written as a list* (**accepted for good, 2026-12-01**; T375's review, owner 2026-11-30): in a malformed XMP
  where `exif:DateTimeOriginal` is an array, the folder read takes the time, while the date
  variables and the Date Created suggestion keep the Exif time, so after T376 and T377 the sort
  and Info can differ from `{date}`. A task only if it is seen in use.
- *IIM Digital Creation Date* (**accepted for good, 2026-12-01**; ADR 0020 C3-Q10, owner 2026-11-30): a correction of the capture
  time leaves 2:62 and 2:63 (seen in TIFF files from Photoshop) as they are. A task only if it
  is seen in use.
- *Two RAWs sharing a sidecar* (**accepted for good, 2026-12-01**; ADR 0020 C3-Q16, owner 2026-11-30): of two RAWs with the same
  basename, `read_folder_values` gives the sidecar's time (and rating) to only one, while
  `read.rs` reads it for both. C4 leaves both out of a shift. A task only if it is seen in use.
- *Shifting back is not always an undo* (**accepted for good, 2026-12-01**; ADR 0020 §2.7, C3-Q17, owner 2026-11-30): for example a
  Date Created the user had already set to the right time is moved by the shift back. A task only
  if it is seen in use.
- *A shown time that cannot be shifted* (**accepted for good, 2026-12-01**; T381, owner 2026-11-30): a DNG whose only time is in its
  preview's Exif shows a time, and the write answers `NoCaptureTime`; the same for a malformed
  Exif time. An `exif:DateTimeOriginal` written as a list or with a qualifier is refused, as
  `Changed` or as unsupported. A task only if it is seen in use.
- *An XMP time without seconds* (**accepted for good, 2026-12-01**; ADR 0020 C3-Q22, owner 2026-11-30): a shift gives the Exif time
  its `:00`, and shifting back does not restore Exif's seconds; in a RAW's sidecar it gets `:00`
  and Exif's sub-seconds. A task only if it is seen in use.
- *A moved image shifted, then the move undone* (**accepted for good, 2026-12-01**; T387's review, owner 2026-12-01): a tab keeps the
  embedded times of files that left it, so an image moved out, shifted in its new folder and
  brought back by Undo may keep its old embedded time in the first tab until its folder is opened
  again. A task only if it is seen in use.
- *An old capture order in a tab not shown* (**accepted for good, 2026-12-01**; T390's chain review, owner 2026-12-01): a tab sorted by
  capture time is not shown, and Rating is chosen before the shift's batch ends; when Capture Time
  is chosen again, the tab keeps its old order until Capture Time is chosen once more. A task only
  if it is seen in use.
- *An old time in Adjust Capture Time while its read runs* (**accepted for good, 2026-12-01**; T388's review, owner 2026-12-01): a tab
  keeps its XMP capture times while Reload Folder or a tab change reads them again. The window
  opened before that read answers shows and keeps the old time; the write's check refuses the image
  ("changed since it was shown"), so no wrong time is written. A task only if it is seen in use.
- *Many left-out images in Adjust Capture Time* (**accepted for good, 2026-12-01**; T388's review, owner 2026-12-01): the images left
  out for a shared sidecar or an out-of-range date are listed by name without a limit and drawn
  every frame, so thousands of them may make the window slow (not measured). The summary after the
  batch draws all its lines every frame in the same way (T389). A task only if it is seen in use.
- *A summary replaced by the next one* (**accepted for good, 2026-12-01**; T389's review, owner 2026-12-01): a summary that waited
  behind the Adjust Capture Time window while a new batch was started there, or is shown while that
  batch runs, is replaced if that batch also ends in a summary, and the first one's Try Again is
  gone. A task only if it is seen in use.
- *A move or delete waiting for a long shift batch* (**accepted for good, 2026-12-01**; T386–T389's chain review, owner 2026-12-01): a
  move or delete of an image whose row is late in the batch waits until that row is written. A task
  only if it is seen in use.
- *A relative tab path after a shift* (**accepted for good, 2026-12-01**; T386–T389's chain review, owner 2026-12-01): when the current
  directory cannot be read, a tab with relative paths is not matched with the answers; an image's
  embedded time is read again when its folder is opened again, not on F5. A task only if it is seen
  in use.
- *An embedded read of a tab closed and opened again* (**accepted for good, 2026-12-01**; T386–T389's chain review, owner 2026-12-01):
  a read begun before the write, whose tab is closed and opened again before it answers, can give
  the old time. A task only if it is seen in use.
- *A read for each failed row* (**accepted for good, 2026-12-01**; T390's chain review, owner 2026-12-01): each row that was not written
  is read again once, also after its tab is closed. A task only if it is seen in use.
- *A failed reread after a shift* (**accepted for good, 2026-12-01**; T386–T389's chain review, owner 2026-12-01): it takes the tab's XMP
  time of the image away until the folder is read again. A task only if it is seen in use.
- *"Press F5" for a time already read again* (**accepted for good, 2026-12-01**; T386–T389's chain review, owner 2026-12-01): the
  summary's line for a `Changed` image asks for F5, though its times are read again after the answer.
  A task only if it is seen in use.
- *Undo Move during a shift batch* (**accepted for good, 2026-12-01**; C5's independent review, owner 2026-12-01): it does not wait for
  the images' rows not yet written, as a move and a delete do; those rows then fail because the file
  is gone from its path, and Try Again fails too. Nothing wrong is written; the same holds for a
  rating not yet written. A task only if it is seen in use.
- *Many waiting moves or deletes during a long batch* (**accepted for good, 2026-12-01**; C5's independent review, owner 2026-12-01): each
  looks through the batch's rows every frame (not measured). A task only if it is seen in use.
- *A camera unknown after a failed read* (**accepted for good, 2026-12-01**; C5's independent review, owner 2026-12-01; the race itself not
  verified): an embedded read that fails for a moment, for example while a safe write has renamed the
  file away, can put the image in "Unknown camera" in Adjust Capture Time until F5; the window shows
  the group. Info's reread after a shift can in the same way show an error until another image has
  been current or F5. A task only if it is seen in use.
- *"(corrected)" for a moment after a refused image* (**accepted for good, 2026-12-01**; T391's cold read, owner 2026-12-01): when another
  program changed the file, Info's read can come before the XMP reread, which waits behind the
  queued writes; until it comes the row can show the old XMP time. A task only if it is seen in use.
- *The capture-time batch's speed* (**accepted for good, 2026-12-01**; T392, owner 2026-12-01; not measured): at most 6 of its writes and
  rereads are unanswered, and the next rows are sent when the answers are taken, every 100 ms when
  nothing else draws the window; so at most about 60 images per second, and a write process can be
  idle for a moment. The owner approved C5's hand check, with a long batch on its list, on 2026-12-01.
  A task only if it is seen in use.
- *More than 6 for a while* (**accepted for good, 2026-12-01**; T392, owner 2026-12-01): rereads that a full queue refused do not count,
  so the batch fills up to 6 and they are sent on top of it later; the room in the queue can then be
  used up for a while. A task only if it is seen in use.

## Filter on text and metadata (ADR 0022)

- *A sidecar changed by another program* (**accepted for good, 2026-11-26**; ADR 0022 S2-Q6, owner 2026-11-25): the filter's values
  of a tab are read once and kept until its folder is listed again; only RawStride's own writes
  read them again (S2-Q5). A value another program writes is seen by the filter after F5 (Reload
  Folder) or when the folder is opened again. A task only if it is seen in use.
- *A late line of ExifTool's standard error* (**accepted for good, 2026-11-26**; T336's extra review, 2026-11-25): `ExifTool::execute`
  waits 2 ms for standard error after the answer; a line that comes later (a batch read's summary
  "N image files read", a "File not found") is given with the next command's answer. A read of
  many images then may give an image `"no answer for …"` instead of ExifTool's message, and a
  stale line may show in a later error text. The values read are not affected. Older than T336,
  seen more often with batch reads. A task only if it is seen in use.
- *An ExifTool message with `" - "` of its own* (**accepted for good, 2026-11-26**; T336, 2026-11-25): a batch read gives an image
  the standard error lines whose part after the first `" - "` is its path; a message whose own
  text has `" - "` before the path is not matched, and the image gets `"no answer for …"`
  instead. ExifTool's usual "Error: … - <path>" lines are matched. A task only if it is seen in
  use.
- *Two tabs of the same folder* (**accepted for good, 2026-11-26**; T337, 2026-11-26): each tab keeps its own filter values, so two
  tabs of one folder read the same files each. A task only if it is seen in use.
- *The Exif reads' order* (**accepted for good, 2026-11-26**; T337, 2026-11-26): the filter's Exif requests are queued in the capture
  reader's channel at once, so their order is fixed when they are queued; scrolling meanwhile
  does not move the newly visible images first. A task only if it is seen in use.
- *Values of other tabs* (**accepted for good, 2026-11-26**; T337, 2026-11-26): only the active tab's values are read; another tab's
  are read when it becomes active. A task only if it is seen in use.
- *The search's counts in every frame* (**accepted for good, 2026-11-26**; review of T341, 2026-11-26): while a search is active,
  the status line's counts (`star_label_list` and `search_counts`, with each file's rating under
  a star filter) are made again over all the tab's files in every frame drawn, in the contact
  sheet and the preview. A task only if it is seen in use (large folders). Seen in the hand check
  of S1–S3 (owner, 2026-11-26): a little slow, manageable. The same holds for the counts of an
  extended filter (T344, `filter_counts`) and, while the "Filter…" window is open, for each value
  list of an "is one of" row (`value_counts` over the tab's files in every frame).
- *The filter window's draft when the tab changes* (**accepted for good, 2026-11-26**; T344, 2026-11-26): when the active tab stops
  being the one the "Filter…" window was opened for (an import can open a tab while it is open),
  the window closes as Cancel and the rows typed in it are lost. Rare. A task only if it is seen
  in use.
- *An Exif answer looked up in the tab's files* (**accepted for good, 2026-11-26**; review of T344, 2026-11-26): while the active
  tab's filter needs Exif, each capture read's answer is looked up in the tab's file list to
  decide whether to refilter, so a large folder's Exif reads cost time that grows with the
  square of its size, spread over the frames. A task only if it is seen in use.
- *Exif reads queued for a value list* (**accepted for good, 2026-11-26**; T345, 2026-11-26): the "Filter…" window's value list on
  Camera or Lens queues the folder's Exif reads in the capture reader at once; closing the window
  cannot take them back, so they are read and kept. A task only if it is seen in use.
- *Ctrl+Shift+F while the search box has the keyboard* (**accepted for good, 2026-11-26**; T344 chain review, 2026-11-26): the key
  does nothing then, as Ctrl+F; the button or View ▸ Filter ▸ Filter… opens the window. A task
  only if it is seen in use.

## The check for a new version (ADR 0031 §9)

**Accepted for good, 2026-12-04** (owner, at the sort after ADR 0031 §9's hand check): every item
below; not asked about again unless seen in use.

- *The notice is not shown in the preview* (T432): the status bar's line "RawStride {version} is
  available." is drawn only in the main window; the preview's title line passes no notice, so a
  user who starts in the preview sees it when the preview closes.
- *A taken-over startup check closed with the window* (T432, intended): Help ▸ Check for Updates…
  while the startup check runs takes it over (UC-Q12); closing the window before its answer drops
  the result (UC-Q13), so no notice is shown and that day's startup check is used.

## Editor profiles (ADR 0029)

**Accepted for good, 2026-12-03** (owner, at the sort after ADR 0029 P4): every item below; not
asked about again unless seen in use.

- *The filter window counts hidden exports* (T420, 2026-12-03): the value lists of the filter
  window count every file of the tab, so the values of exports hidden under their original are
  among them. A task only if it is seen in use.
- *Delete Rejected Images judges partners over the whole folder* (T420, 2026-12-03): the hidden
  exports are left out of the images to delete, but `still_rejected` still checks a file's
  same-stem partners against all the tab's files. An export with its original's stem is not made
  by the shipped profile. A task only if it is seen in use.
- *A current image left on a hidden export* (T420, 2026-12-03): when nothing is shown, the
  current image may stay on a hidden export, and the commands that do not check that it is shown
  (Show in File Explorer, Hold Current Image) can act on it. A task only if it is seen in use.
- *A metadata window left on a hidden export* (T420, 2026-12-03): a metadata window open on an
  image that becomes hidden stays on it. A task only if it is seen in use.
- *An unreadable export* (T421, 2026-12-03): with Show Export on, an export that cannot be read
  gives the preview's ordinary error. A task only if it is seen in use.
- *The same export twice in the view core's list* (T421, 2026-12-03): with Show Exports as Own
  Images and Show Export on, an original and its export's own cell both map to the export's path,
  so the second copy is decoded again at a list change; that export's own cell also says "No
  export of this image; the original is shown." (it has no export of its own). A task only if it
  is seen in use.
- *A turn not seen on the shown export* (T421, 2026-12-03): Rotate Left or Right on the original
  is keyed by the original's path, so the shown export is not turned. A task only if it is seen in
  use.
- *R on a shown JPEG export* (T421, 2026-12-03): changes only the RAW/JPEG control; a JPEG is
  always shown as itself. A task only if it is seen in use.
- *Scrolling a folder of about 2,000 images with an editor profile active* (ADR 0029 P3's hand
  check point 6, moved to P4 and then to `backlog.md` by the owner, 2026-12-03): not checked, for
  the owner has no such folder outside subfolders and culls before editing, so a folder that
  large with a profile is not met in use. Taken up if it is.

**Accepted for good, 2026-12-03** (owner, at the sort after T424's hand check): the two items
below; not asked about again unless seen in use.

- *An export written again: the view waits for the new picture* (T423 chain review, 2026-12-03):
  `set_files_reloading` releases the changed export's view, session and statistics, so with Show
  Export on the preview is empty, its Histogram says "Reading …", and the current image's and the
  neighbours' renders under way are stopped, until the export is made again from disk. The old
  picture is not kept on screen meanwhile. A task only if it is seen in use.
- *An export written again that the preview does not follow* (T424, 2026-12-03): the preview and
  the compare's held side make an export again only when Show Export is on and its modification
  time read at a watch event differs. Not followed: an export's own entry with Show Exports as
  Own Images on and Show Export off (it keeps its old picture until Reload Folder); a rewrite that
  keeps its write time. An export in a subfolder of the image folder (`Exports\{base}.jpg`) is
  not watched, so it is followed only at the image folder's next watch event or at Reload Folder.
  If a watch event during the write already read the final time, the half-written picture (or the
  preview's ordinary error) stays until Reload Folder. A task only if it is seen in use.

**Accepted for good, 2026-12-14** (owner's decision K-Q151, ADR 0030 §5.9): the item below; not
asked about again unless seen in use.

- *The thumbnail and Shift+R can show different exports* (T572, 2026-12-14): with exports from
  several programs, the thumbnail shows the export of the first program whose export names the
  original, while Shift+R shows the first program's linked export. So when the first program's
  export is not confirmed and a later program's is, the thumbnail and the preview's Show Export
  show different files.

## The interface's look (ADR 0017 U19)

**Accepted for good, 2026-12-01** (owner, at the sort after U19): every item below; not asked about
again unless seen in use.

- *A check box's frame on its own fill* (T395's cold read, 2026-12-01): `field_border` is 2.8:1 in
  the dark theme and 2.6:1 in the light one on `inactive`; U19-Q3 asks for 3:1 on the panel, the
  card and a field, which it reaches. A task only if it is seen in use.
- *The Style Lab's border width 0.0* (T395, 2026-12-01): text fields, check boxes and radio buttons
  keep a frame of 1.0, as in a menu, and under the pointer, pressed and focused the accent's (T399);
  a fractional padding makes the key table's rows up to about a point off. Only in a debug build.
- *A slider's value box* (T400's cold read, 2026-12-01, from the code, not measured): egui's `Slider`
  makes its own row of 20 points, so since T395 its value box of 27 stands about 3.5 points low in
  Settings' grids and in the command bar (the thumbnail size, where the bar's first line grows as
  much). A task only if it is seen in use; one way is `show_value(false)` and a `DragValue` of its
  own.
- *A label over several lines before a button, and the filter's value list* (T400's cold read,
  2026-12-01): a wrapped template name in the import dialog stands about 5 points above a button
  after its last line (as before U19), and the value list's first check box stands above the
  centre of the drop-downs beside it. A task only if it is seen in use.
- *The cell under the pointer* (T396, 2026-12-01): as for the thumbnail buttons, egui reaches 5
  points into the gaps, and the light is a frame late when the sheet scrolls under a still
  pointer. A task only if it is seen in use.
- *A rejected cell's text* (T396's cold read, 2026-12-01): dimmed with its square it is 3.7:1,
  and 3.5:1 under the pointer (3.2:1 before U19), below 4.5:1; it has no contrast pair. A task
  only if it is seen in use.

## All Camera Data (ADR 0023 A2)

- *A file changed by another program while it is shown* (T370, accepted in the chain review 2026-11-29; **Accepted for good, 2026-11-29**, at ADR 0023's end): its All Camera Data rows stay as they were read until the image is shown anew or the folder is reloaded, as the histogram (U7c-Q3). RawStride's own writes are read again at once.

## TIFF files in the preview (ADR 0015)

- **A very large TIFF is refused.** *You notice:* the preview and the thumbnail say that the file needs
  more memory than the limit, also when the PC has it: 16-bit color over 477 megapixels, 8-bit
  gray over 1,073. As the held image of the compare, 16-bit color is refused from 119 megapixels, though
  the same image opens in the preview. A TIFF whose JPEG data is one single strip needs more: 477
  megapixels in color, 286 if it is progressive. (T702; accepted for good, 2026-12-25, owner.)

## The catalog and its search (ADR 0030 K1–K6)

**Accepted for good, 2026-12-10** (owner, at the sort after K6a's hand check): every item below;
not asked about again unless seen in use.

- **"Missing" for a moment during a move or delete.** *You notice:* during RawStride's own move
  or delete, a moved file's cell can show "Missing" until the batch takes it out of the tab.
  (T494.) A task only if seen in use.
- **Missing marks are not counted until F5.** *You notice:* images just marked "Missing" are not
  in "… not shown: their file is missing" or in the tab's total until F5. (T494.) A task only if
  seen in use.
- **A mark made while the catalog is off is not stored.** *You notice:* the image shows "Missing",
  but the catalog does not keep it; at the first F5 after the catalog is on, the image is listed,
  marked and stored again. (T494.) A task only if seen in use.
- **A mark the catalog could not store.** *You notice:* after a catalog write error in the Tasks
  list, a marked image is listed again after F5 and is stored only when it is shown again. (T494.)
  A task only if seen in use.
- **A new Missing image is counted later.** *You notice:* an image just marked "Missing" in a
  catalog tab is counted on the page only after the catalog has stored it and Settings is opened
  again. *Details:* the page reads its counts when Settings opens. (T494; part of K-Q77's hand
  check.) A task only if seen in use.
- **A missing image counted as a plain failure.** *You notice:* the summary after Apply to All
  Marked or a template counts an image whose file is gone as failed, without saying it is
  missing. (T495.) A task only if seen in use.
- **Writes already on their way.** *You notice:* a rating or other write sent before the image was
  marked "Missing" is still tried, and fails with its own text in the status line and the Tasks
  list. (T495.) A task only if seen in use.
- **A disk without a drive letter.** *You notice:* a folder on a disk that is only mounted in a
  folder is refused as a catalog folder, with a text that asks for a drive letter in Windows' Disk
  Management. *Details:* `PlaceRefusal::NoLetter` in `catalog_place`. (T456; **Accepted for good,
  2026-12-12**, ADR 0030 K-Q121.)

**Accepted for good, 2026-12-12** (owner, at the sort after K6's last hand check): every item
under the headings below; not asked about again unless seen in use.

### Searching and filtering in a catalog tab

- **A search of very many short words fails.** *You notice:* a search with about 1,000 or more
  words of one or two letters shows an SQL error, where a folder tab searches. *Details:* the
  expression depth limit. (Review of T453, 2026-12-05; not run.)
- **Only the first value of some list fields.** *You notice:* a filter on the second value of a
  Headline, City, Country or Location (or of a Title, Description or Copyright Notice stored as a
  plain list, not in languages) finds the image in a folder tab but not in a catalog tab.
  *Details:* the catalog keeps one value of these (K3, `catalog_values.rs`), a folder tab every
  value. (T472, 2026-12-08.) A task only if seen in use.
- **Unreadable images have no file type.** *You notice:* a File Type filter in a catalog tab does
  not find an image the catalog could not read. *Details:* the catalog stores no file type for it;
  a folder tab takes the type from the path. (T474.) A task only if seen in use.
- **No folder name in the filmstrip.** *You notice:* a catalog tab's contact sheet names each
  image's folder, its filmstrip does not. (T477.) A task only if seen in use.
- **Offline folders with the same name.** *You notice:* in a catalog tab's contact sheet, images on
  disks not connected can show the same folder name though they lie in different folders.
  *Details:* three cases are not told apart: the same folder on two disks (the catalog's `known`
  holds no disk name); `2019` at a disk's top and `Backup\2019` (`list_names` leaves out a folder
  without a parent); and an offline folder and a connected one of the same name (named separately
  in `folder_labels`). (T526.) A task only if seen in use.
- **Offline images fill the list.** *You notice:* a catalog tab's 10,000 newest images count the
  offline ones too, so connected images can be left out of a large list. *Details:* one limit for
  both (K-Q94, K-Q97). (T529.) A task only if seen in use.
- **Edits and exports follow the catalog's last check.** *You notice:* an edit file or export
  made, written again or deleted while a catalog tab is open changes the marks, Edits and Shift+R
  only after the catalog has checked the folder and the tab is reloaded (F5); until then Shift+R
  on an image whose export was deleted shows an error. *Details:* a consequence of K-Q140 and
  K-Q149. (T568, T569, **Accepted for good, 2026-12-14**.)
- **A changed editor profile needs Update Catalog.** *You notice:* after a change to an editor
  profile in Settings, such as a new program or another file name pattern, a catalog tab shows
  the new edits and exports only after Catalog ▸ Update Catalog and F5. *Details:* a consequence
  of K-Q139; Settings ▸ Catalog says so. (T569, **Accepted for good, 2026-12-14**.)
- **An export in a hidden folder is not tied to its original.** *You notice:* in a catalog tab an
  image whose export lies in a hidden or system subfolder, or in a folder outside the catalog
  folders, has no export mark, while a folder tab finds one in a hidden subfolder. *Details:* the
  catalog's listing does not enter such folders (K-Q138). (T563, **Accepted for good, 2026-12-14**.)
- **An export shows beside its original after its folder changed case.** *You notice:* when the
  export's subfolder is renamed only in upper and lower case (`Exports` to `exports`), a catalog
  tab can show the export as an image of its own. *Details:* the catalog compares the names
  exactly, until the original's links are counted again. (T566's review, T569, **Accepted for good, 2026-12-14**.)
- **The value lists in "Filter…" lag behind.** *You notice:* after a keyword or text write in
  RawStride, Update Catalog or a removed catalog folder, the catalog's value lists in "Filter…"
  show the change only after the next search, F5, turning the catalog off and on, or "Filter…" in a
  catalog tab of another folder, month or selection (T540). The value lists in the window of a
  collection lag behind in the same way (T674, 2026-12-23). *Details:*
  kept until a query answer, as a catalog tab's hits (K-Q56). (T478.) A task only if seen in use.
- **A picked value shows `(0)` for a moment.** *You notice:* until the catalog's counts come, or
  after an error, a picked value is listed with the count 0, as in a folder tab before its reads.
  (T478's independent review.) A task only if seen in use.
- **"Showing … of … images" lags behind.** *You notice:* the listed and found counts stay as the
  last search gave them after a refilter in the tab, a rating that takes an image out, a move or
  delete, or a failed search; during a new search "Searching the catalog…" stands beside the old
  count. (T483, K-Q59.) A task only if seen in use.
- **The next hits past 10,000 come only with F5.** *You notice:* in a catalog tab capped at 10,000
  hits (the newest by capture time, whatever the sort, K-Q94), a rating or label that takes images
  out of the tab's star or label filter does not bring in the next newest hits until F5. (T483;
  brought up to date by T497.) A task only if seen in use.
- **Very large searches are slow.** *You notice:* a catalog tab with over 250,000 hits takes 1.13 s,
  over the 1 s limit. *Details:* the count and hits statements read every hit, and the hits
  statement looks up each hit's normalized name also when it sorts by another field. (T487,
  accepted by the owner 2026-12-08, ADR 0030 §5.5.) All Photos' query on 250,000 images took
  1.066 s (T497), measured only sorted by Capture Date, newest first; the other sorts first keep
  the newest 10,000 and then sort them, which is not measured. A task only if seen in use.
- **An ö written as two characters.** *You notice:* a text whose ö (or å, ä, é) was saved by
  another program as a letter followed by a separate accent mark is found by a search for "o" but
  not for "ö", in a folder tab and a catalog tab alike. *Details:* `normalized_text` does not
  normalise Unicode forms (NFC/NFD). (Chain review of T451–T454, 2026-12-05; moved from the step
  plan when K5's items were removed, 2026-12-10.) A task only if seen in use.

### Rating, moving and deleting in a catalog tab

- **Shift+End over All Photos takes a moment.** *You notice:* in an All Photos tab of 500,000
  images, a Shift move that marks hundreds of thousands of images (Shift+End from the top) takes
  longer than a move of a row or a page. *Details:* the marking is kept image by image, exactly as
  before, since the commands act on it; T625's timing test printed 29.7 ms for Shift+End from the
  top (Intel Core i7-9700K, release build, drawn without the GPU). Accepted by the owner,
  2026-12-20 (ADR 0030 K-Q126, T625's cold read).

- **An old rating or turn after a quick new search.** *You notice:* a rating or turn just made in
  a catalog tab shows its old value if the search is changed within a few seconds, before the
  catalog has stored the write. (T480, owner 2026-12-07.) A task only if seen in use.
- **A moved or deleted file comes back as unreadable.** *You notice:* right after a move or delete,
  a search can list the file again, shown as unreadable, until F5. *Details:* a query sent before
  the move or delete, or answered before the catalog stored it. (T481.) A task only if seen in
  use.
- **Undo Move does not bring the file back into the tab.** *You notice:* a file moved back by Undo
  Move shows in the catalog tab only after F5. (T481, K-Q64.) Accepted by K-Q64.
- **Two connected disks with the same id.** *You notice:* a command on an image of such a disk is
  refused with "Volume not connected.", though the preview says the disk is not unique. *Details:*
  one refusal text (K-Q110). (T529.) A task only if seen in use.
- **A delete of many thousand images takes minutes.** *You notice:* deleting 10,000 images takes
  about 6 minutes, and the confirmation takes about 17 seconds to appear. *Details:* Windows'
  Recycle Bin takes about 36 ms per image; RawStride's own work is a small part (T616's
  measurement, 2026-12-19). Accepted with no limit (ADR 0030 K-Q172, owner, 2026-12-19); T613 and
  its hand check confirm it on 20,000, and a task follows only if it is too slow in use.
- **A key over marked images waits while you are in another tab.** *You notice:* you press a
  rating, label or turn key over many marked images in a catalog tab and switch to another tab
  before "Reading the ratings of the marked images" has finished; nothing happens until you come
  back to that tab. Closing the tab drops the command with "The search changed before the command
  could run." *Details:* the values are fetched and the command run only for the active tab
  (`send_catalog_details`, `finish_catalog_commands`). (T607's review, 2026-12-19.) Accepted for good, 2026-12-20 (owner, at the sort after ADR 0030 K9).
- **A marked image that has left the catalog is skipped without a word.** *You notice:* a key
  over marked images in a catalog tab does not change an image that was removed from the catalog
  after the search, and nothing says so. *Details:* its details answer was `None`; the row stays
  listed until the next search (T607, point 2), and `finish_catalog_commands` leaves it out.
  (T607's review, 2026-12-19.) Accepted for good, 2026-12-20 (owner, at the sort after ADR 0030 K9).
- **No note that an export is unchanged after a turn that waited.** *You notice:* turning many
  marked images in a catalog tab, whose cells show their exports, gives no note that the exports
  themselves are not turned, when the turn first had to wait for the images' values. *Details:*
  `rotate_paths` gets `all_writable = false` from `finish_catalog_commands`, so
  `rotated_export_unchanged_text` is not shown. (T607's review, 2026-12-19.) Accepted for good, 2026-12-20 (owner, at the sort after ADR 0030 K9).

### When the catalog is behind the disk

- **Changes made outside RawStride.** *You notice:* a change made in another program reaches a
  catalog tab only at F5 or a new search. A file deleted outside shows "Missing" in its cell and
  in the preview once its thumbnail or preview cannot be read, and is left out after F5. (T480,
  K-Q56; T494.) Accepted by K-Q56.
- **A move that failed halfway.** *You notice:* the catalog still has the files at the old place,
  and not the ones that reached the new place, until the next change check marks the old ones
  Missing and reads the new ones. *Details:* the answer's error is a text, so the files left at the
  new place are not known. (T468's review, 2026-12-07; kept at the sort after K4.) A task only if
  seen in use.
- **An image opened with a path in another case.** *You notice:* for an image opened with a path
  spelled in another case than the disk's (for example from the command line), a write is not
  passed to the catalog, and a removed or moved file stays in it, until the next change check.
  *Details:* the index's `exact_local_file` refuses the path. (T468's review.) A task only if seen
  in use.
- **The first minute after a disk is plugged in.** *You notice:* for up to 60 s after a disk is
  plugged in or gets another letter, writes on it are not passed to the catalog; the next change
  check reads them. *Details:* the cache of connected catalog folders. (T468's review.) A task only
  if seen in use.
- **A move or delete while the catalog cannot follow.** *You notice:* a file moved or deleted while
  the catalog is off, in another RawStride window, or just before closing stays in the catalog as
  Missing until Remove from Catalog… takes it out. (T468's review.) A task only if seen in
  use.
- **More than about 1,000 smart collections in one group.** *You notice:* the group's tab shows an error instead of
  images; the collections' own tabs work. *Details:* one search asks for all of them, and SQLite limits how deep it
  can be. Never a part of the images. (T720's extra review.) A task only if seen in use.
- **A smart collection's folder when RawStride is closed in the moment the folder is renamed.** *You notice:*
  the collection finds nothing there, and its window says that the folder was not found; choose the
  folder again. *Details:* the folder can get its new name after RawStride has stopped listening
  (K-Q220, accepted by the owner). A task only if seen in use.
- **A disk connected while a catalog tab is open.** *You notice:* its images stay offline in the
  tab until F5, a new search, filter or sort, or a click on the tab's entry in the library.
  *Details:* no drive change runs a tab's query again (K-Q111). (T525.) A task only if seen in use.
- **A catalog tab while comparing.** *You notice:* with the compare view open, a refreshed list
  (a rating that no longer fits the filter, a disk taken out, a folder moved by Locate Folder…, a
  disk moved by This Volume Moved to…) shows only when the compare is closed; a disk connected
  again shows at once if one of the two images is on it. *Details:* `catalog_answer_action`.
  (T528, T533, T538.) A task only if seen in use.
- **A disk given a new name.** *You notice:* the Folder row of an offline image shows the disk's
  old name until the tab's query runs again. *Details:* the name travels with the query
  (`CatalogFiles.disk_names`). (T528.) A task only if seen in use.
- **A folder that was briefly unreadable.** *You notice:* for up to 60 s, changes in that folder
  are not followed by the catalog. *Details:* the failed lookup of its catalog place is kept in the
  cache of places; no folder check starts meanwhile. (T469's review, 2026-12-07.) A task only if
  seen in use.
- **A folder with a file that cannot be read.** *You notice:* the catalog does not follow changes
  in that folder (no marks, no notice) until the next change check, which reports the folder as
  unreadable. *Details:* `list_folder` fails for the whole folder. Not covered by a test. (T469's
  review.) A task only if seen in use.
- **Locate Folder… refuses the right folder.** *You notice:* "None of the catalog's images were
  found", although the folder holds a few of them. *Details:* at most 200 of the folder's images,
  spread over the whole list, are looked for (`LOCATE_SAMPLE`). (T532, T533.) A task only if seen
  in use.
- **Locate Folder… accepts a wrong folder.** *You notice:* a folder that holds a file with the
  name and size of one of the images, for example a copy on the same disk, is accepted, and the
  images not in it are marked Missing. The way back: rename that folder outside RawStride; the row
  is "(not found)" again, and Locate Folder… can be used once more. (T533.) Accepted by K-Q117.
- **This Volume Moved to… is missing after a disk is taken out.** *You notice:* a disk taken out
  while RawStride runs is shown as not connected, and has the command, only after Refresh in the
  Catalog section's menu or F5 over the left column. (T538.) A task only if seen in use.
- **This Volume Moved to… refuses the right disk.** *You notice:* "None of the catalog's images
  from the old disk … were found", although the disk holds images from the old one. *Details:*
  either every catalog folder has another path on the new disk (the way out: put a folder with
  many of the images where it was), or the disk holds only a few of them: at most 200 images,
  spread over the whole disk, are looked for. (T537, T538.) A task only if seen in use.
- **This Volume Moved to… accepts a wrong disk.** *You notice:* a disk that holds some of the
  images, for example a backup, can be confirmed, and the images not on it are marked Missing.
  The way back: disconnect that disk, press Refresh in the Catalog section and use the command on
  its row. A disk that cannot be disconnected (an internal one) has no such way back: its catalog
  folders are removed in Settings and the right disk's are added again, which reads the images
  again and loses Last Import. (T538.) Accepted by K-Q119.
- **Every image is read again after This Volume Moved to….** *You notice:* the catalog reads the
  whole disk again when the copy did not keep the files' times, or when the new disk's file
  system keeps them less exactly (exFAT). (T538.) Accepted by K-Q120.
- **An import before This Volume Moved to….** *You notice:* images an import placed on the new
  disk before the command was used are in the catalog but not in Last Import. *Details:* the
  change check finds them. (T538.) A task only if seen in use.
- **A folder moved while the catalog opens.** *You notice:* a folder moved or deleted while the
  catalog is opening is recorded as missing files and new files, not as a move (as with the
  catalog off). (T486.) A task only if seen in use.
- **An imported subfolder spelled in another case.** *You notice:* when an import names a
  subfolder (`Wedding`) that already exists on the disk in another case (`wedding`), the catalog
  shows the import's spelling until the next Update Catalog. (T465's review, 2026-12-06.) A task
  only if seen in use.
- **A narrowed catalog folder is read again.** *You notice:* a catalog folder replaced by a folder
  inside it (`A` by `A\x`) makes the catalog read the images under `A\x` again. *Details:* the old
  folder is removed before the new one is added. (T458 point 1, 2026-12-06; said at K2's hand
  check.)
- **A file back while the filmstrip is hidden.** *You notice:* in a catalog tab with the filmstrip
  hidden, the preview of an image marked Missing whose file is back keeps saying "Missing" until a
  write on it or F5. *Details:* the mark goes when the image's thumbnail is made in the contact sheet
  or the filmstrip (K-Q106); `preview_missing` only sets marks. (T520,
  2026-12-11.) A task only if seen in use.

### The library's Catalog section

- **Rows open again after Show Folder in Catalog.** *You notice:* after Show Folder in Catalog
  with the library's Catalog section closed or the left column hidden, the rows above the folder
  open again each time the library's list is read anew (after an import, for example), and the
  library scrolls to the folder when the section is next shown. *Details:* the scroll request is
  kept until the folder's row is drawn, and each new answer of the library's rows opens its rows
  above again (T626's review, 2026-12-20). Accepted for good, 2026-12-20 (owner, after K9b's hand
  check).
- **A removed folder that comes back during the same update.** *You notice:* a folder you took out
  with Remove from Catalog… while the catalog was being updated, and that comes back on the disk
  before the update ends, has its images in the catalog again only after the next update, and no
  longer in Last Import. *Details:* the folder is removed at once, without waiting for the update
  (T666). Accepted for good, 2026-12-22 (owner, ADR 0030 K-Q178).
- **Many folders on a slow disk.** *You notice:* with thousands of catalog folders on a slow or
  sleeping disk, the Catalog section, and a value list or a search asked for just then, may come
  later than before. *Details:* RawStride looks once at the disk for each folder, to mark those
  that are gone, on the thread that also answers searches: 0.18 s for 5,000 folders on an SSD
  with a warm cache; not measured on a hard disk (T663). Accepted for good, 2026-12-22 (owner,
  after the hand check of T663 and T666).

### Settings ▸ Catalog

- **Disk names and letters for a new catalog.** *You notice:* after Start a New Catalog…, or a
  Save that turns the catalog on, the disk rows get their label and letter only when Settings is
  opened again or at the next start. *Details:* `see_volumes` is called when the Settings window
  opens. (T458's independent review.) A task only if seen in use.
- **Settings opened again before a save is written.** *You notice:* a folder saved a moment ago is
  missing from the list; adding it again gives a write error in the Tasks list. Harmless.
  (T458's independent review.) A task only if seen in use.
- **The page's Missing count while it is open.** *You notice:* an image found again (K-Q106) or
  marked Missing while Settings ▸ Catalog is open changes the page's Missing count only when the
  page is opened again; the library's count follows at once. *Details:* the counts come from
  `refresh_catalog_page`, which runs only when the page opens. (T520, 2026-12-11.) A task only if
  seen in use.
- **"The editor profiles have changed" stays while Settings is open.** *You notice:* the line on
  the page Catalog stays after a check of the catalog folders finishes while Settings is open; it
  goes the next time Settings is opened. A profile changed on the page External Programs shows
  the line only after Save and the next opening. *Details:* the line is set where
  `refresh_catalog_page` runs, as the counts are. (T565, **Accepted for good, 2026-12-14**.)
- **A slow page with a large catalog.** *You notice:* the Catalog page may be slow to open, and
  after each add, remove or Start a New Catalog…, with a large catalog. *Details:*
  `refresh_catalog_page` counts every image per catalog folder (`root_counts`) on the window
  thread; the query took 0.2 s on a copy of a catalog of 258,000 images, and 1.6 s when the file
  was not in Windows' cache (2026-12-14). (T464's review, **Accepted for good, 2026-12-14**.)

### Updating the catalog

- **Nothing shows while the missing thumbnails are counted.** *You notice:* after Catalog ▸
  Update Catalog has finished, a few seconds can pass before the thumbnails' progress appears, and
  nothing in the Tasks area says that the catalog is still working. *Details:* the count of the
  missing thumbnails runs on a thread of its own after the change check; `progress()` is `None`
  until a fill starts, and no progress shows at all when nothing is missing. (T570, **Accepted for
  good, 2026-12-14**, owner, at the sort after T570's hand check.)

### Starting RawStride and upgrading the catalog

- **A thumbnails file in use at start.** *You notice:* when another program holds
  `thumbnails.sqlite` as RawStride starts, the catalog makes and keeps no thumbnails until the
  next start; the Tasks list shows the thumbnails' usual failure line once per run of the fill, without
  saying that the file is in use. *Details:* the writer keeps the file and does not try again within the session
  (K-Q102, T521, 2026-12-11). A task only if seen in use.
- **An older RawStride cannot open the catalog.** *You notice:* after this version has been
  started with the catalog on, an older one says that the catalog was made by a newer version and
  leaves it untouched; its catalog cannot be used. *Details:* the catalog's schema is 6 (T548, T562),
  and every older version refuses a newer schema. (T548, 2026-12-13.) Accepted for good, 2026-12-13 (owner, at the sort after ADR 0028 L1).
- **A few RAW files lack their position in the catalog.** *You notice:* nothing yet, as the catalog's
  positions are not shown or searched. A RAW file can lack its position there until it changes or
  Catalog ▸ Read Every Image Again… is used. *Details:* a RAW file read before T546 whose only
  position is in Location Created of the XMP inside the file, written by another program. The old
  read looked only in the sidecar, and schema 5 marks only images with a stored position; marking
  every RAW file without one would read most of them again. (T548's independent review; accepted by
  the owner, 2026-12-13.) Looked at again when the catalog's positions are first used. Accepted for good, 2026-12-13 (owner, at the sort after ADR 0028 L1).
- **An image that could not be read in the new read loses its values in the catalog.** *You
  notice:* after the upgrade, an image with a position is found only by its file name, and the Tasks
  list has said that it could not be read. The file itself is not touched. Catalog ▸ Read Every
  Image Again… puts it right. *Details:* as for any changed image (ADR 0030 K-Q35), but here once
  for unchanged images too. (T548's independent review; accepted by the owner, 2026-12-13.) Accepted for good, 2026-12-13 (owner, at the sort after ADR 0028 L1).

### Importing in Catalog

- **An import gets no folder tab when the catalog fails during it.** *You notice:* you import in
  Catalog into a catalog folder, and the catalog stops working while the import runs; the images
  are copied but no folder tab shows them, and when the import ends RawStride shows Folders
  without the import's folder open. Open the folder to see them. *Details:* the switch is held
  during an import, so Catalog stays shown and `import_placed` keeps its Catalog branch
  (`import_in_catalog`); after `Done`, `follow_library_mode` shows Folders. ADR 0030 K-Q129 and
  T622 point 4 cover only the catalog turned off in Settings, which shows Folders at once. (T622's
  review, 2026-12-19.) Accepted for good, 2026-12-20 (owner, at the sort after ADR 0030 K9).

## The Map view (ADR 0028 L3, L5)

- **The pointer is a four-arrow cross while images are dragged onto the map.** *You notice:*
  while you drag images from the filmstrip under the map, the pointer is Windows' move pointer
  (four arrows), not a grabbing hand. *Details:* RawStride asks for a grabbing hand, which Windows
  does not have, and the window library shows its move pointer instead (T596). Accepted for good,
  2026-12-18 (owner, in L5's hand check).
- **Remove Position is grey for a moment.** *You notice:* right after a right-click on the map
  or its filmstrip that changes the current image, Remove Position cannot be chosen until the
  image's position has been read; it then becomes available in the open menu. From T594.
  Accepted for good, 2026-12-18 (owner, at the sort after ADR 0028 L5).

- **A click on a very large cluster can take one frame too long.** *You notice:* clicking a
  cluster of several thousand images may make the map stutter for a moment as they are marked.
  *Details:* T580 measured, without the GPU's time, a release frame of 21–22 ms when a cluster of
  3,780 is chosen in a tab of 10,000 hits, above a 60 Hz frame's 16 ms; every other measured frame
  stayed below 16 ms and the map opened in 33 ms (limit 1 s). It did not feel slow in L3's hand
  check (ADR 0028 L-Q22). (T580 review, 2026-12-16.) Accepted for good, 2026-12-16 (owner, at the
  sort after ADR 0028 L3).
- **The map's menu closes by itself for a moment's change.** *You notice:* a right-click menu
  open on the map closes on its own when the tab's images, their order or a position changes
  while it is open, for example while a folder's positions are still being read; a new
  right-click opens it again once the map has caught up (under 1 s at 500,000 images).
  *Details:* while the clusters are built again a right-click opens no menu (ADR 0028 L-Q22),
  and T618 also closes a menu already open then; no image is marked or written by it. Accepted
  for good, 2026-12-20 (owner, in T618's review).

## Match GPX Track (ADR 0028 L7)

- **Pins missing on the map while positions are written.** *You notice:* while Match GPX Track
  writes its positions, the images of a folder you open meanwhile are not on the map until the
  writing is done. *Details:* positions and IPTC values are not read for any tab while the
  positions are written, as for Set Position for Marked, but a run can take longer.
  (ADR 0028 L7-Q48, owner, 2026-12-24.)
  Accepted for good, 2026-12-26.
- **An old position back in Location Created.** *You notice:* you have unsaved changes in the
  metadata window for an image that gets its position from the track meanwhile; when you then save a
  change in Location Created, the old position can be there again. *Details:* the window saves the
  field as it was read. The position that RawStride uses first stays right.
  (ADR 0028 L7-Q43, owner, 2026-12-24.)
  Accepted for good, 2026-12-26.
- **Remove Position grey after F5 during the writing.** *You notice:* you press F5, or open the
  folder again, while the positions are written; Mark Written Images then marks the right images, but
  Remove Position cannot be chosen for several of them. Open the map once, with T, and it can.
  *Details:* both empty what the tab knows of positions, and these are read again only for the map or
  a filter that needs them. (ADR 0028 L7-Q54, owner, 2026-12-24.)
  Accepted for good, 2026-12-26.
- **Mark Written Images grey during a compare.** *You notice:* you compare two images in a catalog
  tab when the writing ends, or a question about a delete waits, and the button stays grey. Close
  the window and mark the images yourself. *Details:* the catalog has a new list for the tab that is
  held back until then, and it would clear the marks. (ADR 0028 L7-Q55, owner, 2026-12-24.)
  Accepted for good, 2026-12-26.
- **An import can close Match GPX Track.** *You notice:* you open the window while an import goes on,
  and it vanishes, with the files and choices in it. Nothing has been written; open it again.
  *Details:* the import makes a tab active when its first image, or the first of its next folder,
  is placed, and the window closes when its tab is no longer the active one, as Adjust Capture
  Time… does. Rare. (The review of the whole of ADR 0028 L7; owner, 2026-12-24.)
  Accepted for good, 2026-12-26.

## Exports on thumbnails (ADR 0030 K8c)

- **An export in a subfolder saved again keeps its old picture.** *You notice:* after an export
  in a subfolder of the image folder (for example `Exports\{base}_DxO.jpg`) is saved again, the
  original's thumbnail shows the old picture until something changes in the image folder itself
  or View ▸ Reload Folder is used. *Details:* the folder watcher does not list subfolders, as for
  the preview (T424). (T572, 2026-12-14.) A task only if it is seen in use. Accepted for good, 2026-12-14 (owner, at the sort after K8c's hand check).
- **A catalog tab shows a new or deleted export late.** *You notice:* in a catalog tab, after an
  export is saved again or deleted, its original's thumbnail keeps the old picture until the
  catalog has checked the folder and the tab is searched again. *Details:* a catalog tab takes the
  export from the catalog's links, never from the disk (K-Q146), as its hidden exports and marks
  do (T569). (T573, 2026-12-14.) Accepted for good, 2026-12-14 (owner, at the sort after K8c's hand check).
- **An export's thumbnail is softer before it is made, and offline.** *You notice:* in a catalog
  tab with large thumbnails, the finished picture looks softer until its own thumbnail is made,
  and always on a disk that is not connected, as an offline original does. *Details:* until then
  the export's thumbnail stored in the catalog is shown, at the catalog's size. (T573,
  2026-12-14.) Accepted for good, 2026-12-14 (owner, at the sort after K8c's hand check).
- **After Settings Save the old export's picture can stay.** *You notice:* when Settings ▸ Save
  changes which program's export comes first, a catalog tab already open may keep showing the
  other program's export picture until it is searched again or another tab is chosen.
  *Details:* a stored thumbnail already on its way when the picture changes is still taken.
  (T573, 2026-12-14.) Accepted for good, 2026-12-14 (owner, at the sort after K8c's hand check).
- **With the catalog turned off, a catalog tab keeps its exports.** *You notice:* after the
  catalog is turned off, a catalog tab still open goes on showing the exports from its last search
  until it is searched again, as its hidden exports and marks do (T569). (T573, 2026-12-14.) Accepted for good, 2026-12-14 (owner, at the sort after K8c's hand check).

## Renaming and moving folders (ADR 0035)

- **Ctrl+Z can rename another folder that took the name.** *You notice:* after RawStride renames
  or moves a folder, if you rename that folder again in File Explorer and give another folder its
  new name, Ctrl+Z in RawStride renames or moves that other folder back. The undo list holds paths
  only, for the running session. ADR 0035 FO-Q32 (owner, 2026-12-21, T639's cold read). Accepted
  for good, 2026-12-21.
- **Move Folder To… can open slowly.** *You notice:* with a network drive that has gone to sleep
  among your favourites or recent folders, the Move Folder window can take a moment to open, since
  each target is checked on disk then. ADR 0035 FO-Q36 (owner, 2026-12-21, T640's cold read).
  Accepted for good, 2026-12-21.

## Canon CR3 (ADR 0036)

- **A RAW burst file shows one image.** *You notice:* a CR3 that holds a whole RAW burst (many
  images in one file) is shown, rated and imported as one image, the first. ADR 0036 CR-Q8 (owner,
  2026-12-20); no such sample file exists, so it is not tested. Accepted for good, 2026-12-20
  (owner, at the sort after CR1's hand check).
- **A CR3 whose larger previews are not JPEG shows only the small one.** *You notice:* the
  preview of such a file would be the camera's 160 × 120 thumbnail enlarged, blurred at every
  zoom, instead of a message that the preview cannot be read. The reader keeps every preview it
  can read as JPEG and fails only when none is (`crates/rawstride-raw/src/cr3.rs`, the preview
  loop). All 18 sample files have JPEG previews; a camera setting such as HDR PQ might store
  another format, which is not confirmed. Found by the extra code review of T631 (2026-12-20); a
  task if such a file is seen. Accepted for good, 2026-12-20 (owner, at the sort after CR1's hand
  check).
