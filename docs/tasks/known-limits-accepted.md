# Known Limits Accepted for Good

Items of [`known-limits.md`](known-limits.md) that the owner accepted for good when an ADR's area
was gone through (`reviewing.md`, "Known limits after an ADR"). They are records of how RawStride
behaves and are not asked about again. One is read only when what it describes is seen in use; it
then becomes a task and is removed from here. Ordered by the same areas as `known-limits.md`
(moved here 2026-12-01; git history keeps where each was before).

## Metadata and the safe write (`pw-metadata`)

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

## The catalog and its search (ADR 0030 K6a)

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
