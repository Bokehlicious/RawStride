# 2026-12-02 – pw-viewcore: why TIFF files stutter when dragged between 50 % and 100 %

- Module: `pw-viewcore` (the plan, the workers, the native backend), `pw-loupe` and `pw-render`
  (read only)
- Question: why do the TIFF files of the test data's `RAW` folder stutter when dragged between
  50 % and 100 % in RAW mode, but not in JPEG mode, while RAW files drag smoothly (T394)?
- Build: none. A code read of commit `256de82` (`feature/gui-workspace`); no binary was built or
  run, and nothing was timed (see "Why nothing was timed").
- Machine and conditions: the owner's observations on thanos (i7-9700K, 8 cores, Arc B580), on
  the 1920×1200 screen (ADR 0016 §1.2); input: the test data's `RAW` folder (`PW_TESTDATA`); cold
  or warm cache not known.

## Measured / observed

| Metric | Value | Method |
|---|---|---|
| Still happens | yes | the owner, 2026-12-01 (T394) |
| Zoom levels | mostly anywhere between 50 % and 100 % | the owner |
| Files | every TIFF in the `RAW` folder | the owner |
| Mode | RAW mode only, not JPEG mode | the owner |
| First drag or after standing still 1 s | no difference: both | the owner |
| The TIFFs | 16 bits per channel, RGB, uncompressed, one strip; **all with an embedded ProPhoto profile**: `TN002683`, `TN002694`, `TN002720` 3201×2134 (41 MB); `TN007210` 3388×2259 (46 MB); `TN004596` 4922×3281 (97 MB); `TN006658` 6438×4292; `TN006967` 6577×4385; `TN006025` 6654×4436 (166–177 MB); `TN007718` 7741×5161 (240 MB) | ExifTool (`ImageWidth`, `ImageHeight`, `BitsPerSample`, `Compression`, `ProfileDescription`), this analysis |
| The RAW files around them | Ricoh GR III DNG 6112×4064 (embedded JPEG 720×480 and a larger one); Sony ILCE-1 ARW 8672×5784 (preview 1616×1080, `JpgFromRaw` 5.4–8.6 MB); Sony ILCE-7RM4A ARW 9600×6376 (only the 1616×1080 preview) | ExifTool (`Model`, `ImageWidth`, `ImageHeight`, `PreviewImageSize`, `JpgFromRawLength`) |
| The folder's order by name around the TIFFs | `TN002515.DNG`, **`TN002683`, `TN002694`, `TN002720`, `TN004596`**, `TN005701.ARW` … `TN005993.ARW`, **`TN006025`**, `TN006061.ARW` … `TN006332.ARW`, **`TN006658`, `TN006967`, `TN007210`, `TN007718`**, `TN100423.ARW` … | directory listing; the loupe's own sort order was not checked |
| The pan view's geometry | see the table in §1.5 | the formulas of `State::pan_view` and `State::req`, computed for an image area of 1900×1130 (the whole screen less the bars) and 1400×1050 (both columns open); the real area was not measured |

Tool outputs: none (no REA, no other program analysed; `AGENTS.md` §4).

**Why nothing was timed.** `pw-loupe` has no measuring mode for a drag (its command line takes
only `--core-mb` and `--texture-mb`; `Stats` is not shown), `latency.ps1` sends key presses and
watches the screen (its only mouse use is a double-click before the series), no key pans the image,
and the task allows no code changes. Every time below is therefore an estimate, labelled as such.

## Interpretation

### 1. A drag of a TIFF through the code (point 1)

**1.1 Before the drag.** The image is current at a free scale `s` between 50 % and 100 %.
`State::wanted` (`state.rs` line 1722) asks, in order: the current image's shown view (`Want::Shown`,
a `Scaled` view of the visible region at `s`, `req` line 1974); after the dwell (150 ms) its fit
view (`Want::Fit`; for a TIFF larger than the view a `Reduced` view below 50 %); the neighbours
+1 and +2 in the direction of travel, each at the shown scale and at fit (T324); the current image
in the other display mode (for a TIFF the same key, so nothing); the pan view (`Want::Ring` →
`pan_view`, line 1832) once the image has been dragged and the drag has paused; −1 at the shown
scale; and, without a drag, the pan view last once the view has stood still for 1 s (T329). Beside
the plan, `pick` (line 2708) puts the current image's statistics first once its view is on the
screen and the dwell is over, then the clipping map and the focus map when an overlay wants them.

