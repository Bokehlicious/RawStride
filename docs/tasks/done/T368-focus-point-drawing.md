# T368. ADR 0027 W9a: the focus point drawn — the read asked for, the frame and the cross, the texts — Done

- **Why:** ADR 0027 §3.9 and W9-Q3–W9-Q7, W9-Q10, W9-Q12 (answered by the owner 2026-11-29, ADR
  0027 §4.8). T365 made the read (`MetadataWorker::read_focus_point`, `Event::FocusPointRead`),
  T366 the whole image's texture coordinates in every frame (`Frame::image_uv`), T367 the key
  Shift+E, View ▸ Show Focus Point, the saved `shell.focus_point` and the colour
  `mark_colours.focus_point` (default Red). This task asks for the read while the focus point is
  on, keeps the answers of the last images read, and draws the camera's frame or a cross on the
  image, in the preview and on both sides of the compare, or a short text when the file has none.
  The last task of W9a's chain T365 → T366 → T367 → **T368**; the owner's hand check and
  `latency.ps1` (off and on, W9-Q12) follow it. Waits for T365, T366 and T367.
- **What the reviewer checked (2026-11-29):**
  - `crates/pw-loupe/src/metadata.rs`: the trait `MetadataSubmit` (about line 26) with its
    implementation for `MetadataWorker` (about line 78) and the test fake `FakeSubmit` (about
    lines 1911 and 2097; its events are a `VecDeque<WorkerEvent>` the tests push); `MetadataCache`
    (about line 367); `poll` (about line 655); `drain`'s handling of a stopped worker
    (`TryRecvError::Disconnected`, about lines 765–815: every read in flight is failed with
    `submit_error(SubmitError::Stopped)`); `apply`'s exhaustive `match` with T365's arm
    `WorkerEvent::FocusPointRead { .. } => {}`; `inspector_request` (about line 1056) is the
    model of a request asked for every frame that returns how soon a frame is needed
    (`INSPECTOR_POLL_INTERVAL`, 100 ms, `inspector.rs` line 20; `Duration::ZERO` when an answer
    arrived since the last call); `shown_rating(&self, path)` is how `draw_image_area` reads the
    cache today (`ImageAreaShown::metadata: &MetadataCache`).
  - `crates/pw-loupe/src/main.rs`: the modules `mod inspector; mod inspector_text; mod
    metadata;` (about line 171); `ImageAreaShown` (about line 10968) and `draw_image_area` (about
    line 11039): `textures.paint` returns `image_shown`, then the focus marking and the clipping
    marks are drawn with `painter` (`ui.painter_at(rect)`) from this frame's state only, then the
    adjustment marks and the rating badge lower `line_bottom`, then the centre texts; it returns
    `(frame, response, line_bottom)`. Its two callers (about lines 10736 and 10786: the current
    side, and the compare's held side with `second_core`) share one `ImageAreaShown`; after both
    the caller has `frame.path` and `held_frame.path`. `paint_pick_line` (about line 11300) draws
    a line on a plate centred at the bottom, above `bottom`, with `STATUS_TEXT_SIZE`,
    `SIDE_TEXT_MARGIN`, `SIDE_TEXT_PLATE` and `image_area::TEXT`. `pw_render::mesh` (pw-render
    line 88) places `Draw::dest` at `rect.min + dest / ppp`. The contact sheet returns before the
    image area is drawn (about line 10690).
  - `crates/pw-loupe/src/preview_text.rs` and its `pub use preview_text::{…}` in `lib.rs` (about
    line 157), through which `main.rs` imports `pick_line`.
  - `pw_viewcore::ImageSize` (`w`, `h`, `flip`; exported) and, after T366, `Frame::image_uv:
    Option<[[f32; 2]; 4]>` (top left, top right, bottom right, bottom left; the whole image's grid,
    sensor orientation for RAW, 0 to 1). After T365, `pw_metadata::{FocusPoint,
    reads_focus_point}` and `WorkerEvent::FocusPointRead { id, path, result:
    Result<Option<FocusPoint>, String> }`.
- **Crate:** `pw-loupe`. **Files:** `crates/pw-loupe/src/focus_point.rs` (new, a module of
  `main.rs`, as `metadata.rs` is), `crates/pw-loupe/src/metadata.rs`,
  `crates/pw-loupe/src/main.rs`, `crates/pw-loupe/src/preview_text.rs`,
  `crates/pw-loupe/src/lib.rs` (only the two new text functions in `pub use preview_text::{…}`),
  `docs/glossary.md`, `docs/test-inventory.md` (rule 12), and this task's own file (status and
  log).
