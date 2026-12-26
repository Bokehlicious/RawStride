# ADR 0028 L7: the chain

The Match GPX Track window and its writing (ADR 0028 §2.4, the walkthrough §4.15, L7-Q1–L7-Q55 §4.17;
the owner, 2026-12-23). Written by the reviewer, 2026-12-23, the last task's lines first.

**The two parts approved by the owner, 2026-12-23** (L7-Q2, L7-Q3): L7a writes nothing, L7b writes; one
hand check when both are done; the code stays on the branch `l7/match-gpx-track` until then. The owner
works from the phone, so `check.ps1` runs on GitHub on that branch; while working on Linux a crate may be
checked on its own (`-p`), an exception from `AGENTS.md` §5 for this chain (owner, 2026-12-23). No task number is given until the
task before it is Done (`reviewing.md` §6 point 5).

**Chain review (2026-12-23, a fresh agent; the reviewer checked in the code the findings that a wrong
position, mark or write rests on):** the order holds; task 5 needs task 4's answer per image. Its
findings are written below as requirements ("Chain review:") of the task they concern. Tasks 3 and 4
were split after it (L7-Q17), and its questions were decided the same day (L7-Q12–L7-Q16, and L7-Q5 and
L7-Q6 changed).

Built on (read in the code, 2026-12-23): `read_gpx` and `TrackMatcher` (`rawstride-map`); the position
batch of Set Position for Marked (`start_position_batch`, `metadata.rs`) and its write, which checks
again on the file whether the image has another position; the reading of positions
(`request_positions`); the map's drawing (`map_draw.rs`) and its tiles; the window of Adjust Capture
Time… (`draw_capture_window`), which already waits for capture times.

**Found in the code:** the capture time the tabs keep (`CaptureTime`, `sort.rs`) has neither the time
zone nor the fraction of a second, which the matching needs (L6-Q7). The position batch has no Stop;
only the import has one. `local_offset_seconds` (`tasks.rs`) gives the computer's zone as it is today, not
at the given date, so it cannot suggest the zone of L7-Q5.

## Part L7a: the window, nothing is written

1. **What the images hold** (T677, done; `rawstride-metadata`). The user notices nothing. For the chosen images: the capture time in use
   (ADR 0020: XMP before Exif) with its fraction and its own zone, and whether the image has a position,
   the camera's included; or that it could not be read.
   - The same answer in a folder tab and a catalog tab.
   - A zone is never made up: without one the image has none.
   - An image that could not be read is never taken as one without a position.
   - Chain review: time, fraction, zone and position come from one new read of the file. The reading in
     `rawstride-metadata`'s `read.rs` already puts XMP before Exif with fraction and zone; the catalog
     has neither.
   - Chain review: a zone that is there but cannot be understood is told apart from no zone, so another
     zone is never used for it silently (L7-Q14).
   - Chain review: the read can be cancelled; it holds back later writes in the worker.
2. **The window's calculation** (T678, done), without drawing. From the files, the images and the choices: which
   image gets which position, and every count the window shows (L7-Q4–L7-Q9, L7-Q11).
   - The GPX files are read away from the interface's thread; time and memory for a file near the
     100 MB limit are measured (T675, L6-Q10).
   - The same file added twice counts once. A file can be taken away again.
   - The number on the button is the number of images that would be written.
   - L7-Q5: an image without a zone gets the computer's as on its own date, tested with a summer and a
     winter date, unless the user has chosen another. The clock's error is always 0 (L7-Q6). The feature
     `Win32_System_Time` is added here (L7-Q16).
   - Chain review: images that cannot be written are left out and counted, as Set Position for Marked
     does: a file type without metadata support, an export, an image missing from its disk. An image
     that could not be read has its own count and is never written, whatever the box says.
   - Chain review: an altitude the write refuses (beyond 100,000 m) counts as none, so it does not fail
     the image.
   - Chain review: the tracks are prepared away from the interface's thread, and only when the files
     change. A late answer from a file taken away, or after the window closed, is thrown away.