For a TIFF the native backend does this per request (`native.rs`):

- **Open** (`open_tiff`, line 256): `pw_tiff::decode_rgb8_for_display` reads the whole file,
  converts the 16-bit samples from the embedded ProPhoto profile to the display profile with the
  16-bit transform, and keeps the result as 8-bit RGB (`TiffSession::image`, w·h·3 bytes: 120 MB
  for `TN007718`). One TIFF decode runs at a time in the whole process (`pw-tiff`'s
  `decode_lock`, ADR 0015 §4.4). A RAW file's open is LibRaw's unpack.
- **Statistics** (`tiff_statistics`, line 366): the session holds converted pixels and the
  ProPhoto profile changed them (`unconverted` is false), so the **whole file is decoded once
  more**, without the conversion, and the session is lent for that time. The clipping map
  (`tiff_clipping_map`) does the same when an overlay is on; the focus map makes a half-size
  render (the whole image reduced). Each is done once per image; a RAW file's statistics come
  from its unpacked data without a new decode.
- **A shown view or a pan view** (`render_region_stoppable` → `render_region`, line 462): a crop
  of the decoded image (`scale::crop`), then in `core.rs`'s `render_view` the Lanczos reduction
  to `s` (`pw-resample`, up to 8 threads), the shadows, the sharpening and the channel view;
  `to_display` does nothing for a TIFF (converted at the open). No decode and no profile
  conversion. A RAW file's view is LibRaw's PPG render of the region (OpenMP, every core), the
  same reduction, and a profile conversion.

