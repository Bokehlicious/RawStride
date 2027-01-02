# Known limits

Limits and leftovers that were accepted when a task was done or at a backlog sort: none breaks
anything the owner has seen. They are records of how RawStride behaves, not work waiting to be
done. Each becomes a task only if it is seen in use, or it is taken up when its area is next
changed (the item says which). They are read when a task in the same area is written, not at
every hand check, and an area's items are sorted when an ADR there is finished; the owner is
shown the doubtful ones (`reviewing.md` §10, "Known limits after an ADR"). An item accepted for good is not asked about
again and is kept in [`known-limits-accepted.md`](known-limits-accepted.md), under the same area.

Ordered by area. Each item names where it came from (the task or review) and the date. Leftovers
that belong to a planned step are in that step's row or notes in `plans/`, not here; ideas and
work waiting for a decision are in [`backlog.md`](backlog.md). An item that becomes a task or is
dropped is removed; git history and `done/` keep it.

## Metadata and the safe write (`pw-metadata`)

- **Stars set in the camera.** *You notice:* stars set in a Sony or Canon camera (ARW, CR3) are
  not shown in the contact sheet, the catalog or the filters, but the metadata window shows them;
  if you then give the image the same number of stars in RawStride, nothing is saved, and after
  the folder is read again it has no stars. Giving another number of stars, or a label, is saved
  as usual. The key 0 on such an image without an XMP file fails with a message, and nothing is
  changed (T709). The contact sheet reads the sidecar only, while the metadata read lets the RAW file's
  own XMP fill an empty rating (ADR 0007 §4.2; only a 0 is skipped), so the write sees no change.
  Found by T630's cold read (2026-12-20); showing the camera's stars is in `backlog.md` (owner,
  2026-12-20).
- **A value that another program wrote with an odd name cannot be changed.** *You notice:* a message that the image
  was not saved when you change or clear, for example, its stars, keywords or title; the file is as it was. The same
  for the stars when only the percentage beside them has an odd name. *Details:* the name is in another letter case
  (`xmp:rating`, `xmp:ratingPercent`), or the namespace's address lacks its last slash. RawStride does not find the
  value and leaves the write to ExifTool, which corrects the form with a warning that the safe write refuses. Tried
  on made-up files (T733), not seen in a real one.