3. **The window.** Edit ▸ Match GPX Track…; the files, the images, the zone when some image has none, the
   longest gap, the two boxes, the map with the track and the images, the counts. The write button is there but
   greyed until L7b.
   - The map moves and the counts change as the user types, without the window stopping.
   - Closing the window forgets the files (L-Q16) and stops the reading.
   - Chain review, split (L7-Q17): **3a** the window with the files, the choices and the counts;
     **3b** its map.
   - 3a shows the line of L7-Q19 only when there are such images, and "no track" before a usable file is chosen.
   - The owner's GPX files are at most a day long, with a few thousand images (owner, 2026-12-23): no solution of
     its own for very many images.
   - Chain review: reached from the Edit menu in the contact sheet and the map (not the preview, L7-Q20), in folder and
     catalog tabs. Greyed with no images shown and while a batch or a save of metadata runs, so no
     capture time is read that is about to change. With only images on disks not connected it says
     "Volume not connected".
   - Chain review: the marked images are those of the shown list, otherwise the whole list; never only the
     current one. Both choices are fixed when the window opens. It closes if its tab is replaced.
   - Chain review: it counts as an open dialog wherever the program asks for one; the lists are written by
     hand (`catalog_answer_held` among them).
   - Chain review, 3b: the map has its own state and its own use of the tiles, not the tab's, and a long
     track is thinned out for the drawing only.
   - 3b (T682; L7-Q30): a preview in the window; it zooms to the track, and shows only the track and the matched images. No
     heading.
   - **3b in two (L7-Q35).** **3b-1** (T682, done): the map with the track, its view, wheel, focus and tiles. **3b-2** (T683, done): the images
     on it, from T682's first draft and its cold read:
     - Exactly the images of `MatchResult::to_write`, at the positions that would be written, from the same result as the
       counts and the button, in the same frame; none of the tab's other pins, none of those left out.
     - Grouped in the frame itself and not by `MapClusters`, whose old pins stay until its thread answers; again only
       when the images to be written or their places have changed. Pins with numbers as the Map view's, over the line.
     - L7-Q19's images yellow, a pin with a number too if any of its images is one; `ImageToWrite` gets
       `in_clock_change`. The line of the counts ends "(yellow)" (L7-Q31), so `match_gpx_text.rs` is in the task.
     - While "Calculating…" the track stands without images. A change of the images never moves the view.
     - Clicks on pins do nothing.
     - Tests: the pins and their places when the zone, the list, a box and the gap change.
   - **3a in two (L7-Q22).** **3a-1** (T679, done): the command, the window, the images and their read, every list of open
     dialogs, closing. **3a-2** (T680): what follows, from T679's first draft and its cold read:
     - *GPX files:* "Add…" opens Windows' file dialog for one or several `.gpx` files; the function that takes the
       chosen paths is one of its own, so that no test opens the dialog. Paths are made absolute. A row for each: its name, a
       button that takes it away, and "Reading…", its error, or its number of tracks, the times it covers and its
       skipped points when there are any.
     - The times are local, never those of one country: in the zone the user has chosen, otherwise the computer's
       as on that date, with the offset written out; the first and the last each with their own offset and date.
       In UTC, said so, when the zone cannot be had or understood. `computer_zone.rs` goes only from local time to zone
       today: it gets the offset at a UTC moment, given by the test in tests.
     - *Time zone:* shown only when some image read has none of its own, with their number; empty is the
       computer's; the field, hint and errors of Adjust Capture Time (`parse_zone`).
     - *Longest gap in the track:* a drag value, whole minutes, 1 to 1,440, five from the start.
     - Two boxes, ticked: "Leave images that have a position as they are", "Include altitude".
     - *The counts,* one line each and only when not 0: those that get a position; how many replace one; left
       because they have one; no position, by each reason; L7-Q19's line. "Write {n} Images", greyed until 4b.
   - **3a-2 in two (L7-Q23).** **3a-2a** (T680, done): the files, their rows and times, no track and calculating. **3a-2b** (T681, done):
     the zone field, the gap, the boxes, the counts and the greyed button, as above, and from T680's cold read:
     - The zone in use is worked out before the rows are drawn: the field's only while it is shown, otherwise the
       computer's. If it changes during a frame, another frame is asked for. While the typed zone cannot be understood
       the rows' times are in UTC. A hidden field keeps its text but changes nothing. A text with an error is
       `ZoneChoice::NotUnderstood`, never the computer's zone.
     - The zone field, the gap and the boxes have fixed ids, or typing loses the focus when a line above comes or
       goes. Test: typing goes on when the last metadata answer and a file's answer arrive.
     - T679's lines for the images left out move to the counts, below the choices. Without a track only the reasons that
       do not depend on one are counted.
     - The button: "Write {n} Images", "Write 1 Image", and "Write Images" when there is none, it is calculating or some chosen image
       is not read yet; greyed then in 4b too (L7-Q27).
     - Escape in a field closes the window (L7-Q24).
     - A test with the real readers: images with a capture time and a zone of their own, one matched and one outside.