**1.2 During the drag** (`in_pan`: the last `pan` that moved the centre is younger than 100 ms).
The current image's shown view and pan view are not asked for (`panning_scaled`, line 1742, and
`!self.in_pan()` at line 1791). `State::frame` draws the resident view that serves the visible
region (`serving`: a `Scaled` view of the image whose region contains it, at the shown density or
more): the pan view or the shown view. **When none does, the last drawn frame is kept as it is,
so the image stands still until the drag pauses**, then jumps (known limit, "A drag between 50 %
and 100 %"). The neighbours are still asked for during the drag, and their shown view depends on
the centre (`req` uses `self.centre` for every key): every step of the drag makes the resident and
in-flight neighbour views miss the new visible region, so `plan_wants` asks for a new one, and the
background worker renders one neighbour after another for as long as the drag lasts and for about
three renders after it. `stop_unwanted` does not stop them (the plan still has a want of the same
kind), and `accept` discards each one that no longer serves when it arrives, so they are not
uploaded: the work is wasted, not shown.

**1.3 After the drag** (the pause of 100 ms): the plan asks for the shown view at the new centre
(unless the pan view still contains the visible region) and, when the view has left the pan view's
kept region (1.5 times the visible region, `PAN_VIEW_KEEP`), a new pan view. A session is lent to
one job at a time, so the two renders of the current image run one after the other, and either
waits while the statistics, the clipping map or the focus map hold the session. The interactive
worker takes only the current image's jobs; the background worker takes the plan from the top
(the current image's jobs included) and then the neighbours. Each finished view is uploaded on the
UI thread in `pw-render`'s `Textures::sync` (`ColorImage::from_rgb`, RGB to RGBA, then
`load_texture`).

**1.4 The requests' sizes** for `TN007718` (7741×5161) at 75 % in a 1900×1130 area:

| Request | Region (pixels, bytes cropped) | Output (pixels, texture bytes) | Work |
|---|---|---|---|
| Open | whole file, 240 MB read | 7741×5161 kept as 8-bit RGB, 120 MB | 40 Mpix decoded, converted 16-bit ProPhoto → display |
| Statistics | whole file again, 240 MB read | three histograms | 40 Mpix decoded again |
| Shown view | 2534×1507 (3.8 Mpix, 11.5 MB) | 1901×1131 (2.2 Mpix, 8.6 MB) | crop, reduction, sharpening |
| Pan view | 5067×3014 (15.3 Mpix, 46 MB) | 3801×2261 (8.6 Mpix, 34 MB) | crop, reduction, sharpening |
| Fit view (`Reduced`, 0.22) | whole image | about 1695×1130 | whole image → half (Lanczos), half → fit |

**1.5 TIFF and RAW at the same scale.** The pan view is a `Scaled` view over twice the visible
region, clamped to the image, and is "useful" only if its region is neither the whole image nor the
shown view's region (`pan_view`, line 1847). Computed for the test data (image area 1900×1130):

| Image | Pan view at 60 % / 75 % / 90 % | Room to drag on it (view pixels, each side, x / y) |
|---|---|---|
| `TN002683`, `TN002694`, `TN002720` (3201×2134) | **none / none / none** | 0 |
| `TN007210` (3388×2259) | **none / none / none** | 0 |
| `TN004596` (4922×3281) | **none** / 3692×2261 / 3801×2261 | 0 / 896 / 950 (565 vertically) |
| `TN006658` … `TN007718` (6438–7741 wide) | 3801×2261 at every level | 950 / 565 |
| Ricoh DNG, ILCE-1 and ILCE-7RM4A ARW | 3668–3801×2261 at every level | 884–950 / 565 |

In a 1400×1050 area the four small TIFFs have no pan view at 60 % and 75 % and one at 90 %. So the
large TIFFs and the RAW files get the same pan view, of the same size; **the four small TIFFs get
none**, although their shown view does not cover them (for example 2534×1507 of 3201×2134 at
75 %). The doc comment says why the whole image is left out: "the shown view then serves every
pan", which holds only when the shown view is itself the whole image; for an image that fits in
twice the visible region but not in once, nothing serves a pan, and every drag stands still until
it pauses (§1.2). This is stricter than ADR 0027 §4.3's rule ("not asked for … when it is no
larger than the shown view").

**1.6 RAW mode and JPEG mode.** For a TIFF nothing of its own changes with the mode: its key is
`(pos, Source::Jpeg)` in both (`source_in`, line 1022), `NativeBackend::open` opens it as a TIFF
whatever the mode (line 416), `wanted`'s other-mode entry is the same key and is left out (line
1779), and every `key.1 == Source::Raw` branch (exposure, white balance, shadows, fine details,
the grey pick, the adjustment states) treats it as JPEG in both modes. In `pw-loupe`,
`last_preview_source` is the frame's source (JPEG for a TIFF), the histogram's source is
`histogram_source` (JPEG for a TIFF in both modes), and the inspector's histogram is not read in
the preview. **What changes is the neighbours:** in RAW mode a RAW neighbour is opened by LibRaw
and its shown view is a PPG render of 50–61 Mpix sensor data; in JPEG mode it is a crop of its
largest embedded JPEG (decoded once and kept) or, for the ILCE-7RM4A (only a 1616×1080 preview),
a view whose visible region is the whole JPEG, which no drag changes. The core budget does not
differ by mode in a way that matters here: an open TIFF counts w·h·3 bytes and an open RAW file
w·h·2 (`Backend::session_bytes`), about 120 MB each for these files, so five images stay far below
the default 4 GB and `sessions_fit` closes no session of the current image (the reviewer's
addition, 2026-12-02). By name, the TIFFs
with a RAW file within two places are `TN002683` (−1 `TN002515.DNG`), `TN002720` and `TN004596`
(+1, +2 ARW), `TN006025` (ARW both ways), `TN006658` (−1 ARW), `TN007210` and `TN007718` (+1, +2
ARW). `TN002694`, and `TN006967` when reached forward, have only TIFFs within two places: **for
them nothing in the code differs between the two modes** (inference). A second effect of the shared
key: `R` on a TIFF changes nothing for it, so a test of JPEG mode right after RAW mode on the same
image starts with its session, statistics, shown view and pan view already made.