- **Two ratings in one sidecar.** *You notice:* you give an image 5 stars, nothing is said, and after the folder is read
  again it may have another number. *Details:* the sidecar has both `xmp:Rating` and `xmp:rating`; RawStride finds its
  5 there already and has nothing to write, while ExifTool may read the other. No released version makes such a
  file. Read in the code (T733's code review), not tried; which one ExifTool gives is not known.
- **A position conflict names XMP twice.** *You notice:* when an image has one position in
  Location Created and another in XMP's own GPS fields, the info panel lists the two values of
  the conflict, both marked XMP, so it does not say which is which. The position from the GPS
  fields is the one used, and it is listed last. (T546, 2026-12-13.) Corrected the next time the
  info panel's code is changed (owner, 2026-12-13, at the sort after ADR 0028 L1).
- **Extra details in a place or a person can be lost.** *You notice:* another program has saved a detail
  that RawStride does not know in a place or a person of a JPEG, TIFF or DNG; after you change that place or
  person in RawStride, or set a position on an image that has Location Created, the detail is gone. The same for
  a RAW file when `settings.txt` gives the writing to ExifTool (`sidecar_writer = exiftool`). *Details:*
  `build_struct` (`read.rs`) leaves out fields that are not in the property table, and the whole structure is
  written back. Read in the code, not tried or seen in use. In sidecars they are kept since ADR 0032 H2 (T731);
  images with embedded metadata follow with H6 and H7 (Q-E31, owner, 2026-12-23; the chain review of H2).
- **Two unknown details with the same name in a place or a person.** *You notice:* now and then a change of that
  place, person or artwork is not saved, and RawStride says that it was left as it is; the same change may be saved
  the next time. *Details:* two programs have each saved a detail with the same name but another namespace.
  ExifTool gives either one, not always the same, so the safe write now and then refuses a right copy
  (`verify_copy`), and ExifTool, which would lose the details, then leaves the property (Q-E40). For the same
  reason another program's change of one of them, made while the metadata window is open, may not be noticed; what
  the file has is kept. Seen with ExifTool on made-up files (T725, T727), not in a real one.
- **A place that shows no text stands in the way of a template.** *You notice:* a template or Apply to Marked with
  places is not saved in Location Created of an image, and RawStride says to remove the old entries first, but the
  metadata window shows none to remove. *Details:* an old place holds only details that RawStride does not know, so
  it has no row and cannot be removed there. The template cannot be saved in that list until all places are
  cleared. The same holds for the persons and the artworks. Read in the code (T730), not seen in a real file.
- **An empty list inside a place, a person or an artwork.** *You notice:* a change of that place, person or artwork
  is not saved, and RawStride says that it was left as it is; the other changes are saved. *Details:* ExifTool says
  nothing of a field that is a list without items, so its answer and the file do not have the same fields
  (`OtherFields` in `sidecar_settle.rs`), and nothing is guessed. Seen with ExifTool on a made-up file (T725), not
  in a real one.
- **The metadata window can take long to fill the first time.** *You notice:* after a folder is opened, M gives the
  form only after many seconds; the next image goes faster. A user saw about 15 seconds for a CR3 on an internal
  hard disk and almost a minute for an ORF on an external one (reported to the owner, 2026-12-29; not reproduced).
  The folders held about 2000 CR3 and about 300 ORF, and the user did not use the catalog. *Details:* no single cause
  was found. Since then the window does not wait for the folder's read (T712), and a CR3 is read without its image
  data, 3 MB instead of 23 (T713); an ORF was about 3 MB before too. RawStride's other reads (the catalog's,
  thumbnails, the loupe's neighbours, the histogram, capture times) wait for the window (T714, T715); one already
  under way is finished first. Still possible: a sleeping disk, and ExifTool's first real read under a virus scan. To
  find out: open the folder, wait for the thumbnails, press M; then the same in another folder on that disk.
- **A CR3's fast read is not yet compared on the owner's own files.** *You notice:* nothing, unless a value were
  missing in a CR3. *Details:* three public samples gave every tag the same (T713). To be run once at the PC, with
  `PW_TESTDATA`: `real_cr3_files_give_the_same_tags_without_their_image_data`. This item goes when it has passed.
- **A sidecar read while another program is saving it.** *You notice:* another program saves an image's
  `.xmp` in the same moment as RawStride does, and the image then shows no stars, label or turn although the file
  has them. *Details:* after such a collision RawStride reads the values again (T710); ExifTool answers a
  half-written or damaged file with empty values and no error, as at a folder read. The file is not harmed, and
  the values are right when the folder is read again. A task if seen in use.
- **An image can leave a filtered list after a collision.** *You notice:* another program changes an image's
  capture time in the same moment as RawStride writes the image, and with a filter on camera data on, the image
  leaves the list at once when it no longer matches. *Details:* the reread itself does not apply the filter
  (ADR 0032 Q-E38), but a new capture time does, as it does at any other time, and the star and label filter is
  then applied too (T710).
- **A changed place can undo another program's new position.** *You notice:* another program gives an image a new
  position while the metadata window is open; you change a place in Location Created there, and the old position
  is back. *Details:* the window writes the position it read back into the first place (`keep_location_position`).
  Read in the code, not tried (T711's cold read). To be taken up with the lists of places (ADR 0032 Q-E33).
- **Keywords are not saved when another program stored the hierarchical list in another form.** *You notice:* a
  message that the image was not saved; the file is as it was. *Details:* when a flat `lr:hierarchicalSubject` is one
  text, or an ordered list, ExifTool warns `[minor] Fixed incorrect list type` at the write, and the safe write
  refuses warnings it does not know. Tried on a made-up file (T716); not seen in a real one. Accepting the
  warning is the owner's choice, as ADR 0007 D17–D19.
- **A product's Identifier is not saved.** *You notice:* a message that the image was not saved when Identifier is
  filled in for a product in Product Shown in a JPEG, TIFF or DNG; the file is as it was. The same for a RAW file
  when ExifTool writes its sidecar: RawStride cannot write that one, or `settings.txt` says so. *Details:* ExifTool leaves the field out and
  warns that it is not a list, and the safe write refuses warnings it does not know. Seen with ExifTool on a
  made-up file (T724), not tried in RawStride. RawStride's own writing has no such limit
  (T731); a JPEG, TIFF or DNG follows with ADR 0032 H6 and H7.
- **More than 1,000 keywords on one image.** *You notice:* only the first 1,000 are shown, and a change of the keywords
  takes away the rest. *Details:* ExifTool gives at most 1,000 entries of a list unless it is told to ignore minor
  errors. Tried with ExifTool on a made-up file with 1,200 (T727's cold read), not in RawStride. RawStride's own
  reading (ADR 0032 H3) is to have no such limit.
- **A keyword shortened to exactly its first 64 bytes is not saved.** *You notice:* when that is the only change of
  the keywords, the long one is still there, without a message. *Details:* `set_if_changed` counts the text and its
  cut form in IIM as equal. Read in the code, not tried (T711's cold read).
- **RawStride's own read at the replace** (T450, 2026-12-05): T450 waits about a second for a
  lock at the precheck only. A read of the file by RawStride's view between the precheck and the
  replace can still make `ReplaceFileW` fail; the original stays intact and the write is reported
  as failed. A task if seen in use.
- **The free-space check under several writes** (T266, ADR 0007 §9.6 point 2; accepted in its
  task, 2026-11-22): with several write processes, each file's free-space check (§9.1, §9.2)
  sees the space before the other threads' copies exist, so several writes on an almost full
  volume can all pass it; a copy write then fails cleanly and the original is unchanged. A task
  only if it is seen in use.
- **Two pools of write processes can meet on one target** (T268, ADR 0007 §9.6 point 2; the
  owner, 2026-11-22): `write_key` keeps one target from being written twice at once only within
  one pool, so the metadata worker's pool and the import's pool can still meet on one target (a
  backup folder open in a tab, or a sidecar `A001.xmp` shared by an existing `A001.CR2` and an
  imported `A001.ARW`), as the worker's and the import's single processes could before. A task
  only if it is seen in use.
- **Writes cut off at the app's exit** (T268, 2026-11-22): at the exit up to four transactions
  of each pool can be cut off after `EXIT_WAIT_LIMIT` (one before T268); the journal recovers
  them at the next start.
- **Lists with qualifiers** (T193's chain review and review, 2026-11-18; sorted after T194, owner
  2026-11-19). Editing such a list with its qualifiers kept is in `backlog.md`. Known limits until
  then, each with its reason:
  - the editor gives no warning before OK that the list will not be written: not needed while the
    info panel's notice and the write notice tell the user;
  - `write_plan::plan` itself does not refuse a changed list with qualifiers (only its callers in
    `edit.rs` put it back; `write_rating_safely` writes no list): taken up when a new caller of
    `plan` comes;
  - recent values (`main.rs` `recorded`) also record a keyword that was put back: harmless to
    offer again;
  - the batch's "Written" count also counts an image whose write was `Unchanged`: ADR 0017
    U12d-Q8 decides that an unchanged image counts as written;
  - an `xml:lang` on a list item is not in ExifTool 13.59's JSON (so not marked) and is kept by a
    whole-list write, but also given to the new items: belongs with editing such lists;
  - T193's hand check (owner, 2026-11-19) did not try a JPEG with IIM, a list with qualifiers and
    an IIM/XMP conflict (no such file at hand), so the held list's `DigestNotWritten` is checked
    only by tests: done when such a file is at hand.
- **Keywords and ratings of other programs** (independent review of T205, 2026-11-19; stays,
  owner, after P0b's hand check): a keyword that itself holds `|` is copied into a flat
  `lr:hierarchicalSubject`, which then reads as nested and is kept unchanged from then on (none of
  68,647 keywords in ADR 0030's K0 sample holds `|`); an old flat entry of
  `lr:hierarchicalSubject` that another program left behind stays (ADR 0007 Q24, as decided);
  `XMP-microsoft:Rating` and `XMP-microsoft:RatingPercent` (Windows Explorer's) are
  not in ADR 0007 §6.3 and stay as they are when RawStride writes a rating: taken up if Windows
  Explorer is seen showing a stale rating.
- **Creating Exif in a JPEG was measured on JFIF only** (independent review of T233,
  2026-11-20): `verify.rs`'s `creates_exif_block` allows the five `EXIF_BLOCK_KEYS` that ExifTool
  13.59 adds when an orientation write creates Exif in the JFIF JPEG of `tests/edits.rs`. A JPEG
  without Exif of another kind (for example with an Adobe APP14 segment and no JFIF) may get
  another set, and then the safe write refuses the rotation (fails safe: the file is unchanged,
  the user sees a failed write). A task only if one is refused.
- **A RAW's own embedded XMP orientation is not read** (chain review of T230–T232, 2026-11-20):
  the folder's batch read takes `XMP-tiff:Orientation` from a RAW's sidecar only (`rating_file`),
  never from XMP inside the RAW file itself. ADR 0024 §2.4's "embedded" XMP is that of a DNG,
  JPEG or TIFF. A task only if a camera or program is found that puts a different orientation in
  a RAW's own XMP.

- *Four ExifTool write processes, not a setting* (T268, ADR 0007 §9.6 point 2; from the backlog,
  owner 2026-12-01): `WRITE_PROCESSES` in `pw-loupe`'s `main.rs` is four (owner, 2026-11-22); a
  memory card, a network share and a hard disk were not measured. A task if a user needs fewer or
  the owner asks.
- **ExifTool leftovers found by the survey** (T404, 2026-12-02;
  `docs/analyses/2026-12-02-exiftool-calls.md`; item (1), the import's process never replaced
  once broken, was fixed by T429, 2026-12-04, item (3), a stale doc comment at
  `disk_listing_held`, by T430, 2026-12-04, and item (4), ADR 0007 §9.1's listing arguments, in
  the sort after H1, 2026-12-04; the numbers are kept): (2) the template thread checks no
  version, so a template is saved with an ExifTool older than 13.64; it goes with ADR 0032 H3b,
  which moves the template files off ExifTool (owner, 2026-12-04); (5) the `pw-loupe` tests do
  not support `PW_EXIFTOOL_PL` (`docs/TESTING.md` §4.5). A task for (2) only if seen in use.
- **The release for a write does not wait for a running open** (T446's chain review,
  2026-12-05; code read, not seen in use): `State::release` (`rawstride-viewcore` `state.rs`)
  waits only for sessions in `lent_paths`; a view core `Open` of the same file that is already
  running is not waited for, and `finish_open_checked` keeps its session even if the release
  happened meanwhile, so the write may meet a file the view core holds open. T446 closes the
  same gap for its own JPEG read (`reading`). A task only if a write is seen failing on a file
  that was just stepped to. Kept in the sort after W11 (owner, 2026-12-05): T450's short retry
  in the precheck is the owner's answer to such a refused write (DNG, T447's hand check point 4);
  waiting for the view's reads is not chosen.

## Delete to the Recycle Bin

(T189's brief and its reviews, 2026-11-18; none seen in the hand checks of B4 and B5. The limits
the owner accepted outright are in ADR 0018 §2.7.)

- *The worker:* if the metadata worker stops after it took a request, its answer never comes
  and the delete stays busy, which also holds moves back (the moves have the same gap). Belongs
  with the ExifTool timeout in `backlog.md`.
- *What is shown:* a held Delete key repeats "A delete is still running"; nothing is shown while
  the prepare runs; between the first answer and the end of the batch the deleted images are
  still in the list, and a rating key on one fails (as for the moves).
- *Paths:* a JPG partner left out of the plan is not waited for, so a rating write still queued
  for it fails after the delete (noise, not loss); a folder read already sent may put a deleted
  path back into the metadata cache (the tab's list is the source); a `_rejected` folder reached
  under another spelling is not matched by `same_path`, so a later Ctrl+Z on it fails safely.
- *Other windows:* while a delete runs, the metadata window can be opened on an image being
  deleted, and its save then fails. While the confirmation waits, `same_folder` (which resolves
  the folder on disk) is asked several times a frame; the drive was accepted by T185's check, so
  it is a fixed drive.
- *Not hand-checked:* a network folder refused with "the drive has no Recycle Bin" (the owner
  had no network drive at the hand checks of B4 and B5, 2026-11-18). T185's decision tests cover
  `DRIVE_REMOTE` and a volume without a name. Checked when a network drive is at hand.
- *A drive without Recycle Bin settings* (T223, 2026-11-20): a fixed drive whose
  `Explorer\BitBucket\Volume\{GUID}` key does not exist is refused as "settings unreadable"
  (ADR 0018 B-Q14), so every delete there fails. GitHub's runner had no key for `D:`; when
  Windows creates the key is not known, so a user's second drive may lack it too. Whether a
  missing key should count as Windows' defaults (bin on, default size) is the owner's decision
  for ADR 0018. Not seen on the owner's machine (the keys exist for every local fixed drive,
  2026-11-17).
- **Delete Folder… can be refused because RawStride itself has a file open.** *You notice:* in two
  rare cases the delete is refused with the text that the folder or a file in it is open in another
  program. Nothing is deleted then, since every item is first opened without sharing. Both are from
  reading the code, not seen in use. (T667's cold read; owner, 2026-12-22.)
  - *A tab opened through a link:* the folder, or a folder in it, is also open in a tab through a
    junction or a folder symbolic link. The tab's watch is ended, but its thumbnail and other image
    reads are not waited for, since `hold_readers` compares the paths as text. Closing that tab first
    avoids it.
  - *A catalog update just stopped:* the delete waits for a running update, but not for the last read
    of one that was stopped a moment before (`CatalogIndex::stop`). Deleting again a little later
    works, once that read has ended.

## Opening images in another program and in File Explorer

(T201's brief, 2026-11-19, and the reviews of T202 and T203; none seen in the hand check of
ADR 0019 E1–E3.)

- *The length:* `command_line_length` follows `std`'s quoting on Windows as it is today; a later
  `std` that quotes otherwise is caught only by the start's error (the start then fails with
  Windows' reason).
- *`.bat` and `.cmd`:* a batch file set up as a program is measured as an `.exe`; `std` starts
  it through `cmd.exe` and may refuse some arguments, so its start may fail with `Failed`.
- *A request that waits* (T202's brief): quitting while a request waits drops it (nothing is
  started or said); the wait has no time limit, so a worker that never answers a write, or a user
  who keeps rating the targets, holds the start back (the status line keeps "Waiting for writes
  …"); an image moved or deleted while its request waits is left out by its old path, not
  followed to its new place; a program renamed or removed in Settings while a request waits is
  still started by its old name and path; a request waits only for writes already queued, so a
  rating key pressed on one of its images after the start is not seen by the program until it
  reads the file again (ADR 0019 §2.7).
- *What is shown* (T202's independent review): while a request waits only for a move or a delete
  (its writes done), the status line says nothing; when a new request replaces one that waited,
  the old "Waiting for writes …" stays until the start; while a request waits behind a delete
  confirmation left open, a frame is drawn every 50 ms; a repeated Ctrl+E on a missing program
  adds one Tasks line per press.
- *Settings and the system:* after Save, a program whose path is not UTF-8 is used until a
  restart although T200 does not write it to the file; the menu checks each program's path
  (`is_file`) every frame while the Image menu is open, so a program on a network share that is
  gone may slow the open menu.
- *Show in File Explorer* (T203's brief and its independent review): `resolve_paths` joins the
  working folder without normalising, so a tab opened on a `\\?\` path or a path with `..` makes
  File Explorer open another folder (it gives no error), and a path over 260 characters may do
  the same; it does not wait for a move, so right after X with "Move Rejected and Picked Images
  to Subfolders" on it may open the old folder (or say the image is no longer in its folder once
  the move is done).

## The right-click menu on images

(Review of T221, ADR 0019 E4, 2026-11-19; none seen in the hand check of E4. The filmstrip has no
menu by the owner's choice, ADR 0019 §2.9.)

- *Keys while the menu is open:* the keys keep acting while the right-click menu is open, as with
  the menu bar's menus: Escape closes it and also clears the marking, the arrows move the current
  image under it.
- *Opening it from the keyboard* (Shift+F10 or the menu key): not built.
- *The first frame:* in the frame of the right-click the menu is greyed by the image that was
  current before (the click is applied after the contact sheet is drawn); nothing can be chosen
  in that frame.

## Rotating images

(Chain review of T235–T237, 2026-11-20. The outside change of a written orientation was taken up
with ADR 0026 F3, done 2026-11-21.)

- *A group move does not wait for the partner's turn:* a move by X with "Move Rejected and Picked
  Images to Subfolders" waits only for the image's own pending writes (`main.rs`, `send_moves`),
  not for its JPG partner's; a partner's turn still queued or waiting for its embedded value then
  fails on the moved file and is rolled back. Ratings have the same window; the embedded read
  makes it a little wider.
- *Turns waiting for their embedded value at exit* are listed as unsaved, not written (the exit
  wait does not drain the reader).
- *A RAW+JPEG pair:* a turn acts on the file turned, not on its partner (as a rating key).
  Accepted as it is by the owner in the hand check of ADR 0024 (2026-11-20).

## Reload Folder (ADR 0026 F1)

(T240–T242, 2026-11-21. The F1 leftovers for ADR 0026 F3 were taken up with F3, done
2026-11-21.)

- *A read in flight at a reload is still taken* (review of T241): the inspector's, the Exif
  summary's and the histogram's read in flight stays in flight at "Reload Folder", and its answer
  is kept for the same image, so it may show values read just before the reload.
- *The anchor uses the previous frame's layout* (independent review of T242): `anchor_step` is
  given last frame's column count and the current thumbnail size, so a window resize, a
  collapsed left column or a thumbnail size change in the very frame the anchor is set puts the
  top image some rows off. Rare.
- *A reload leaves the compare's held image and "Only the marked" as they were* (cold read of
  T242): `open_loupe_core` opens only the main view core, so a held image changed by another
  program is not read again, and after a reload the image that follows a removed current one may
  be unmarked under "Only the marked".
- *A gone folder's tab shows "Unreadable" thumbnails* (the owner's hand check of F1, item 5):
  after the folder of an inactive tab is renamed, making the tab active and pressing F5 keeps its
  images and says the folder is gone, but the thumbnails, no longer held for an inactive tab,
  cannot be read under the old name and show "Unreadable". A text that the folder is gone in
  place of each thumbnail, or keeping the thumbnails, would say it better. A task if it disturbs.
- *A turn RawStride wrote is kept at Reload Folder* (T250): F5 forgets the embedded turns read
  before, but a value RawStride wrote into a JPEG or TIFF (`confirmed_by_write`) stays, so a
  file turned by RawStride and then by another program still shows RawStride's turn after
  F5. Letting it go needs the thumbnail cache's key to hold the file's
  time and the view core to read the flip again. A task if it is seen in use.

## The folder watcher (ADR 0026 F2)

(T247, 2026-11-21, the reviewer and an independent review.)

- *The parent of a watched folder cannot be renamed:* while a folder is watched, renaming the
  folder above it fails with "Access denied" (NTFS; seen with `std::fs::rename`, T247). The
  watched folder itself can be renamed and deleted. It works again once the tab is closed.
- *A hung open holds back "applied":* a folder still being opened when it leaves the set (an
  unreachable network folder) keeps `wait_until_applied` from returning true until that open
  returns (the network's timeout, 20–60 s); an import that ejects in that time waits 2 s and
  starts anyway.
- *A broken completion port* (never seen) is logged every 50 ms until RawStride ends; the
  thread does not spin.
- *Two notes a tab may miss* (T248): a late `Ended`, sent before its folder left the set and
  was given again, can mark a tab whose new watch works as unwatched, which ends that watch; and
  a tab of the same folder under another spelling (a `subst` drive, a `\\?\` prefix) is not
  noted, since the notes compare paths without reading the disk. Both only cost F3's fallback a
  listing on activation; a `subst` letter mapped onto a card is also not left out before an
  eject.
- *A watch that goes dead without an error* (T252): when Windows does not end a watch whose
  drive went away (a USB stick pulled out: seen in T252's hand check), the tab no longer follows the
  folder and nothing says so; F5 starts the watch anew (`watch_again`). No device notification
  is watched (ADR 0026 F-Q3).
- *A folder deleted and made anew under the same name while its tab is open* (T422, the owner's
  hand check of ADR 0029 P4, 2026-12-03): deleting the folder ends its watch (`Ended`, written
  only to stderr) and marks the tab unwatched; the new folder is not watched, also not when the
  tab becomes active again, until F5 or Open Folder. Until then nothing new in it is followed
  (no "1 new image", no new export under its original, no export mark) and nothing says so.
  Seen when a test folder was replaced by a fresh copy; F5 put it right. As decided in F-Q3 (no
  timer); a task only if it is seen in use outside a test.
- *F5 on a folder whose open hangs* (T252): `watch_again` replaces an open still waiting on an
  unreachable network folder, which keeps `wait_until_applied` from returning true until that
  open returns (as "A hung open holds back applied"); an import that ejects right after waits
  its 2 s and starts anyway.

## Tabs following the disk (ADR 0026 F3)

(T249–T251 and T254, 2026-11-21, the chain reviews and the cold reads.)

- *A file listed while it is copied is read once* (F-Q7: only files that come and go are
  followed): a file listed before its copy has ended, or a RAW whose `.xmp` sidecar comes after
  it, may show without its rating or capture time until F5. Only its thumbnail is made anew
  when the file changes (ADR 0026 §3.2, the addition to F-Q7, T254); the large image in the
  preview and the order of a Modified or Size sort also wait for F5.
- *A folder opened while a copy into it goes on* (T254): the file being copied was not added by
  a listing, so it is not kept, and its thumbnail made from the part written so far stays until
  F5. The same for a tab made active for the first time during the copy.
- *A thumbnail read before the last write may stay* (T254): the stamp is taken on the UI thread
  just before the request; a request the worker merges into one already in flight (a zoom while
  a read is under way) may keep a thumbnail read before the last write, and its result may be
  cached after `forget_path`. Rare; F5.
- *Write times in 2 s steps* (T254): a USB stick's file system (FAT, exFAT) keeps write times in
  2 s steps, so a change inside one step can be missed; File Explorer setting the file's time at
  the end of the copy normally differs.
- *RawStride's own JPEG writes give a listing* (T254): every rating or turn RawStride writes into
  a JPEG (the safe write sets its write time) gives a `Changed` and a folder listing on the UI
  thread (a kept file's thumbnail is no longer made once more: T255). While a kept file's cell
  waits for its thumbnail, its size and write time are read on the UI thread each frame.
- *RawStride's write of a file still being copied in* (T255): the write renews the kept file's
  stamp whatever changed it before, so a thumbnail made from the part written so far stays until
  F5 when RawStride writes the file (a rating or turn) during its copy, or after the copy's last
  change but before the listing that would have found it changed; a mark set by an earlier
  listing is dropped when its thumbnail comes back while RawStride writes the file. A thumbnail
  read that failed while the safe write had renamed the file away, and whose answer comes after
  the write's answer, stays "Unreadable" until F5 (rare: the gap between the safe write's two
  renames; any turned JPEG could already meet it).
- *A rating key on a new image whose rating is not read yet* starts from no rating, as during a
  folder read.
- *The listing runs on the UI thread,* as Reload Folder and opening a folder: a network folder
  that answers slowly holds the window for that time, also for the second listing each tab gets
  when its watch starts (`WatchEvent::Started`).
- *A file moved while "Apply to All Marked" still writes it* counts as listed (`tab_pending`
  uses `write_pending`, a move waits only for `is_pending`) and stays in the source tab until
  the next listing.

## Import: the template per shot (ADR 0026 F4)

- *A file another program makes under a planned name gets the template* (T258, accepted in its
  task; widened by the extra review, 2026-11-21): a shot's item counts as copied when every
  target it has exists. When another program makes a file of a planned destination name after
  the plan was made (before or during that item's copy), the copy fails ("destination exists"
  or "appeared during copy") and is listed as failed, but the file there gets the import's
  template and is named in `Placed`, so it is shown. The template written before T258 skipped
  failed items.
- *Two shots of the same name that are not next to each other* (T258 extra review,
  2026-11-21): with a name template without `{seq}`, two shots can get the same name with other
  extensions in one folder (for example after the camera's counter wrapped). When they are not
  next to each other in the plan, the first shot's template write can make the sidecar
  (`X.xmp`) before the second shot's card sidecar of that name is copied; that copy then fails
  ("destination exists"), is listed as failed and the card is not ejected. Before T258 the two
  shots shared one sidecar instead.
- *A tab on the backup folder is not held while importing* (T260 chain review, 2026-11-21; not
  new): only the destination's tabs are held (`disk_listing_held`), so a tab open on the backup
  folder may list a backup copy before the import's template is written to it.
- *A folder opened again during an import can keep a copied image hidden* (T260 extra review,
  2026-11-21): when the destination folder is already open and watched, and the user opens it
  again (Recent, the library, a drop) during the import, the tab's noted change is cleared and
  the new listing leaves out the images not yet placed. If the import is then cancelled, or a
  shot's backup copy fails, that shot's copied image is never placed and stays out of the tab
  after the import until F5 or the next change in the folder. Tabs the import opened, F5 and
  the relist after a move are not affected.
- *Another spelling of the destination is not recognised* (T260 extra review, 2026-11-21): the
  import compares folders lexically (`same_folder_lexically`), so a tab open on the destination
  through a `subst` drive or a `\\?\` path does not leave out the images not yet placed (one can
  show before its template is written). (Its last clause, a tab loaded once more at the end of
  the import, went with the end rule in T262.)
- *A cancel during a long copy is seen at the next file* (T268 extra review, 2026-11-22): with
  several write processes the import's pool keeps starting queued template writes until the
  cancel is seen at the next progress call (or in the end's wait); writes started finish and
  are listed. With one process no write ran during a copy. The template's writes add no
  progress step, so the progress may also stay at 100 % while they finish.

## Card eject

(Independent review of T156, 2026-11-16; none affects the owner's readers.)

- `reader_device` ejects the disk's direct parent, so a reader that is a composite USB device
  (`USB\VID_…&MI_00`) would be refused; walking up with `CM_Get_Parent` to the nearest node with
  `DN_REMOVABLE` would fix it.
- `on_usb` uses a buffer of exactly `STORAGE_DEVICE_DESCRIPTOR`'s size; a driver that answers
  `ERROR_MORE_DATA` would make the reader count as not USB (not ejected, safe).
- `CR_FAILURE` (19) is reused for "no matching disk" and reads like Windows error 19 in a bug
  report. The veto-name length is passed as `MAX_PATH` instead of the buffer's own length.

## The view's reduction below 50 % (ADR 0027 W1)

(T309's extra code review, 2026-11-24; taken up when the view core's plan is next changed.)

Every item below **kept** at the sort after W1 (2026-11-24, owner): each a task only if it is
seen in use.

- *A panel shown or hidden at fit* costs a half-size render while the size changes and a
  reduced render after it; before, the resident half-size view served every fit scale.
- *A view size that alternates by a pixel every frame* (a rounding at some scale factors)
  would keep the view core in a zoom gesture: no exact reduced view, statistics or prefetch
  until it stops. Not seen.
- *The neighbours' prefetch at a free level below 50 %* asks for the current scale without
  the neighbour's own minimum scale, so a much larger image (a panorama) is prefetched larger
  than its fit view.

## Fine details (ADR 0027 W2)

(T313's chain review and independent review and T314's independent review, 2026-11-24; each
accepted by the owner 2026-11-24 when its task was reviewed. The owner decided after W2-Q7's
measurement that no more work is spent on fine details (ADR 0027 §4.2); each item becomes a task
only if it is seen in use.)

- *Waits behind a fine render* (T313, W2-Q2): the render holds the current image's only session
  through the reduction and `to_display` and cannot be cancelled, so a zoom to 100 % just after
  it starts (at a free level below 50 %), E, J and the release for a metadata write
  (`RELEASE_TIMEOUT`, 5 s) wait for it, up to T312's time (about 1.2 s for 61 Mpix).
- *The background worker is taken* (T313): after a step during a fine render only the current
  image is served until it ends, so +1 and +2 of the new position are prefetched late. "Only when
  +1 and +2 are ready" (W2-Q2) is reached by the plan's order: a neighbour's job refused by the
  budget is passed over, and the fine render may then start.
- *The compare's two renders* (T313): with the compare open both cores may make a
  full-resolution render at once; the render's temporary buffers are not in the budget (as for
  `Scaled`).
- *A protected stand-in* (T313's review): while no reduced view is resident, `protected_views`
  may protect the half-size view for the fine want, which makes a budget refusal of the fine
  render likelier under a tight budget.
- *An earlier fine view drawn while paused* (T313's review): after a zoom whose new fine render
  fails or is refused, an earlier fine view that still serves stays drawn while the mark shows
  paused.
- *Paused in JPEG mode for an error* (T313's review): an image that cannot be shown
  (`Status::Error`) gives `Paused(Failed)` also in JPEG mode.
- *A budget refusal pauses the image until a new folder* (T313's review, W2-Q6): a refusal that
  was only for a moment is not retried.
- *`plan_of(false)` twice* (T313's review): the interactive `pick` computes it a second time.
- *The dimmed mark over a bright image* (T314's review): the plate is about grey 0x55 there, so
  the dimmed "Fine" has about 1.9:1 (the test holds it against black).
- *The tooltip has no delay* (T314's review): the mark's tooltip shows at once, also while panning
  over the row.
- *A narrow compare side* (T314's review): in a side under about 200 px wide the rating badge can
  cover the row of marks.
- *A `keys.txt` from 0.5.0 with D on another action* (T314's review): that line is lost on
  loading (the key map's rule for a taken key); written in `CHANGELOG.md`.

- *Fine details stand still while stepping quickly* (T328's hand check, 2026-11-25; from the
  backlog, owner 2026-12-01): with fine details on, quick steps leave the main image standing
  until the user pauses, likely because the fine render starts at once and takes every core. A
  possible fix: start it only after the dwell. The owner hardly uses fine details and would
  rather have a mask that shows them. A task only if it is seen in use.

## Sharpening (ADR 0027 W3)

(T316's independent review, 2026-11-24.)

- *A step's shown time with the other sharpening* (T316's review): `mark_shown` records a step as
  shown when a view of the other sharpening is drawn (a neighbour prefetched before sharpening was
  turned on), so that step's latency is measured too short. For `latency.ps1` after T318, U is
  pressed and the neighbours' prefetch redone before a series starts (`plans/`, W3's row).
- *A `keys.txt` from 0.5.0 with U or Backspace on another action* (T318, accepted as for D):
  that line is lost on loading (the key map's rule for a taken key); written in `CHANGELOG.md`.
- *Holding U* (T318, accepted as for D): sharpening toggles at the key-repeat rate, and each
  toggle plans new views.
- *The edge of a sharpened 100 % view or ring* (T321, accepted): its outermost pixels (about 3 at
  radius 0.8) are sharpened with the edge pixels repeated, as a scaled view's are, so they can
  differ slightly from the same pixels inside the next view.
- *The full-size jobs after U at 100 %* (T321, minor): `wants_a_full_size_view` asks `serving`,
  which ignores sharpening, so the statistics, clipping and focus jobs are not held back while
  the sharpened 100 % view is made.
- *Fine details and sharpening at fit* (T321): the fine render waits behind the sharpened 100 %
  target and ring of the current image, so the fine view comes later than with sharpening off.
- *A late 100 % view or ring of an old sharpening* (T321's independent review, low): `accept`
  checks whether a result is still wanted only for scaled and reduced views, so after U pressed
  twice quickly a late 100 % view or ring of the old sharpening is kept and takes texture budget
  until it is evicted (it is not protected, so it goes first).
- *A drag between 50 % and 100 %* (T322, T325, T326, accepted): the pan view (a scaled view at
  the shown scale over twice the visible region) is asked for only once the image has been
  dragged since it became current (ADR 0027 §4.3, owner 2026-11-25). The first drag on an image
  keeps the last drawn view still until the drag pauses and the new views arrive; the drags after
  it run on the pan view, reduced by the same filter, so nothing moves when the exact view
  replaces it. A drag that leaves the pan view keeps the last drawn view still the same way. An
  image no larger than twice the visible region gets a pan view of the whole image (T403), so it
  drags like a larger one after its first drag or after standing still.
- *A drag and a step at once between 50 % and 100 %* (T326, accepted with the owner's choice A,
  2026-11-25): the pan view's render, once started, is not cancelled by a step, so the next image
  can wait for it (at 51.2 % nearly a whole-image render). Backlog: "A render that a step
  cancels".
- *The compare's second core counts a new image as dragged* (T326's cold read, accepted): a new
  held image shown at the same zoom with another centre (`set_view` from `pw-loupe`) sets
  `dragged` for the second core without a drag, so its pan view may be made needlessly.
- *The mark while the sharpened ring stands in* (T322, accepted; narrowed after T325 and T326,
  2026-11-25): between 50 % and 100 % a drag runs on the pan view, the shown view itself, so this
  is left only for a 100 % ring kept from zooming out of 100 %: the mark says shown while that
  ring is drawn meanwhile, since the ring carries the sharpening, as below 50 % with the
  half-size view.

## Exposure and shadows (ADR 0027 W5)

(T335, accepted 2026-11-26.)

- *A `keys.txt` with O, B, Shift+B, Ctrl+↑, Ctrl+↓ or Shift+Backspace on another action*
  (accepted as for D and U): that line is lost on loading (the key map's rule for a taken key);
  written in `CHANGELOG.md`.
- *The overlays are unexposed* (A-Q6): the histogram, the clipping marks and the focus marking
  are made from the unexposed RAW data, so at +2 EV the clipping marks do not match the picture.
- *The compare with a JPEG or TIFF first side* (or JPEG mode): the six commands are greyed and a
  step is refused there, so a RAW file on the second side cannot be stepped by hand (its modes
  and shadows still apply).
- *The compare's sides one step apart*: a step the second core refuses at its own limit (its
  image's base is higher or lower) leaves the two sides one step apart until a reset; each mark
  shows its own total.
- *A step in the same frame as a step to another image* on one side of the compare is kept on
  that side and reset on the other (the keys run before the drawing); rare, and the marks show it.
- *Reset Exposure and Reset Adjustments for one frame* (T335's review, cosmetic): the shell's
  last source and steps are taken only while the preview is drawn, so on returning to the
  preview after the steps were reset the two items may look enabled for one frame.
- *Doc comments behind W11* (T446's review, cosmetic): `ExposureMode::Camera`'s doc comment in
  `rawstride-viewcore/src/state.rs` still names only the file's value, and `CameraOrigin`'s
  variants in `exposure.rs` have no doc comments; to be fixed by the next task that changes
  those files.
- *The marks come after the image when stepping* (T449, owner 2026-12-05, ADR 0017 U7b-Q8): the
  clipping marks come about 0.3–0.6 s and the focus point about 0.25–0.35 s after the image, in
  every exposure mode; with the camera's brightness on the clipping marks come sooner, not later.
  `latency.ps1` counts them as a second change only when they come within its 400 ms quiet time
  and change enough of its samples, so its `changes` does not show whether the marks came with
  the image.

## The channel view (ADR 0027 W4)

(W4-Q3, accepted by the owner 2026-11-26.)

- *A TIFF's channel is the display's*: a TIFF is converted to the display's profile when it is
  opened (W1-Q5), so its red, green and blue are the display's channels, not the file's; for a
  RAW or JPEG file the channel is taken before the conversion.
- *A `keys.txt` line on N or Shift+N* (T347): a `keys.txt` that binds N or Shift+N to another
  action acting in the preview loses that line on loading (the key map's rule, as for O, B and U).
- *The histogram, the clipping marks and the focus marking* (§2.1) show the image's data, not
  the channel.
- *Each change of channel makes the views again* (W4-Q4): the shown image's and the prefetched
  neighbours' views are rendered again in the new channel.
- *A view that fails to render with a channel* shows today's error line, and the mark stays
  "being made again", as the shadows' does (T347).

## The white balance (ADR 0027 W6)

(T348–T353, accepted by the owner at W6's hand check, 2026-11-28.)

- *A `keys.txt` line on W* (T351): a `keys.txt` that binds W to another action acting in the
  preview loses that line on loading (the key map's rule, as for N, O, B and U).
- *As Shot sent again each frame outside the preview* (T351): the shell decides what to send from
  the last drawn frame, which is not drawn while the contact sheet is shown, so it asks the view
  core for As Shot on every frame there; the core does nothing when the mode is already As Shot
  (one lock per frame).
- *The presets of the current image only* (W6-Q4, T351): on the compare's held side the
  right-click menu lists the current image's presets, not the held image's.
- *A grey note kept by As Shot* (T352): after a click that was too bright or too dark, choosing
  As Shot while the mode is already As Shot changes nothing, so the note stays until the next
  click, another white balance, Reset Adjustments, the display mode or another image.
- *The measurements stay as shot* (W6-Q5): the RAW histogram, the exposure statistics, the
  clipping overlay and the focus marking use the camera's balance, so with another balance the
  overlay can mark a channel clipped that the view no longer shows clipped, or the other way
  round. The mark's hover text says so.
- *Auto exposure is not worked out again* (W6-Q5): its value comes from the unadjusted histogram,
  so a balance that lifts one colour can move the brightness a little.
- *Auto white balance is the grey-world rule* (W6-Q1): a picture dominated by one colour (a green
  forest, a sunset) gets a cast of the other kind; Pick Gray and the file's presets are the
  answer, and the hover text says what the rule is.

## The levels and the focus threshold (ADR 0027 W7)

(T356, from its code review, 2026-11-28.)

- *A failed refresh hides the histogram*: when the statistics at the new levels fail on a session that is still usable, `Unavailable` replaces the good entry, so the histogram goes and auto exposure falls back to its no-statistics value (the view is made again). Only seen if LibRaw fails on a file it read a moment before.

- *Steps that stall at 51.2 % with the clipping marks on* (T328's latency run, 2026-11-25; from
  the backlog, owner 2026-12-01): in one `latency.ps1` run some steps showed nothing within 8 s
  with `clip_highlights` and `clip_shadows` on, and every step with them off; T326's and T329's
  runs saw every step, and the owner sees no stall by hand. Not explained. A task only if it is
  seen in use (then `latency.ps1` with clipping on and off, and the clipping job's place in
  `pick`).

## Correcting the capture time (ADR 0020)

- *A shift batch cut off* (ADR 0020 C3-Q15, owner 2026-11-30): after a crash in the middle of a
  batch some images are shifted and some are not; marking them all and shifting again shifts the
  done ones twice. A task only if it is seen in use.
- *A qualified Date Created in an ordinary edit* (T381, owner 2026-11-30): only the capture-time
  write protects a Date Created with a qualifier (C3-Q19); an ordinary edit does not look for one.
  A task only if it is seen in use.
- *Qualified XMP dates ExifTool does not show as such* (ADR 0020 C3-Q21, owner 2026-11-30): a date
  with `rdf:value` alone, or with a qualifier of the rdf namespace or with a non-ASCII name, reads
  as an ordinary text. A shift writes the new time beside the old one, without a warning. Taken up
  if `verify.rs` gets a check of the number of values.
- *XMP `exifEX:OffsetTimeOriginal`* (ADR 0020 C3-Q23, owner 2026-11-30): neither read nor written,
  so it keeps its zone when another is given. A task of its own if it is seen in use.
- *An image already shifted, with a time zone given* (C5's independent review, owner 2026-12-01): when
  the file already holds the shifted time from elsewhere, it counts as written (C5-Q10), though the
  given zone was not written. A task only if it is seen in use.

## Filter on text and metadata (ADR 0022)

- *An ExifTool that hangs* (T337, 2026-11-26): `execute` has no read timeout, so an ExifTool that
  hangs on one file blocks the metadata worker, the filter's reads as every other request. A
  task only if it is seen in use.
- *The capture reader's thread dying* (T345 chain review, owner 2026-11-26):
  `CaptureReader::try_recv` (`sort.rs`) does not tell a disconnected channel from an empty one, so if its thread dies the
  files asked for stay unknown, "Reading metadata {i} of {n} …" never ends and the sort by
  capture time waits. Older than S4. A shift's rereads wait too (T387, owner 2026-12-01): only the
  file refused by `request` is released, so the sort after the batch and Image ▸ Adjust Capture
  Time… (T388) wait until the program is started again. A task only if it is seen in use.

## The catalog and its search (ADR 0030 K1–K6)

Each item starts with what a user notices, in plain words; the details and where it came from
follow (`reviewing.md` §9). Items a user cannot notice are under "For developers" at the end of
this file. Sorted by what the user does.

### Searching and filtering in a catalog tab

- **"The catalog is turned off." when it is on.** *You notice:* a catalog tab's value list says
  the catalog is turned off also when it is on but its file could not be opened. *Details:* the
  text is shown in every state but `Open`. (T478's independent review.) Corrected the
  next time that code is changed (owner, 2026-12-12).

### Settings ▸ Catalog

- **A folder on a network drive not checked by hand.** *You notice:* nothing yet; a folder on a
  network drive should be refused. *Details:* a `\\server\share` path is refused by a test; a
  mapped drive letter is refused through `GetDriveTypeW` in `catalog_place`, which no test reaches.
  (K2's hand check, 2026-12-06: no network drive at hand.) Checked by hand when a network drive
  is at hand.

## Exports on thumbnails (ADR 0030 K8c)

Each item starts with what a user notices, in plain words; the details and where it came from
follow (`reviewing.md` §9). Sorted by what the user does.

- **An export just saved shows a half-made picture.** *You notice:* right after the editing
  program has written an export, its original's thumbnail may show the picture as it was while it
  was being written, until the export is saved again or the folder is reloaded. *Details:* the
  export's thumbnail is made when the folder is listed; a watch event during the write can list
  it before the program has finished, and a later event that brings no new modification time does
  not make it again. (T572, 2026-12-14.) A task only if it is seen in use.
- **An export saved again once kept its old picture.** *You notice:* after DxO PhotoLab saved
  an export again, a folder tab's thumbnail kept showing the old export for a minute, until F5
  (Reload Folder). *Details:* seen once at K8c's hand check (2026-12-14, `K:\k8b external`,
  `_TN06997_DxO.jpg`), not seen when tried again; no cause found in the code. DxO deletes the old
  export, waits about seven seconds, then writes the new file in under a tenth of a second; the
  folder watcher reported each step. If it is seen again, log the folder's changes with their
  times as then and compare. A task only if it is seen again.

## The inspector and the preview's right column (ADR 0023, ADR 0028 L4)

Each item starts with what a user notices, in plain words; the details and where it came from
follow (`reviewing.md` §9). Sorted by what the user does.

- **A text flickers at All Camera Data when you step.** *You notice:* when the next image is
  shown, a line of text appears at the top of All Camera Data for a moment; the column no longer
  jumps. *Details:* seen at the hand check of T585 and T586 (owner, 2026-12-17), who finds it no
  bother and put it aside for the next step. Not reproduced; most likely the reading text "Reading
  camera data …", which A2-Q4 puts at the top of the kept area while the image's camera data is
  read. A task only if it comes to be in the way.

## The window and full screen

- **The mouse pointer can vanish in full screen.** *You notice:* on one PC the pointer is not drawn
  in full screen, although buttons still highlight under it. *Details:*
  [issue 20](https://github.com/Bokehlicious/RawStride/issues/20), 2026-12-17: RawStride 0.11.0,
  Intel Arc Graphics, driver 32.0.101.9261. The reporter had "Display pointer trails" (Windows'
  Pointer Options) on and says turning it off helps; a confirmation was asked for. Not reproduced,
  and the code does not hide the pointer; a fault between pointer trails, full screen and the
  graphics driver is a guess. A task if it is seen again or without pointer trails.

## LibRaw (`pw-libraw`)

(Reviewer and an independent review agent of T197, 2026-11-19; none is caused by T197, which
avoids the first for X-Trans by refusing a box under 512 px before LibRaw is called.)

- *A failed LibRaw render kills the session:* LibRaw's exception handler calls `recycle()` on
  every exception in `dcraw_process` (a stop, `IO_CORRUPT`, out of memory), so the unpacked RAW
  data is gone. Since T327 the shim marks such a session spent (`Session::is_spent`), and every
  later render, `statistics` and `clipping_map` fails with a `spent:` error without calling
  LibRaw; outside T328's stops, nothing opens the file again by itself. The view core (T328's
  review, 2026-11-25) drops a spent session only after a cancelled render: after another failed
  render it goes back to its slot with its bytes counted, and a later statistics, clipping map or
  focus job on it gets "none", which is kept for the image (kept here by the owner at the
  backlog sort after T328, 2026-11-25: no test file makes such a failure). Only the stop
  case is tested: no file in `PW_TESTDATA` and no generated file makes `dcraw_process` fail
  otherwise (a corrupt file is refused at the open, the X-Trans box under 512 px by the shim).
- *A half-size render of an X-Trans file is not deterministic* (found in T327, 2026-11-25, not
  caused by it): two fresh sessions of `_DSF4243.RAF` give half-size images that differ in about
  half the bytes (1.7 M and 3.1 M of 19.5 M in two runs); a whole-image PPG render of the same
  file and every ARW render are identical. `tests/stop.rs` compares only the size there. A task if
  it is seen in use (for example a flicker when the same RAF is shown again at fit).
- *A DNG's daylight from the matrix* (T348's independent review, 2026-11-28): when a DNG has no
  `pre_mul` equal to the D65 matrix's multipliers, "Daylight (LibRaw)" is worked out from
  LibRaw's `cam_xyz`; if that came from a ColorMatrix for another illuminant (for example
  illuminant A), the balance would not be daylight. The owner's Ricoh GR III DNGs use this way;
  the tests only print DNGs. A task if a DNG's "Daylight (LibRaw)" is seen to look wrong.
- *The channel means' colour counter* (T354's independent review, 2026-11-28): it steps by a
  cell and starts again at the pattern's width, so it assumes that width is a multiple of the
  cell, which `pwlr_layout_of` gives for every layout it accepts (Bayer 2 and 2, X-Trans 6 and
  3). Taken up if `pwlr_layout_of` ever accepts another pattern.
- *The cost of an X-Trans region:* the shim's box reaches up to 1487 px plus the region plus
  64 px on each axis, about 0.26–0.45 s for a 1024 px tile on `_DSF4243.RAF` against 1.55 s for
  the whole image (T197's measurements). It matters only if the loupe ever renders many small
  tiles of a RAF.

- *A stop LibRaw feels late* (T327, 2026-11-25, ADR 0027 W5-Q1; from the backlog, owner
  2026-12-01): the progress handler is asked only between LibRaw's stages, so a stop takes
  220–350 ms on a whole-image render of an ARW and up to 1.3 s on an X-Trans RAF. LibRaw's
  `setCancelFlag()` might stop sooner. A task only if a stop is felt late.

(T444's review and its independent review, 2026-12-05.)

- *A cut ORF with an understated strip could open:* the shim ignores short reads of LibRaw's
  Olympus decoder when `unpacker_data`'s `data_offset + data_size` lies in the file. LibRaw takes
  both from IFD0's first strip only, and the decoder reads on in 64 KiB blocks and fills a short
  read with old bytes without a data error. So an ORF with more than one strip, or with a
  StripByteCounts smaller than its data, would open as not damaged when cut after the first strip.
  No such ORF is known (every ORF in `PW_TESTDATA` has one strip ending at the file's last byte).
  A possible hardening: ignore the count only for a single short read of less than 64 KiB (not
  measured that a complete file always gives exactly one). A task if such a file is seen.
- *Other decoders that read past the end of a complete file:* the exception is for the Olympus
  decoder only. A Nikon D850 NEF was seen refused with "1 bytes missing"
  (`docs/analyses/2026-12-03-raw-engines.md`), perhaps the same case; no such file is in
  `PW_TESTDATA`. A task when a complete file of another format is seen called damaged.
- *No cut CR2 is tested:* `damaged.rs` opens the complete CR2 files but cuts only ARW, RW2, DNG
  and ORF files. A task if a cut CR2 is seen to open.

## Thumbnails (`pw-thumbcache`)

- *RAF thumbnails from the large JPEG* (review of T159/T160, 2026-11-16; from the backlog, owner
  2026-12-01): a RAF has only a 160 px thumbnail and a 4416 px JPEG, so each contact-sheet
  thumbnail decodes the large JPEG. A task only if a folder with many RAF files is found slow
  (a scaled decode or a cached mid-size preview).

## The view core's engine tests (`rawstride-viewcore/tests/engine.rs`)

- **The texture budget test failed under a slowed frame** (T438, 2026-12-05): with a temporary
  250 ms sleep in `Screen::frame` (longer than the 150 ms dwell),
  `the_texture_budget_holds_while_stepping_through_a_folder` failed in both of T438's runs. It has
  not failed in CI or in `check.ps1`, and its cause was not looked into. A task like T438 only if
  it fails without the sleep. (The fine details test that failed there too is T440.)

## The tested state (`tools/test-state.ps1`)

- **A change of only line endings is not seen** (T383, 2026-11-30): `git diff` normalises line
  endings (`.gitattributes`), so a tracked file where only CRLF or LF changed gives the same
  `Tested state`.

## The commit message hooks (`tools/git-hooks/`)

- **Attribution is caught at the start of a line only** (T492, 2026-12-09, as the task decided):
  a "Generated with …" or "Written by <tool>" inside a sentence passes, while a body line that,
  wrapped, happens to start with "generated by" is refused although it is no attribution. No such
  line in the 1,201 commits scanned at the review.

## The check (`tools/check.ps1`)

- **A caller's `CARGO_ENCODED_RUSTDOCFLAGS` turns off the doc step's `-D warnings`** (T493,
  2026-12-09, accepted at its cold read): Cargo reads that variable before `RUSTDOCFLAGS`, so with
  it set, a rustdoc warning no longer fails the step. It is not set on the machines in use or in CI.

## The measuring examples (`pw-imagecheck`, `pw-metadata`)

- **The check of the work folder** (T393, 2026-12-01; the folder inside a source folder is
  refused since pull request #11, 2026-12-05): `planned_path` takes an ancestor that exists but
  cannot be canonicalized (for example on some RAM disks) as missing, so a folder the old check
  refused may be accepted there. On Unix a source given as `new/../a.dng`, where `new` is the missing
  work folder, is not compared. On Windows a missing part that reads as a drive (`c::…`)
  replaces the path. All found by a code read, none seen.

## The test inventory (`docs/test-inventory.md`)

- **`pw-loupe`'s count is 2 short** (T401's map, 2026-12-02): the inventory says 1,838 tests;
  `crates/pw-loupe` has 1,840 `#[test]` lines (1,839 in `src`, 1 in `tests/exe_resources.rs`).
  Not looked into; corrected by the next task that updates `pw-loupe`'s row.

## Old prototypes

- **The Tauri prototypes' lock files** (T224, 2026-11-20, as T207 accepted the prototypes' broken
  icon path): the prototypes' `run-*.ps1` and `build-*.cmd` seed a missing `Cargo.lock` by copying
  one in. `p2`, `p3`, `p6` and `p6b` copy the root `Cargo.lock`, which has had no Tauri since
  T207, so Cargo resolves Tauri afresh; `p6c-gpu-memory` copies `p6b-gpu-ppg`'s, which is gone, so
  `run-p6c.ps1` (line 25) stops at once and `build-p6c.cmd` (line 7) resolves afresh. A lock file a
  build writes shows in `git status` and is not committed (it would bring the `glib` alert back).
  The prototypes are history and not built; a task only if one is to be run again.

## For developers

Items a user cannot notice. Read when a task in the area is written.

### The map (ADR 0028)

- *Little room under the size limit:* the built-in map data (`natural-earth.rsmap`) is
  15,672,111 bytes, 56,529 below L2-Q4's limit of 15 MB, and `natural-earth-convert` writes
  nothing above it. Renewed Natural Earth data may exceed it; the owner then decides (the zoom-4
  level, another tolerance or a higher limit). From T557.
- *Set Position for Marked with a Missing image is not tested:* the code leaves it out, counts it
  in the question's line and clears the Missing status text when the question is asked
  (`ask_set_position`), but no test covers it. From T593. Kept at the sort after L5 (owner,
  2026-12-18): the test is added the next time `ask_set_position` is changed.

### The catalog (ADR 0030 K1–K5)

- *The Search kind is no longer opened:* since K-Q131 Search the Catalog searches in All Photos,
  so no code opens a `CatalogKind::Search` tab; its branches in `main.rs` (an empty search that
  empties the tab without a query) and its tests remain. Removed the next time that code is
  changed. (Review of T620, 2026-12-19.)
- *A NUL character in the search:* the trigram tokenizer skips it in a stored value, and one in a
  long search word would cut the query short. XMP text cannot hold it. (Review of T453,
  2026-12-05; not run.)
- *Case-sensitive folders not tested:* the index takes a file name's spelling from the disk, so
  two names that differ only in case in a folder with Windows' per-folder case sensitivity
  should stay two images. No test shows it: Windows refused to set the flag on the test's
  folder. (T463's review, 2026-12-06.) A task only if seen in use.
- *A failed folder add at Save:* the run for a folder added at Save starts from the draft before
  its `AddRoot` batch is answered (T464 point 2b). If that batch fails (for example a full disk)
  while the index's own batches succeed, image records can be left under a folder the catalog
  does not list, and nothing removes them. (T464's review, 2026-12-06.) A task only if seen in
  use.
- *RawStride's other reads count only through input:* the info panel's, sort and filter reads on the
  disk make the index give way only through the key, click or scroll that started them and the 5 s
  after (K-Q43). The metadata window's read counts until it is answered (T714). (T466's review,
  2026-12-06.) A task only if seen in use.
- *A folder opened during a long Update Catalog:* its folder check reads the folder's new images
  between the change check's chunks, and the change check reads them again later (it listed
  before, and its own reads are not filtered). Costs time only. (T469's review, 2026-12-07.) A
  task only if seen in use.
- *A folder check beside a change check that fails* (the metadata reader fails or the disk goes):
  the folder check's Missing and found marks are dropped with the change check's (T467's deferred
  marks); the next check of that folder records them. (T469's review.) A task only if seen in use.
- *Path matching per answer over every tab* (T481): each filter-read answer and each succeeded
  write is matched against every file of every tab on the window thread (`Tabs::matching_file`,
  allocation-free for ASCII names since T481's review), so a large catalog tab makes a folder's
  filter read cost more per image. K5's hand check found no slowdown (`latency.ps1` in a folder
  tab: median 5.6 ms with a 10,000-hit catalog tab open, 5.2 ms without). A task only if seen in
  use.
- *The startup window test's `Opening` checks* (T486): a small catalog may open before the first
  frame, and the test then skips its status-line and greyed-command checks (it says so); the
  shell's tests cover `Opening`. A delayed opening for the test is a task only if it is needed.
- *A test that fails now and then:* `catalog_search_releases_the_reader_for_starting_a_new_catalog`
  (`main.rs`) sometimes found `can_start_new()` false: once each in T518's run, the reviewer's run
  of T519 and a repeated run of T521, always within the whole `check.ps1` run. T523 (2026-12-11)
  made the test wait for the newest library answer before `turn_off` (the probable holder, a
  library request's `Reader` in the query worker) and put `catalog.state()` in the assertion's
  message. The cause is still not shown: the test alone passed 100 of 100 runs both before and
  after the wait. If it fails again, the message's state says what held the file; a task then.
- *Two copies of an export's folder join:* `export_targets` (`catalog_scan.rs`) joins the
  original's folder and the link's subfolders itself, while the query uses `export_location`
  (`rawstride-catalog`, T566). They agree today; `export_targets` is made to call
  `export_location` the next time that code is changed. (T566's review, 2026-12-14.)
- *Each frame lists every waiting write:* while ratings or turns of many images are being written,
  `pending_paths` of the two stores goes through all of them in each frame: about 2 ms for 10,000
  images on the machine of T703. A task if it is seen. (T703, 2026-12-25.)

### Thumbnails (`rawstride-thumbcache`)

- *The worker tests' waits do not say what they saw:* `next_event` ("timed out waiting for
  thumbnail") and `wait_until_nothing_in_flight` ("the request came back in time") in
  `worker.rs`'s tests name what they waited for but not the state they saw, as `docs/TESTING.md`
  §4.8 asks. Corrected the next time those tests are changed. (T599's review, 2026-12-18.)

### The interface (egui)

- *The metadata window's position workaround may be needless:* `main.rs` still replaces the
  remembered `AreaState` after `current_pos` for egui 0.37's fault, which egui 0.38.0 fixed
  (#8955). T601's hand check (owner, 2026-12-18) passed with the workaround in place, so it does
  not show that it can go. Removed, with a hand check of the window moved by its title bar, the
  next time that code is changed.

### Documents

- *The tested ExifTool version:* `docs/distribution.md` ("Making a release") says that
  `third_party/README.md` and `docs/building.md` name it; `building.md` names only the lowest
  version. Corrected the next time that section is changed (T542's cold read).

### Tests that fail now and then

- `every_view_is_converted_to_the_display_after_its_reduction_and_the_focus_map_is_not` (`rawstride-viewcore`,
  `core.rs`) waits 200 ms and then compares counts that the workers still change. With 24 copies at once on Linux it
  failed in 33 of 288 runs without T715 and 21 of 288 with it; not seen on GitHub. To be corrected with the next
  change of these tests.
- `a_folder_being_changed_refuses_the_write_until_something_is_changed` (`main.rs`, T686) failed
  once on GitHub (Windows, run 51644625015): "expected painted text The 2 marked", in its last
  change. It passed in the two runs before. The cause is not known: 72 runs on Linux under load
  passed, and 45 with the file's read, the tracks' preparation and the frames delayed. Since then the
  message says which texts were painted, and where.
  A probable cause, seen 2026-12-26 (T707), not proven: the test's `change_folder` starts a real
  rename of its folder and lets the program go on with it, so the rename can end, and the window
  close, before the test has. With the tracks' thread delayed by 500 ms this test and
  `the_buttons_and_the_reason_are_seen_in_a_low_window` failed in 5 runs of 5, and
  `the_line_goes_in_the_very_frame_of_the_choice` in 1 of 5; without the delay in none of 24.