## Part L7b: the writing

4. **The write with Stop** (L7-Q10). The button closes the window and starts the batch; Tasks shows the
   progress and Stop.
   - Protects the files: each file is its own safe write. With the box ticked, an image that has got a
     position since the window counted keeps it. A RAW file is never changed. Stop never breaks a write
     that has begun; it only leaves out those not begun.
   - Never two batches at once. Closing the program works as Stop (L7-Q12).
   - Chain review, split (L7-Q17, L7-Q39): **4a-1** (T684, done) the write to one image; **4a-2** (T685, done) the run in
     `rawstride`, its Stop and its answers; **4b** the button and the row in Tasks.
   - **4b in two (L7-Q45).** **4b-1** (T686, done): the RAW files that share a sidecar, the texts at exit, `catalog_rating_known`. **4b-2** (T687, done), from T686's first
     draft and its cold read:
     - *The button* can be pressed when `match_gpx_write_text` gives a number; never by input from the file dialog's time, nor in the frame of
       Escape or Cancel. The images written are those of the same `MatchResult` as the counts and the map.
     - *The start:* `refuse_writes`, then `start_matched_run`, in a free function that takes `&mut impl MetadataSubmit`, as `start_position_batch_on`: `Loupe` holds the
       real worker. Started, the window closes; refused, it stays, with `write_running_text` in the status line and a repaint, since that line is drawn first.
     - *Tasks:* "Writing positions: {answered} of {total}", the thin bar and Stop; after Stop only "Stopping…". An action of its own: `TaskAction::Stop` is the
       import's. The same text in the status line of both views (L7-Q42), as `capture_batch_status`.
     - *Repaint* while it goes on, and `follow_metadata` in `App::logic` while the window is hidden (L7-Q41); today only for a folder's delete.
     - *Pins:* a map of its own; a pin moves at its image's own answer, to the numbers of the edit. The last answers are handled before the map is cleared.
     - *The end:* `take_matched_run_done` in every frame; failures and notices go into Tasks' error list. The notices' texts in `batch_written` are taken out and shared.
     - "Apply to {n} Marked" greyed with `WaitForWrites`. The positions a map waits for are read after the run, as for Set Position for Marked. The `allow(dead_code)`
       is removed. The change log's line. L7-Q43 into `known-limits.md`.
     - Tests: in a frame `follow_metadata` sends to the real worker once fewer than six are unanswered; a template's batch that starts while the window is open; a run that ends at once since
       the worker has stopped; Stop while an import runs; an image left as it was keeps its pin.
   - T684's cold read, 4a-2:
     - `ImageToWrite` carries the `ImageTime` the window read. Six decimals, the altitude in metres with one; no
       minus sign on a value that rounds to zero.
     - The run has a slot of its own, as the capture batch, not `editor.batch`, where `save_edits` would drop the
       metadata window's save without a word. An image whose position that save sets or removes before its turn is
       not sent, and is left as it was.
     - `is_pending`, `write_pending` and `for_each_pending_write` know its images until they are answered or not
       reached, so that moves, deletes, folder changes and Open in wait.
     - At most six unanswered writes. Answers can come in another order than sent. One failure stops nothing else.
     - *Failed* says whether the file is certainly unchanged, was replaced, is under its backup's name, or is not
       known (sent, but the worker stopped). `Unchanged` is never counted as written.
     - Closing the program stops the run first; one done but not taken is counted too, and the number not reached
       is given apart. A file still unanswered after the wait may or may not have been written.
   - T684's cold read, 4b: two RAW files of one name are left out and counted in the window (L7-Q38); repaint while the run
     goes on; "Apply to {n} Marked" greyed; pins of its own (`start_batch_with_pins` clears the others'); the reads
     that wait for a batch; the box at exit also when images were only not reached.
   - T685's cold read, 4b: `refuse_writes` before the start, as every other start in `main.rs`; refused, the window stays with its
     files. `catalog_rating_known` takes `is_pending` for a waiting rating: ask the ratings only. The text at exit for a write whose
     outcome is not known.
   - T685's build, 4b: a metadata window with unsaved edits keeps the read its edits were made against (`read_arrived` in
     `main.rs`). If the run writes that image meanwhile, a later save of Location Created puts the old position back there
     (`keep_location_position`); the one in XMP, which is used first, stays. Other writes under an open form look the same. Decide
     in 4b, or note it as a known limit.
   - T685's cold read, 5: a line for the images left out because their position was changed in the metadata window.
   - Chain review, 4a: one answer per image: written, left as it was, failed or not reached. A write that
     changed nothing is not "written"; today's batch counts it so.
   - Chain review, 4a: with the box ticked the check on the file keeps **any** position, also one closer
     than 0.0001°, which Set Position for Marked writes over; that command keeps its rule.
   - Chain review, 4a: few writes are sent at a time, as in the capture time batch, so that Stop has effect
     and ratings and rotations given meanwhile are written between them.
   - Chain review, 4a: a RAW file moved or deleted before its turn fails and leaves no sidecar behind at
     the old place.
   - Chain review, 4a: the run is a kind of its own, so Set Position and Remove Position never show its
     summary or its Stop.
   - Chain review, 4b: the window closes only when the batch has started; refused, it stays with its files.
   - Altitude is written when the box is ticked and the track has one; an altitude that belonged to a
     replaced position is never kept (L5-Q7).