### 2. The costs, and the likely cause (point 2)

Estimates (none measured; each is a **hypothesis** until timed):

| Step | Estimate | Basis | How to confirm |
|---|---|---|---|
| TIFF open, 7741×5161 | 1–3 s | 240 MB read, 40 Mpix decoded and converted in 16 bits on one thread | `Stats::unpack_ms` in a debug print, or the time from the step to the first picture |
| TIFF statistics (ProPhoto) | 0.5–1.5 s, the session lent | the same decode without the conversion | `Stats::statistics_ms` |
| TIFF shown view | 20–40 ms | 3.8 Mpix crop, reduction to 2.2 Mpix on 8 threads | `Stats::render_ms["scaled"]` |
| TIFF pan view | 80–150 ms, then 20–40 ms on the UI thread | 15.3 Mpix crop (46 MB), reduction to 8.6 Mpix, 34 MB RGBA upload | `render_ms`, `Synced::upload_ms` |
| RAW pan view | 300–500 ms | PPG at 37–46 ms per 2 Mpix, all threads (ADR 0008 §11.2, P4b) × 15 Mpix, reduction, conversion | `render_ms` |
| One RAW neighbour's shown view (RAW mode) | 120–150 ms, every core | PPG of 3.8 Mpix, reduction, conversion | `render_ms`, Task Manager during a drag |
| One neighbour's shown view (JPEG mode) | 0–40 ms | a crop of a kept decode, or no render (the whole small JPEG) | as above |

The conclusions:

- **C1 (inference, from the code and the geometry):** the four small TIFFs (`TN002683`,
  `TN002694`, `TN002720`, `TN007210`; `TN004596` at about 69 % and below) never get a pan view, so every
  drag of them stands still until it pauses and then jumps; a first drag, a later one and one after
  standing still all look the same, as the owner says. It does not depend on the mode. Confirm: the
  owner drags `TN002683` at 75 % in JPEG mode, right after opening the folder; if it stands still
  too, C1 holds and the JPEG-mode observation was made on a large TIFF. A unit test can show it
  without a build of the program (the plan of a 3200×2134 image in a 1900×1130 view has no
  `Want::Ring`).
- **C2 (hypothesis):** in RAW mode, the background worker renders RAW neighbours at every position
  of the drag, with LibRaw's OpenMP on every core, and never stops them (§1.2). That load slows the
  current image's renders after each pause and the UI thread, so the image stands still longer
  and frames come unevenly; in JPEG mode the same work is a crop or nothing. This explains the mode,
  but not by itself why RAW images drag smoothly: their RAW neighbours are re-rendered the same way.
  Confirm: Task Manager's CPU during a drag of `TN006025` in RAW and in JPEG mode; and a drag of
  `TN006967` reached forward from `TN006658` in RAW mode (only TIFF neighbours): if it is smooth
  there, the neighbours are the mode's cause.
- **C3 (hypothesis):** a large ProPhoto TIFF's own start is slow: the open and the second decode
  for the statistics keep its session busy for an estimated 1.5–4.5 s after it becomes current,
  so the pan view, after a drag or after 1 s standing still, comes seconds later than a RAW file's
  (whose open is an unpack and whose statistics need no decode). In RAW mode this overlaps the
  neighbours' LibRaw opens and renders on the same CPU. And because `R` keeps a TIFF's key (§1.6),
  a JPEG-mode test made after the RAW-mode one finds everything ready. Confirm: open the folder
  afresh and test a large TIFF in JPEG mode **first**, then press `R`; and drag a large TIFF again
  after it has stood still 10 s in RAW mode: smooth then means C3 (a slow start), still stuttering
  means C2.

**The likely cause:** for the four small TIFFs, C1. For the large TIFFs the code gives no path
that differs by mode for the TIFF itself, so the likely cause is the combination of C3 (the TIFF's
slow start, which holds back its pan view) and C2 (the RAW neighbours' renders during and after
the drag), both hypotheses; the owner's checks above decide between them before a fix is written.

