# T539. A rating, turn or capture time written by RawStride shows in every catalog tab — Done

- **Why:** the backlog sort after ADR 0030 K6's last hand check (owner, 2026-12-12): two known
  limits become this task, since a catalog tab shows an old value after RawStride's own write.
  (a) After Adjust Capture Time…, a catalog tab's Capture Date filter uses the old time until F5
  (T475). (b) A rating or turn whose write is answered after the user left the catalog tab shows
  its old value there until F5 (T481).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/metadata.rs`, `ratings.rs`,
  `orientations.rs`, `catalog_tab.rs`, `filter_values.rs`, `tabs.rs`, `main.rs`,
  `docs/test-inventory.md`.
- **Model:** Opus — more than four files, answers that arrive while tabs change, and the
  cold read found contradictions with the code.
- **What:** (find functions by name; line numbers move)
  1. **The written value travels with the answer (`metadata.rs`).** `WriteAnswer` gets a field
     `value: Option<WrittenValue>`, with `pub(crate) enum WrittenValue { Rating(Rating),
     Turn(u16) }`, deriving what `WriteAnswer` derives. At `WorkerEvent::RatingWritten` and `OrientationWritten` with `Ok`, it is the
     value of the write with that id and path, taken from the store's `sent` **before**
     `written(…)` removes it; a small reader in each store gives it (`RatingStore::sent_rating`,
     `OrientationStore::sent_turn`, both `(id, &Path) -> Option<…>` and `pub`, since the stores
     are in the library and `metadata.rs` is in the program). A failed write, an editor
     save, "Apply to All Marked" and a capture-time write have `None`.
  2. **Every catalog tab gets it (`main.rs`, `note_catalog_write`; `catalog_tab.rs`).**
     `note_catalog_write` takes the `WriteAnswer`. With a `value`, the known rating, or the known
     turn, of the file is set in every catalog tab listing it, whichever tab is active, and the
     other of the two is left as it is; the metadata cache is not asked. `CatalogSearch` gets
     `pub fn note_rating(&mut self, path: &Path, rating: Rating)` and `pub fn note_turn(&mut self,
     path: &Path, turn: u16)` for it, each changing only its own value. Without a `value` the
     function does what it does today, with `note_written` (the active tab's shown values). Offline files are skipped and paths are
     matched with `Tabs::matching_file`, as today. The function's comment says the new rule.
  3. **The written capture time (`main.rs`, `follow_capture_answers`; `tabs.rs`).** For each
     `CaptureAnswer` whose `new` is `Some` and parses with `CaptureTime::parse`, a new
     `pub fn note_capture_written(&mut self, cwd: Option<&Path>, path: &Path, time: &CaptureTime)
     -> bool`, for every **catalog** tab and every file in it that is not offline and matches the
     path:
     - the tab's `known` entry gets `xmp_capture_time = Some(time.as_str().to_owned())`, so a later switch to the tab
       does not bring the old time back through `begin_known`;
     - the tab's filter values get it through point 4.
     It returns whether the **active** tab is one of them and its applied filter needs
     `Group::Exif`; then `exif_arrived` is set, so the existing `follow_filter_values` filters the
     tab again in the same frame.
  4. **The filter value of a known entry (`filter_values.rs`).**
     `pub fn set_known_capture(&mut self, path: &Path, time: &CaptureTime)`: for an entry
     that is `known`, `ImageValues::set_value(Field::CaptureDate, …)` with the time's
     `capture_seconds` as a `Value::Date`. That keeps the other values and does nothing when the
     Exif group is not read. Any other entry is unchanged: folder tabs follow the write as today
     (`record_xmp_capture`).
  5. `record_xmp_captures`, `record_xmp_capture` and `publish_exif` are **not** changed: a read that
     belongs to another tab's load can be older than this tab's search, so it must not change a
     known entry. Only a write's own answer does.
- **Tests to add:**
  - `metadata.rs`: a successful rating write and a successful turn give their value in
    `take_written`; a failed one gives `None`; two ratings of one image sent in a row give the
    first value with the first answer. The existing tests that build a `WriteAnswer` get the field:
    `None` everywhere except the successful rating in
    `the_writes_of_an_editor_save_and_a_rating_key_hand_on_their_paths` and the successful turn in
    `a_turn_is_shown_at_once_written_and_confirmed`, which expect their value. Nothing else in
    them changes;
  - `catalog_tab.rs`, beside `note_written_changes_only_the_written_paths_rating_and_turn`:
    `note_rating` keeps the turn and the capture time, `note_turn` keeps the rating, and an
    unknown path changes nothing;
  - `filter_values.rs`: `set_known_capture` changes Capture Date and keeps camera, lens and IPTC
    values; an entry without a Capture Date gets one; an entry that is not known is unchanged.
  - `tabs.rs`: `note_capture_written` reaches two catalog tabs listing the image, under another
    spelling of the path too, not an offline file and not a folder tab; its answer is true only for
    the active tab with a filter on Exif.
  - `main.rs`, through the window, beside `rating_key_refilters_and_persists_in_both_catalog_tabs`
    and with its `SearchWindow::with_writes`:
    - a rating written while a tab that does **not** list the image is active (with an active tab
      that lists it the test passes today): search for "birch" (`paths[1]`, in `Other\Photos`,
      which the fixture's folder tab does not list), then `add_same_search_tab`; in the second
      catalog tab press the key and, **without drawing a frame**, `Command::NextTab`, which wraps
      to the folder tab. Assert that the active tab does not list the image and that
      `metadata.write_pending(&path)` is true. Draw frames until it is false. Both catalog tabs'
      `known` have the new stars and turn 6, and each tab made active again shows the new stars;
    - the same with Ctrl+Right: the turn goes from 6 to 3, and the stars are unchanged;
    - Adjust Capture Time… in a catalog tab with a Capture Date row. The fixture's images have no
      capture time, so first write `-EXIF:DateTimeOriginal=2024:03:15 10:00:00` to them with
      `ExifTool`, as the fixture writes its tags, and give their catalog rows the same
      `capture_time`, as `month_limits_hits_and_opens_filter_with_its_capture_date_row` does.
      Open the month tab (March 2024), choose Image ▸ Adjust Capture Time… with one image
      current, draw until `window.reading()` is `None`, set 31 days with
      `CaptureWindow::update_inputs` and click "Apply". Draw until `capture_batch_progress()` is
      `None` (`draw_frame` does not call `Loupe::finish_capture_batch`, so do not wait for the
      summary). The image is gone from the tab's `visible`, still in `files`, and no query was
      sent (`assert_no_query`). After a switch to another tab and back it is still out.
- **Not in this task:** the order of a catalog tab sorted by capture time after such a write (it
  follows at F5 or the next search, as after every write there); an image that the new value makes
  fit the search but that the tab does not list (K-Q56); an answer without a new time (the write
  may or may not have happened); values written by another program; a search, sort or F5
  whose query reads the catalog before it has stored the write (accepted, T480); a rating or turn
  still pending when an editor save or capture-time write of the same image is answered, and that
  then fails (as today).
- **Rules:** `AGENTS.md` §3; `README.md` rules 5, 11 and 12.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Added from the backlog sort after K6's last hand check (owner, 2026-12-12). Waits for its cold read |
| 2026-12-12 | Open | Cold read (fresh agent): the design fits and the named files are enough; the order in the frame, the tab switch and the Exif values of known entries checked against the code. Fixed in the text: the rating and turn tests need an active tab that does not list the image, since they pass today otherwise; the capture-time test needs images with a capture time; which existing tests expect a value; `pub` across the library and the program, and the two `CatalogSearch` functions; `set_value` for the Capture Date; a test for `catalog_tab.rs`; two more limits under "Not in this task". Set Open |
| 2026-12-12 | Ready for review | Applied confirmed rating, turn and capture-time writes to online hits in every catalog tab. Added seven regression tests, including the three window cases with ExifTool. All checks passed with 4223 tests passed, 140 ignored by default and 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD fea0c64755a462ca904c7612c3af61abc468eb65<br>Tested state: files 3ab049c8f3b3e1d9ded66c025a9cf7c5da827eef2fa8ce6df52155ef61e183b9<br>Tested state at end:<br>Tested state: HEAD fea0c64755a462ca904c7612c3af61abc468eb65<br>Tested state: files 3ab049c8f3b3e1d9ded66c025a9cf7c5da827eef2fa8ce6df52155ef61e183b9<br>Tested state: unchanged during the run |
| 2026-12-12 | Done | Review (reviewer): points 1–5 are done as written and every named test is there. The value is taken from the store's `sent` before `written` removes it; an answer without a value follows the old way; `record_xmp_captures`, `record_xmp_capture` and `publish_exif` are unchanged. The existing tests changed only by the new field, with a value in the two the task names. Only the files of the task's list are changed. Reviewer's `.\tools\check.ps1`: all seven steps OK, 4223 passed, 0 failed, 140 ignored, no clippy warnings, `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: unchanged during the run` (HEAD fea0c64, files 3ab049c8…, the same as the agent's run). No extra code review (one crate, seven code files). No new owner decision. Leftovers: none new; the two known limits were removed when the task was written, and the path matching per answer is already in `known-limits.md`, "For developers". No line in `CHANGELOG.md`: catalog tabs are not yet released, and their Added lines cover it. |
