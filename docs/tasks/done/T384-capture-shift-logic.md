# T384. ADR 0020 C4a: the capture-time shift's plain logic in the shell — Done

- **Why:** ADR 0020 C4 (C4-Q1–C4-Q11, answered by the owner 2026-11-30, ADR 0020 §3.4, and §4 "For
  C4 and C5"): the "Adjust Capture Time…" window of C5 needs, without any drawing, which of the
  chosen images can be shifted, the cameras among them, the shift from its fields or from a known
  time, the time zone, the new times for the list, and the counts for the confirmation. First task
  of the chain T384 → T385 (T385 makes the texts of what this task computes). Nothing here is
  shown yet; C5 builds the window on it.
- **What the reviewer checked (2026-11-30, a code read):**
  - `crates/pw-loupe/src/sort.rs`: `CaptureTime` (about line 50), the checked local time
    `YYYY:MM:DD HH:MM:SS`, `parse` and `as_str`; `CaptureTimes` (about line 78) with `is_read` and
    `get` (XMP first, ADR 0020 C2). Re-exported as `pw_loupe::CaptureTime`.
  - `crates/pw-loupe/src/filter_values.rs`: `ExifSummary` (about line 16: `make`, `model`,
    `serial_number`); `exif_values_with_capture` (about line 114) makes the Camera text from make
    and model (about lines 140–148: the model alone when it begins with the make, ignoring case;
    either alone when the other is empty; both trimmed); `capture_seconds(&str)` (about line 44,
    private) turns a stored time into seconds with `day_number` (in `i128`, years 0000–9999).
  - `CaptureTime::parse` checks only the form, not the date: `2026:02:30` or `25:61:61` pass it;
    `shift_local` refuses them (`IptcDate::from_exif`, `date.rs` about line 375).
  - `crates/pw-loupe/src/selection.rs`: `Selection::targets` (about line 109) gives the images a
    command acts on (C4-Q1). C5 calls it; this task takes its result as a list.
  - `pw_metadata::date::shift_local(local, seconds) -> Option<String>` (`crates/pw-metadata/src/date.rs`
    about line 91): `None` outside the years 1–9999. `pw_metadata::capture_time::CaptureTimeChange`
    (`expected`, `shift_seconds`, `zone_minutes: Option<i16>`) is what the write is sent (T381,
    T382). `pw_metadata::{supports_sidecar, supports_embedded, supports_rating}`
    (`crates/pw-metadata/src/lib.rs` about line 254): a RAW written through its sidecar; a JPEG,
    TIFF or DNG written in the file; anything else cannot be written.
  - `crates/pw-loupe/src/lib.rs`: modules are declared at the top and what `main.rs` uses is
    re-exported with `pub use` (about line 61 on). `pw_metadata` already has a `CameraGroup`
    (`camera_data.rs` uses it), so the new group type is called `CameraShiftGroup`.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/capture_shift.rs` (new),
  `crates/pw-loupe/src/filter_values.rs`, `crates/pw-loupe/src/lib.rs`, `docs/test-inventory.md`
  (rule 12), and this task's own file (status and log).
- **Model:** Opus — one layer and four files, but many cases and a state (reading, ready) with
  rules that must fit C3's write exactly; the README's Opus case for state machines.
- **What:**
  1. **Shared helpers in `filter_values.rs`** (no behaviour change): move the Camera text of
     `exif_values_with_capture` into `pub(crate) fn camera_name(make: Option<&str>, model:
     Option<&str>) -> String` (empty when both are empty) and call it there; make
     `capture_seconds` `pub(crate)`. The existing tests stay as they are and must pass.
  2. **The new module `capture_shift.rs`** (doc comment: ADR 0020 C4, §3.4), declared in `lib.rs`
     as `mod capture_shift;`, with the public items below re-exported by `pub use` in `lib.rs`.
     No user-visible string literal in it (rule 13): every text is T385's. Every new type derives
     `Clone, Debug, PartialEq, Eq` (`ShiftParts` also `Copy`).
  3. **One image as the caller gives it:**
     ```rust
     pub struct ShiftImage {
         pub path: PathBuf,
         /// Both capture-time reads have come back (`CaptureTimes::is_read`).
         pub read: bool,
         /// The time in use (`CaptureTimes::get`): XMP first, otherwise Exif (C4-Q1, C3-Q3).
         pub time: Option<CaptureTime>,
         pub make: Option<String>,
         pub model: Option<String>,
         pub serial_number: Option<String>,
     }
     ```
     (derive `Clone, Debug, PartialEq, Eq`.) The caller (C5) gives the targets in the tab's order
     and, separately, the tab's whole file list `tab_files: &[PathBuf]` (the same path form).
  4. **Cameras (C4-Q4):**
     ```rust
     pub enum SerialPart { Any, Number(String), NoNumber }
     pub struct CameraKey { pub camera: Option<String>, pub serial: SerialPart }
     pub struct CameraShiftGroup { pub key: CameraKey, pub count: usize }
     pub fn camera_groups(images: &[ShiftImage]) -> Vec<CameraShiftGroup>
     pub fn camera_key(image: &ShiftImage, images: &[ShiftImage]) -> CameraKey
     ```
     `camera` is `camera_name(make, model)`, `None` when empty ("Unknown camera"; its serial is
     always `Any`, as C1-Q4 gives no Camera value for a serial alone). A serial number counts when
     it is not empty after `trim()`. For one `camera`, when the given images have **two or more
     different** serial numbers, each image's serial is `Number(trimmed)` or, without one,
     `NoNumber`; otherwise every image of that camera is `Any`. `count` is the number of the
     given images with that key (all of them, also those left out by point 6). Two cameras are
     the same only when their texts are equal exactly (`NIKON` and `Nikon` are two). Order: by
     `camera` compared without case, ties by the exact text, then `Number`s by their text
     (`10` before `9`), `NoNumber` after them; `camera: None` last. Every group starts ticked; C5
     keeps which are unticked and shows the groups only once the plan is `Ready` (make and model
     come with the reads). `plan_shift` computes the keys once, not per image.
  5. **The shift (C4-Q5) and the known time (C4-Q6):**
     ```rust
     pub fn parse_shift_field(text: &str) -> Option<u32>   // "" and spaces → Some(0); digits only
     pub fn shift_seconds(backwards: bool, days: u32, hours: u32, minutes: u32, seconds: u32) -> i64
     pub struct ShiftParts { pub backwards: bool, pub days: u64, pub hours: u8, pub minutes: u8, pub seconds: u8 }
     pub fn shift_parts(seconds: i64) -> ShiftParts       // normalized: 90 min → 1 h 30 min
     pub fn parse_known_time(text: &str) -> Option<CaptureTime>
     pub fn known_shift(known: &CaptureTime, current: &CaptureTime) -> Option<i64>
     ```
     `parse_shift_field` trims, takes only ASCII digits, `None` for a sign, a decimal, any other
     character or a number above `u32::MAX`. `shift_seconds` computes in `i64` without overflow
     (the largest fields fit), negative when `backwards`. `shift_parts` takes `unsigned_abs`;
     `backwards` is `seconds < 0`. `parse_known_time` takes `YYYY-MM-DD hh:mm:ss` after `trim()`
     (one space between date and time; nothing more), checks a real date (month 1–12, the day in
     its month, leap years), hour 0–23, minute and second 0–59, year 0001–9999, and returns the
     `CaptureTime` of the Exif form; anything else `None`. `known_shift` is
     `capture_seconds(known.as_str())` minus `capture_seconds(current.as_str())` with
     `checked_sub` (`None` when either gives `None`).
  6. **The plan (C4-Q1–Q3, C4-Q7–Q9, C4-Q11):**
     ```rust
     pub enum ShiftPlan { Reading { read: usize, total: usize }, Ready(ReadyShift) }
     pub struct ShiftRow { pub path: PathBuf, pub old: CaptureTime, pub new: CaptureTime, pub change: CaptureTimeChange }
     pub struct ReadyShift {
         pub rows: Vec<ShiftRow>,           // every image to shift, in the given order
         pub no_time: usize,
         pub unsupported: usize,
         pub shared_sidecar: Vec<PathBuf>,  // named (C3-Q16)
         pub out_of_range: Vec<PathBuf>,    // named
         pub sidecars: usize,               // rows that are RAWs (supports_sidecar)
         pub image_files: usize,            // rows that are JPEG, TIFF or DNG (supports_embedded)
         pub unchosen_partners: usize,      // rows with a RAW+JPEG partner not among `images`
         pub nothing_to_change: bool,       // shift 0 and no zone
     }
     pub fn plan_shift(images: &[ShiftImage], tab_files: &[PathBuf], unticked: &[CameraKey],
                       shift: i64, zone_minutes: Option<i16>) -> ShiftPlan
     ```
     - **Reading:** an image that `supports_rating` and whose `read` is false is not read yet;
       when any is, the answer is `Reading { read, total }` over **all** the given images that
       `supports_rating` (`unticked` is not looked at: the cameras are known only after the
       reads, and C5 offers no ticking before `Ready`; a RAW sharing a sidecar counts too), and
       nothing else is computed (C4-Q3). An image that cannot be written never makes the plan
       wait.
     - **Same folder, same stem:** two paths are in the same folder when their `Path::parent()`
       are equal as given (the caller gives one path form; no disk access), and have the same
       stem when their `file_stem()`s are equal ignoring ASCII case. "Another" file is one whose
       path is not equal to the image's.
     - **Each image**, in order, after leaving out those whose camera key is in `unticked`
       (not counted anywhere), gets the **first** of these that applies, so each is counted once:
       1. not `supports_rating` → `unsupported`;
       2. a RAW (`supports_sidecar`) when `tab_files` has another RAW in the same folder with the
          same stem → `shared_sidecar` (also when the other is not among the images; each of the
          two is named when both are);
       3. `time` is `None`, **or** `shift_local(time, 0)` is `None` (a time of the right form but
          an impossible date, such as `2026:02:30`, which `CaptureTime::parse` lets through) →
          `no_time` (the known limit "a shown time that cannot be shifted");
       4. `shift_local(time, shift)` is `None`, or its text does not pass `CaptureTime::parse`
          → `out_of_range`;
       5. otherwise a row, `new` being that `CaptureTime` and `change`
          `CaptureTimeChange { expected: old.as_str().to_owned(), shift_seconds: shift,
          zone_minutes }`.
     - **Partners (C4-Q11):** a row has an unchosen partner when `tab_files` has another file in
       the same folder with the same stem where one of the two is a RAW (`supports_sidecar`) and
       the other a JPEG (extension `jpg` or `jpeg`, any case), and that file is not the path of
       any of the given `images` (a chosen JPEG that is left out or unticked is still chosen).
       A RAW with a DNG or TIFF of one stem is not a pair. Each such row counts once.
     - `nothing_to_change` is `shift == 0 && zone_minutes.is_none()`, as the write's own
       `Unchanged` (`capture_time.rs` about line 309): a zone equal to the stored one is still
       sent, and the write answers it. A zone outside −840 to +840 minutes is the caller's to
       refuse (point 7); `plan_shift` does not check it.
     - `ReadyShift::can_apply(&self) -> bool`: rows not empty and not `nothing_to_change`.
  7. **The zone (C4-Q7):** `pub fn parse_zone(text: &str) -> Result<Option<i16>, ZoneError>`:
     empty after `trim()` → `Ok(None)`; `+hh:mm` or `-hh:mm` (two digits each, minutes 0–59) →
     the minutes east of UTC, `Err` beyond ±14:00, for `-00:00` (which means an unknown zone;
     `date.rs` refuses it in XMP), or in any other form (`Z`, `+2`, `+0200`, no sign).
     `+00:00` is `Ok(Some(0))`. `ZoneError` is a unit struct T385 gives a text.
  8. **The known time's reference (C4-Q6):**
     `pub fn known_time_reference<'a>(plan: &'a ReadyShift, current: &Path, images: &[ShiftImage],
     unticked: &[CameraKey]) -> Result<&'a CaptureTime, KnownTimeBlock>`, with
     `pub enum KnownTimeBlock { NoTime, NotShifted }`: `Ok(&row.old)` when the current image is a
     row; `NoTime` when it is among `images`, its camera key is not in `unticked`, and it was left
     out by step 3 of point 6 (no usable time); `NotShifted` in every other case (not among
     `images`, its camera unticked, unsupported, sharing a sidecar, out of range). It is called
     on a `Ready` plan only; C5 plans once with shift 0 to find the reference, since the shift is
     what the known time gives. The doc comment says both.