### 3. Did it come with T329? (point 3)

No (inference from `git show 8ff5624`). T329 only adds the pan view without a drag once the view has
stood still for 1 s (`still_since`, `pan_view_dwell`, and `next_deadline`); it changes neither the
plan during a drag, nor the neighbours, nor the `useful` rule, nor the TIFF backend. The parts
named above are older: the still image during a drag when nothing serves (T322, `bf94def`,
2026-11-25), the `useful` rule that leaves out a whole-image pan view (T325, `4659495`,
2026-11-25), the neighbours' shown view at the shown scale between 50 % and 100 % (T324,
`173319d`, 2026-11-25; before it the neighbours' 100 % target, which also follows the centre), and
the TIFF statistics' second decode (T142, `6342c15`, 2026-11-15). T329 can only have made the
contrast easier to see: on a RAW image the pan view after 1 s now makes the first drag smooth,
while on a TIFF (C1, C3) it does not.

### 4. Proposed fixes (point 4; the owner decides)

**F1. A pan view of the whole image when the image fits in twice the visible region (for C1).**
In `State::pan_view` (`crates/pw-viewcore/src/state.rs`), count the pan view as useful whenever its
region differs from the shown view's region, also when it is the whole image (the doc comment
changed to match). An image no larger than twice the visible region then gets one view of the
whole image at the shown scale (for 3201×2134 at 75 %, 2401×1601, 15 MB as a texture: smaller than
the usual pan view), made after a drag or after 1 s standing still like any pan view, and every
later drag runs on it. What the user sees: the small TIFFs (and any image of that size) drag
smoothly from the second drag, or from the first after standing still. The test
`no_pan_view_is_wanted_when_the_shown_view_is_the_whole_image` keeps its two cases (the shown view
is the whole image); a new test checks that an image which fits in twice but not once the visible
region wants a pan view of the whole image and that a drag inside it plans nothing. `latency.ps1`
cannot drag; it checks only that stepping at 51.2 % and 64 % stays as in T326's run (the pan view
is not asked for while stepping). The owner's hand check: `TN002683` at 75 %.

**F2. No neighbour views that follow the centre during a drag (for C2).** In `State::wanted`,
while a drag is under way (`in_pan`, the plan for work, not the full plan), leave out the
neighbours' and the other mode's wants whose requirement depends on the centre (between 50 % and
100 % the shown view; at 100 % and above the 100 % target), so they are asked for once at the
drag's pause instead of at every step; the full plan keeps them, so nothing resident is evicted.
Files: `crates/pw-viewcore/src/state.rs` only (`wanted` and its tests). What the user sees: a drag
in RAW mode no longer has LibRaw working on the neighbours meanwhile; a step right after a drag may
find the next image's view at the new position not yet made (the shown view comes from its fit
view first, as on a quick step). A unit test shows that during a drag no `Scaled` or `Zoom` render
of a neighbour is planned and that after the pause it is; `latency.ps1` at 51.2 % and 64 % checks
that stepping without a drag is unchanged (V1, V4), and the owner's hand check covers a drag
followed at once by a step.

F1 is small and certain for the small TIFFs. F2 is worth doing only if the owner's checks show
C2 (a TIFF with only TIFF neighbours drags smoothly in RAW mode). If they show C3, a third change
is a later question: the TIFF's statistics taken from the file's own values at the open (one
decode instead of two), in `pw-tiff` and `native.rs`.

## Follow-up

- The owner's checks of §2 (C1: `TN002683` in JPEG mode; C2: `TN006967` reached forward, and the
  CPU during a drag; C3: JPEG mode first after a fresh open, and a drag again after 10 s), then a
  task for F1 and, depending on the result, F2 or the statistics change.
- A timing, if the checks do not decide: the core's `Stats` (`unpack_ms`, `statistics_ms`,
  `render_ms`) printed when the program closes would need a code change, so it is a task of its
  own.