5. **Afterwards** (L7-Q1). A summary with written, failed and not reached, and Mark Written Images.
   - Exactly the images written are marked, never one that was left as it was, since Remove Position
     acts on the marked ones.
   - It is right also when the tab has been changed, filtered or reloaded meanwhile.
   - Chain review: the images are found by path when the button is clicked. A written image becomes the
     current one and the preview closes, since Remove Position acts on the marked images only in the
     contact sheet and the map, and only when the current one is among them. Greyed when the tab is gone.
   - Images hidden by a filter are not marked; the text says how many (L7-Q13).
   - Chain review: the summary waits for other open dialogs.
   - **5 in two (L7-Q53).** **5a** (T688, done): the window with the numbers, and when it is shown. **5b** (T689, done), from T688's first draft and its cold read:
     - *The button* marks exactly the images whose outcome is `Written` and that are in the tab's `visible` when it is clicked; the marks there were go. One image alone is marked too: `Tab::click_group` clears the
       marking for one. The first in display order becomes current, the list scrolls to it, the preview closes, and the window closes. `cancel_pending_current_after_move` as for other clicks.
     - *Greyed* when the tab is gone, nothing was written, none of the written images is shown, or the tab's list is not known yet: a folder tab with a star or label filter shows nothing until its ratings are read
       (`star_label_list`), and a catalog tab whose query is unanswered can lose its marks when the answer comes. Nothing is said of images not shown before that either. Decide then whether `catalog_answer_held` names the window.
     - *Found* in one pass over the tab, by resolved path and `same_path_key`: `TabFiles::position` for each is quadratic, and `positions_in` compares exact paths. Offline ones are left out. Worked out again only when `Tab::change_value` changes.
     - *The lines* of L7-Q50; the filmstrip's number as `images_not_in_strip`. That failed ones which may have the position are not marked (L7-Q51).
     - Remove Position is then enabled and asks for exactly those; for one image only when its Location is read.

Then the owner's hand check of both parts, after the walkthrough (§4.15).