- **Tests to add** (in `capture_shift.rs`'s own `mod tests`):
  - `camera_groups`: one body with and one without a serial number of the same model are one
    group `Any`; two different serials of one model and one image without give three groups
    (`Number` × 2 in text order, `NoNumber` after); two models in alphabetical order without case;
    no make and model is `camera: None`, last, also with a serial; `NIKON` and `Nikon` are two
    groups in a fixed order; `count` counts every image.
  - `parse_shift_field`: `""` → 0, `" 90 "` → 90, `"-1"`, `"1.5"`, `"x"`, `"4294967296"` → `None`.
  - `shift_seconds` and `shift_parts`: 0 d 0 h 90 min 0 s forwards → 5 400 → 1 h 30 min;
    backwards gives the negative and `backwards: true`; the largest fields do not overflow.
  - `parse_known_time`: `2026-10-30 15:03:12` → `2026:10:30 15:03:12`; `2024-02-29` valid,
    `2023-02-29`, `2026-13-01`, `24:00:00`, `0000-01-01`, a missing second, `T` between the
    parts, the Exif form with colons → `None`.
  - `known_shift`: one hour later → 3 600; across a year end and a leap day; earlier → negative.
  - `plan_shift`: one not-read image → `Reading { read, total }`, an unsupported file not in
    `total`, an image of a camera that would be unticked still in `total`; each of the four
    left-out cases, with the unticked camera counted nowhere; an image both unsupported and
    without a time counted once, as `unsupported`; a time `2026:02:30 10:00:00` → `no_time`;
    a chosen `TN1.ARW` with `tn1.NEF` in `tab_files` but not chosen → `TN1.ARW` named in
    `shared_sidecar`; both chosen → both named; an ARW and a JPG with one stem both chosen → no
    unchosen partner; the ARW alone → one; the JPG chosen but without a time → no unchosen
    partner; an ARW and a DNG, or an ARW and a TIF, with one stem → no partner and no shared
    sidecar; the same stem in another folder → nothing; `sidecars` and
    `image_files`; a shift to year 10000 → `out_of_range`; `change` holds the old time, the shift
    and the zone; shift 0 with a zone → rows and `can_apply`; shift 0 without → `nothing_to_change`
    and not `can_apply`; no rows → not `can_apply`.
  - `parse_zone`: `""` → none, `+02:00` → 120, `-09:30` → −570, `+14:00` → 840, `+00:00` → 0,
    `+14:01`, `-00:00`, `+2`, `+0200`, `02:00`, `Z` → `Err`.
  - `known_time_reference`: a row → its old time; a chosen image without a time → `NoTime`; an
    image without a time whose camera is unticked, an unsupported file, an image out of range,
    and one not among `images` → `NotShifted`.
  - `filter_values.rs`'s existing tests pass unchanged; `camera_name` gets one test of its own
    (make and model, model beginning with the make, either alone, both empty).
  - `docs/test-inventory.md`: the counts and a description of `capture_shift.rs`'s tests, and
    `filter_values.rs`'s new test, by script (`CLAUDE.md` §4).
- **Not in this task:** every text (T385); the window, the menu item, gathering `ShiftImage`s from
  the tab, sending the writes and the summary (C5); changing `CaptureTimes`, the selection or the
  worker. C5 must make sure `read` becomes true when the XMP read cannot run (no ExifTool),
  otherwise the window waits for ever (in C5's row of `plans/adr-0018-0025-steps.md`).
- **Rules:** `docs/tasks/README.md` rules 1–13; no `.unwrap()`, `.expect()` or unchecked indexing
  outside tests; arithmetic on seconds is checked or provably in range.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-30 | Open | Added (ADR 0020 C4-Q1–C4-Q13, §3.4) |
| 2026-11-30 | Open | Cold read: the partner rule named only JPEG (it said `supports_embedded`, which takes in DNG, against its own test); the left-out reasons got an order, first one wins; a time of the right form but an impossible date counts as no time; Reading counts every writable image, unticked or not; same folder and same stem defined without disk access; camera texts compared exactly, ordered with a tie-break; `-00:00` refused; `known_time_reference` takes `unticked` and its cases are fixed; `CameraGroup` renamed `CameraShiftGroup` (`pw_metadata` has one); derives named; `plan_shift`'s parameter renamed `shift`; line numbers corrected |
| 2026-11-30 | Ready for review | Added capture-time shift planning, shared camera-name and capture-seconds helpers, and 15 tests. Updated the test inventory. The ordinary check passed outside the sandbox with `LC_ALL`, `LC_CTYPE` and `LANG` set to `C` in the check process. The sandbox blocked the advisory database lock and ExifTool startup. `Mode: ordinary` · `PW_TESTDATA: set` · Start and end: `Tested state: HEAD 9c7d236e0adfed8a16684c6e76e6bba79b1af50e`, `Tested state: files 8504fa9b6cbde2bcf262853acbc83b9f8b8e0b4a6e8906b7e800508450465766` · `Tested state: unchanged during the run`. All five checks OK. 3183 passed, 122 ignored, 0 failed. |
| 2026-11-30 | Done | Reviewed: every point and test done as written; `HEAD` and `files` equalled the row above. Two small changes by the reviewer, approved by the owner: the doc comments of `ReadyShift`'s fields (left out of the task's code block) and of the other public items, and `valid_local_time` calls `shift_local(local, 0)` as point 6 says, instead of repeating its rule (same result). The reviewer's `.\tools\check.ps1` after them: all OK, 3183 passed, 0 failed, 122 ignored; `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD 9c7d236e0adfed8a16684c6e76e6bba79b1af50e`; `Tested state: files f8448fcc892f03435c4da2c620dfc2e911ed5d18986cb113dec4d68b70f360e3`; `Tested state: unchanged during the run`. No code warnings; cargo prints "hard linking files in the incremental compilation cache failed" (the machine, not the code). No ignored run (none added, the safe write untouched), no independent review (one crate, few files), no mutations run. Leftovers: the unticked cameras' keys and the cost of planning, in C5's row of `plans/adr-0018-0025-steps.md`. No `CHANGELOG.md` line and no hand check (nothing a user sees before C5). |