- **Model:** Opus — a state machine on the metadata worker (reads in flight, a full queue tried
  again, the stopped worker), and the cold read found contradictions with the code (README,
  "Model").
- **What:**
  1. **The kept answers** (W9-Q12), in `focus_point.rs` (`mod focus_point;` in `main.rs` beside
     `mod metadata;`):
     ```rust
     /// What is known of one image's focus point (ADR 0027 W9, T368).
     #[derive(Clone, Copy, Debug, PartialEq, Eq)]
     pub(crate) enum FocusAnswer {
         /// The camera's point, from T365's read.
         Point(FocusPoint),
         /// The file has none: not an ARW, no usable values (T365's `Ok(None)`).
         NoPoint,
         /// The read failed: ExifTool missing or failing, the worker stopped.
         Failed,
     }
     ```
     (T365's `FocusPoint` is `Clone, Copy, Debug, PartialEq, Eq`), and `#[derive(Debug,
     Default)] pub(crate) struct FocusPoints` (`Default`, since `MetadataCache` derives it)
     holding the answers of **the last 32 images** (`const KEPT: usize = 32`; every stored
     answer counts, `NoPoint` from the extension check too; when a 33rd comes, the oldest answer
     **whose path is not in the current call's `paths`** is dropped, so a shown image's answer
     never is), the reads in flight (id and the path they were asked for), the paths waiting
     (each with the `Instant` it first came in `paths`) and an `arrived` flag. **Browsing
     quickly queues nothing** (the inspector's rule, `inspector.rs` lines 16–18): a read is sent
     only for a path that has been in `paths` for `INSPECTOR_READ_DELAY` (200 ms), and at most
     **two** reads are in flight at once (one per side), so rating writes and folder reads never
     wait behind a row of focus reads:
     - `fn answer(&self, path: &Path) -> Option<FocusAnswer>`: `None` while unknown or in flight;
     - `fn request(&mut self, paths: &[&Path], now: Instant, mut send: impl FnMut(PathBuf) ->
       Result<RequestId, SubmitError>) -> Option<Duration>` (a closure, so the tests need no fake
       worker), called every frame while the focus point is on in the preview: waiting paths not
       in `paths` are forgotten; for each path, nothing when it has an answer or a read in
       flight; `NoPoint` stored at once, **without** a request, when
       `pw_metadata::reads_focus_point(path)` is false; otherwise, once it has waited
       `INSPECTOR_READ_DELAY` and fewer than two reads are in flight, `send(path.to_path_buf())`:
       `Ok(id)` → in flight; `QueueFull` → it keeps waiting (tried again at the next call);
       `Stopped` → `Failed` stored. **An answer stored by `request` itself counts as arrived.** It
       returns `Some(Duration::ZERO)` when an answer arrived since the last call (`arrived`
       taken), else the shortest of: the rest of a waiting path's delay, and
       `INSPECTOR_POLL_INTERVAL` while a read is in flight (also one for an image no longer shown:
       accepted) or a path waited for room in the queue; else `None`;
     - `fn answered(&mut self, id: RequestId, result: Result<Option<FocusPoint>, String>)`: only
       for an id in flight (another is dropped); the answer is stored under **the in-flight
       entry's path** (the event's path is not used as the key); `Ok(Some(p))` → `Point(p)`,
       `Ok(None)` → `NoPoint`, `Err(_)` → `Failed`; sets `arrived`;
     - `fn fail_in_flight(&mut self)`: every read in flight becomes `Failed` (the worker
       stopped); sets `arrived` **only when at least one read was in flight** (`drain` sees the
       stopped worker again at every later frame, and must not ask for a frame each time).
     The answers are kept when the focus point is turned off and on again and when the folder
     changes (a file's maker note does not change; RawStride never writes the RAW file). **A
     `Failed` from an `Err` answer is kept only while its path stays in `paths`**: `request`
     drops it when the path is no longer asked for, so the image is read again when it is shown
     again (the worker starts ExifTool again at its next request, so a crash, a briefly locked
     file or ExifTool installed later can mend). A `Failed` from `Stopped` or `fail_in_flight`
     stays for the session (that worker never comes back).
     **The path** is `frame.path` (or `last_held_path`) exactly as the frame gives it, both as
     the key and as what is sent; it is not resolved in one place only (a relative path is read
     by ExifTool from the program's current folder, which nothing changes).
  2. **The worker side** (`metadata.rs`): `MetadataSubmit` gains `fn read_focus_point(&mut self,
     image: PathBuf) -> Result<RequestId, SubmitError>`, implemented for `MetadataWorker` (calling
     T365's method) and for the test fake `FakeSubmit`, with two new fields initialised in its
     `new` (about line 2006): `focus_reads: Vec<PathBuf>` (every path asked for) and
     `focus_responses: VecDeque<Result<RequestId, SubmitError>>` (answered in order; when empty,
     `Ok` with a running id); `read_responses` (the ratings' own) is not used for it.
     `MetadataCache` gets a field `focus_points: FocusPoints`, `pub fn focus_point(&self, path:
     &Path) -> Option<FocusAnswer>` and `pub fn focus_point_request(&mut self, paths: &[&Path],
     worker: &mut impl MetadataSubmit) -> Option<Duration>`, which calls
     `self.focus_points.request(paths, Instant::now(), |path| worker.read_focus_point(path))`. T365's arm in
     `apply` becomes `WorkerEvent::FocusPointRead { id, result, .. } =>
     self.focus_points.answered(id, result)` (the comment updated), and the stopped worker's
     branch of `drain` (about lines 765–831) calls `self.focus_points.fail_in_flight()` beside the
     inspector's read, before that branch returns.
  3. **Asking for the read** (W9-Q2, W9-Q12, `main.rs`): in the preview's drawing, **after the
     `match (halves, &mut self.compare)`** (about line 10829, where `shown`'s borrow of
     `self.metadata` has ended), **while `self.settings.shell.focus_point` is on**: the paths are
     the current side's `frame.path` and, while the compare is open, the held side's path
     `self.compare.as_ref().and_then(|open| open.last_held_path.as_deref())` (set from
     `held_frame.path` in that arm; `held_frame` itself is local to it), each once, `None` left
     out; `self.metadata.focus_point_request(&paths, &mut self.metadata_worker)`, and when it
     returns `Some(wait)`, `ctx.request_repaint_after(wait)`. `poll` runs before the drawing, so
     an answer that came is drawn in the same frame. No read in the contact sheet (it returns
     before this), none while the focus point is off, none for the neighbours (no prefetch,
     W9-Q12).
  4. **Where the point is** (W9-Q3, W9-Q4, W9-Q6), a pure function in `focus_point.rs`:
     ```rust
     #[derive(Clone, Copy, Debug, PartialEq)]
     pub(crate) enum FocusShape {
         /// The camera's frame, in screen points.
         Frame(egui::Rect),
         /// A point without a size, in screen points.
         Cross(egui::Pos2),
     }
     pub(crate) fn focus_shape(
         point: &FocusPoint,
         size: ImageSize,
         image_uv: [[f32; 2]; 4],
         dest: egui::Rect,
     ) -> Option<FocusShape>
     ```
     - **the ratio** (W9-Q6): with `rp = image[0] / image[1]` and `rs = size.w / size.h` (as
       `f64`; a 0 in either gives `None`), `None` when `|rp / rs − 1| > 0.01` (for example an APS-C
       crop mode); `size` is `Frame::size`, the same grid as `FocusLocation` (sensor orientation
       for RAW; the embedded JPEG's grid in JPEG mode, the same area for Sony [T], W9-Q7);
     - the point's place in the grid is `u = at[0] / image[0]`, `v = at[1] / image[1]`; the screen
       point is where the drawn image's texture coordinates are `(u, v)`: with `tl = image_uv[0]`,
       `a = image_uv[1] − tl` (across `dest`'s width) and `b = image_uv[3] − tl` (down its
       height), solve `(u, v) − tl = s · a + t · b` (a 2 × 2 system; `None` when its determinant's
       absolute value is below `1e-9`), and the point is `dest.min + (s · dest.width(), t ·
       dest.height())`. Orientation, zoom and position are in `image_uv`, so a turned image (the
       ILCE-7RM4A's flip) needs nothing more;
     - with `point.size` `Some([w, h])`: the frame's corners `(u ± w / (2 · image[0]), v ± h / (2 ·
       image[1]))` mapped the same way, `FocusShape::Frame(egui::Rect::from_two_pos(…))` of the
       two opposite corners; with `point.size` `None`, `FocusShape::Cross(point)`;
     - a point or frame outside `dest` is still returned (zoomed in, it lies outside the view);
       the drawing clips it.
  5. **The drawing** (W9-Q3, W9-Q4, W9-Q7): `ImageAreaShown` gains `focus_point: bool` (from
     `self.settings.shell.focus_point`). In `draw_image_area`, **after the clipping marks** (so it
     is on top of them and of the focus marking), when `shown.focus_point`, `image_shown`,
     `frame.draw` is `Some(draw)`, `frame.path` is `Some(path)`, `frame.size` and
     `frame.image_uv` are `Some`, and `shown.metadata.focus_point(path)` is
     `Some(FocusAnswer::Point(p))` and `focus_shape` gives a shape: the shape is drawn with a
     painter clipped to the drawn image (`ui.painter_at(rect.intersect(dest))`, with `dest` the
     rectangle `rect.min + Draw::dest / ppp`, as `pw_render::mesh` places it, using the `ppp`
     `draw_image_area` already has), in `shown.mark_colours.focus_point.rgba()`, with a stroke of
     `FOCUS_POINT_STROKE_PX = 2.0` **screen pixels** (W9-Q3: "about 2 screen pixels", so the
     stroke's width in points is `FOCUS_POINT_STROKE_PX / ppp`; the same at every zoom): a `Frame` as a
     rectangle's outline (`rect_stroke`, `StrokeKind::Middle`), a `Cross` as two lines through the
     point, each `2 · FOCUS_CROSS_ARM` long with `FOCUS_CROSS_ARM = 10.0` points (a fixed size on
     the screen, W9-Q4). Both sides of the compare draw their own image's point (the held side's
     `draw_image_area` call gets the same `shown`, and its frame is its own). Nothing is drawn in
     the contact sheet. The focus point and the focus marking can be on together (W9-Q8).
  6. **The texts** (W9-Q5, W9-Q10; rule 13): two functions in `preview_text.rs`, re-exported in
     `lib.rs`: `focus_point_none_text() -> &'static str` = **"No focus point in this file"** and
     `focus_point_failed_text() -> &'static str` = **"The focus point could not be read"**. Under
     the same conditions as point 5 except the answer: the first when the answer is `NoPoint`, or
     `Point` but `focus_shape` gives `None` (the ratio, W9-Q6); the second when the answer is
     `Failed`. Nothing is shown while the answer is not known yet (`None`: no flicker while
     reading); an error or an empty area has no `frame.draw`, and a kept earlier image's view has
     no `image_uv`, so neither shows it. The text is drawn as
     the pick line is, on a plate centred at the bottom of the image area **above `line_bottom`**
     (above the adjustment marks and the rating badge), and `line_bottom` becomes the plate's top,
     so the pick line, when shown, goes above it: move the body of `paint_pick_line` into a
     `fn paint_bottom_line(painter: &egui::Painter, rect: egui::Rect, bottom: f32, text: &str) ->
     f32` (the plate's top; it lays out `text.to_owned()`) that both use (`pick_line` returns a
     `String`, passed as `&text`); the pick line's look does not change. The two text functions
     are added to `main.rs`'s `use pw_loupe::{…}` list.
  7. **Glossary:** the row "Focus point, Show Focus Point" (T367's) gains the two texts and that
     the frame is the camera's own size and the cross a point without a size. Named in the
     report.
- **Tests to add:**
  - `focus_point.rs`, `FocusPoints` with a closure as `send` that records the paths and answers
    from a list, and `Instant`s made by the test (`t0`, `t0 + 199 ms`, `t0 + 200 ms`, …): a
    `.jpg` path gives `NoPoint` with no call, and that first call returns `Some(ZERO)`; an `.ARW`
    path is not sent at `t0` (the call returns the rest of the delay, 200 ms) nor at 199 ms, and
    is sent at 200 ms; a path that leaves `paths` before 200 ms is never sent (browsing); with
    two reads in flight a third path is not sent until one is answered; a path is sent once, not
    again while in flight nor once answered; `QueueFull` sends again at the next call;
    `Stopped` gives `Failed`, kept after the path leaves `paths`; an `Err` answer gives `Failed`,
    dropped once the path is no longer in `paths`, and the path is read again when it comes back;
    `answered` with an unknown id is dropped; `Ok(None)` gives `NoPoint`; the answer is stored
    under the path that was asked for; the 33rd answer drops the oldest answer not in `paths`
    (a path in `paths` that is the oldest is kept); `fail_in_flight` fails only the reads in
    flight, and a second call with none in flight sets no `arrived` (the next `request` gives no
    `ZERO`); `request` returns `Some(ZERO)` once after an answer, then the poll interval while a
    read is in flight, then `None`.
  - `focus_point.rs`, `focus_shape` (the expected values worked out by hand in each test's
    comment; compared to within 0.01): flip 0, the whole image drawn into `dest` (0, 0)–(600, 400)
    with `image_uv` `[[0,0],[1,0],[1,1],[0,1]]`, image 8640 × 5760, size 8640 × 5760, at (4698,
    2460) and frame 513 × 516 gives the frame centred at (326.25, 170.83) of 35.625 × 35.83
    points; the
    same without a size gives `Cross` at that point; flip 6 (`image_uv`
    `[[0,1],[0,0],[1,0],[1,1]]`, the model test of T366), image and size 9504 × 6336, at
    (5197, 3168), `dest` (0, 0)–(400, 600), gives the cross at (200.00, 328.09) (`s = 1 − v = 0.5`,
    `t = u = 5197 / 9504`); zoomed in
    (`image_uv` covering u 0.25–0.75, v 0.25–0.75 with flip 0), a point at u 0.1 lies left of
    `dest`; size 6000 × 4000 with image 8640 × 5760 (the same ratio) gives a shape; size 4000 ×
    4000 gives `None`; image 8640 × 5760 against size 8718 × 5760 (0.9 % off) gives a shape and
    against 8736 × 5760 (1.1 % off) gives `None`; a zero in `image` or `size` gives `None`.
  - `metadata.rs`: `focus_point_request` with `FakeSubmit` records the path in `focus_reads`, and
    an `apply` of a `FocusPointRead` with the id it got gives the answer to `focus_point`; a
    stopped worker, called as the existing tests do it (`cache.drain(||
    Err(TryRecvError::Disconnected), &mut failures)`), turns a read in flight into `Failed`.
  - `preview_text.rs`: the two texts.
  - `paint_bottom_line`, the drawing and the compare are checked by the owner.
- **Not in this task:** `latency.ps1` with the focus point off and on (the reviewer and the owner,
  at the hand check, W9-Q12); Sony's phase-detect points (W9-Q11, `backlog.md`); other makers
  (W9b–W9f); the camera's own JPEG files (they are not ARW, so they show "No focus point in this
  file", W9-Q7, W9-Q10); the preview's right-click menu. **To confirm at the hand check [T]:** in
  JPEG mode `Frame::size` is the embedded JPEG's grid; if Sony stored a portrait shot's JPEG
  upright, the ratio check (W9-Q6) would hide the point there (the owner's turned ILCE-7RM4A
  files show it).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13 (user-visible text only from the two
  functions in `preview_text.rs`; no string literal in the drawing code). No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Blocked | Added; waits for T365, T366, T367, the cold read, the chain review and the owner's approval |
| 2026-11-29 | Blocked | Cold read: the stopped worker no longer asks for a frame each time (`arrived` only with reads in flight); `request` takes a closure (`FakeSubmit` is private to `metadata.rs`'s tests) and `FakeSubmit` gets fields of its own; the `Disconnected` test called through `drain`; the request sent after the compare's `match` with the held path from `last_held_path`; the answer keyed by the asked path; derives (`Default`, `Debug`, `PartialEq`); `point.size`; `dest` from `ppp`; flip 0 and concrete 0.9 %/1.1 % cases; the JPEG-mode ratio named for the hand check; the Model reason |
| 2026-11-29 | Blocked | Chain review (T365–T368): browsing quickly queues nothing (the inspector's 200 ms delay, at most two reads in flight), an answer stored by `request` counts as arrived, a `Failed` from an `Err` is read again once its image is shown again, a shown image's answer is never dropped, the path is used as the frame gives it, the stroke is 2 screen pixels (`/ ppp`) |
| 2026-11-29 | Open | T367 Done; cold read and chain review already done; set to Open by the reviewer |
| 2026-11-29 | Ready for review | Implemented the focus point reads, cache, frame or cross in the preview and compare, both status texts, and the glossary entry. Added 17 unit tests. All steps in `check.ps1` passed. The Codex workflow leaves the test inventory update to the reviewer. The owner's hand check and latency measurement are pending. |
| 2026-11-29 | Done | Reviewed by the reviewer: every point under What and every test under Tests to add is there (17 tests); the read asked for after the compare's `match`, the held path from `last_held_path`, the answer keyed by the asked path, `arrived` only with reads in flight, the stroke `2 / ppp`. `.\tools\check.ps1` all OK (3052 passed, 0 failed, 117 ignored; no clippy warnings). No extra code review (one crate, under eight files, no shim or safe write). `docs/test-inventory.md` updated by the reviewer (Codex task). CHANGELOG line added under Added. Leftovers: `latency.ps1` off and on, the owner's hand check and the JPEG-mode portrait check [T] are in the W9a row of `plans/adr-0018-0025-steps.md` |
