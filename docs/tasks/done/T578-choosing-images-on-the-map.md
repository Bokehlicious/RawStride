# T578. ADR 0028 L3: choosing images on the map — Done

- **Why:** ADR 0028 L3, §2.2 (selection both ways), §4.6, L3-Q5–L3-Q8 (owner, 2026-12-14). A click on a
  group marks its images, so the usual keys act on them; the marking and the current image are seen on
  the map. Chain: T575 → T576 → T577 → T578 (this task) → T579 → T580.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/map_state.rs`, `crates/rawstride/src/map_draw.rs`,
  `crates/rawstride/src/selection.rs`, `crates/rawstride/src/browse.rs`,
  `crates/rawstride/src/lib.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the marking's rules, shared with the contact sheet, over clusters that may be older
  than the tab.
- **Looks like:** T577's pins; a click, Ctrl+click and double click behave as on the contact sheet's
  cells (`Tab::click`, `switch_mode`).
- **What:** (find functions by name; line numbers move)
  1. **Which pin:** `map_draw.rs` gives, for a point, the topmost drawn cluster whose circle (radius +
     2 points) holds it. Its images are `members` of its key in `BuiltClusters::pins`, turned into the
     tab's file indexes by path, only those in `tab.visible`, in the tab's display order
     (`map_state.rs`: `pub fn cluster_files(tab: &Tab, built: &BuiltClusters, key: ClusterKey) ->
     Vec<usize>`). The clusters may be a moment older than the tab (T576 point 5); an image no longer
     shown is left out, and with none left the click does nothing.
  2. **A click** (L3-Q6): with one image, `Tab::click` as on its cell. With several, the new
     `Tab::click_group(&mut self, files: &[usize], ctrl: bool, ready, rating_of)`:
     - without Ctrl the marking becomes exactly `files`, and the first of them is the current image
       and the anchor;
     - with Ctrl: when all of `files` are marked they are unmarked, otherwise all are marked besides
       those marked before. With nothing marked before, the current image is marked first, as
       `Selection::ctrl_click` does. When some of `files` are marked afterwards the first of them
       becomes current; when they were unmarked and the current image was one of them, the first of
       `marked_in(&visible)` becomes current. Unmarking the last marked images leaves nothing marked
       and the current image as it is (unlike a single image, which stays marked as in the contact
       sheet). The anchor becomes the first of `files`, also when they were unmarked.
     - It ends with the same `refilter` keeping the current image as `Tab::click`.
     A Shift+click is a click without Shift (a range has no meaning on a map). A click on the empty
     map does nothing. A drag is never a click (egui's `clicked`). `draw_map` acts on the click before it
     paints the pins and works out the status line, so both show the tab as it is after it.
     Clicks and double clicks act only when `dialog_open()` is false (Settings and the import window
     have no backdrop).
     `Selection` gets a method of its own for this, and the shell a `click_group` beside its `click`.
  3. **A double click** (L3-Q7, L3-Q8): its first click has already acted as point 2 says, also with
     Ctrl. `double_clicked` is tested before `clicked`, since egui reports both. On one image:
     `switch_mode(ViewMode::Loupe)`, as a cell. On several: the zoom rises, around the group's
     position, to the first whole zoom above the present one at which the group is more than one item,
     at most the view's largest zoom. When they never split (the same point,
     or too close), the map goes to the largest zoom with the group in the middle. The
     search is `pub fn splitting_zoom(built: &BuiltClusters, key: ClusterKey, zoom: f64, max_zoom: f64)
     -> Option<f64>` in `map_state.rs` (`None`: it never splits): at each whole zoom, `query` over the
     bounds of all the key's `members`, widened by 1e-9 on each side, counting only the items whose
     `members` are among the group's.
  4. **The colours:** a cluster holding the current image has the current colour, else one holding a
     marked image the marked colour, else the plain one (T577 point 6). Since the current image of a
     marked group is in that group, its ring shows the marking: a current cluster that also holds a
     marked image has an outer ring 2 points wide outside the theme's ring, `image_area::MARKED` in the
     dark theme and the marked fill in the light one.
  5. **The map follows the current image** (L3-Q5). `TabMap` gets `followed: Option<PathBuf>`, the
     current image of the last drawn frame of this tab's map. `ToggleMap` sets it to `None`, and a
     drawn frame with `None` only stores the current image: when the map is opened it does not move
     (§4.6: it is found as it was left). A click on the map stores the new current image in the same
     frame. Opening the preview leaves it. The map follows a step with the keys, a click in the
     filmstrip (T579) and a return from the preview with another current image: if that image has a pin
     outside the view, the view becomes the one `view_showing` gives and is kept. A current image
     changed by a filter, a rating, a delete (L3-Q17), a query answer, a changed path (a disk connected or not), a new sort order or a
     relisting is only stored. An image without a position, or with
     one not read yet, moves nothing, also not later when it is read.
  6. **Escape** clears the marking, as in the contact sheet (it already acts in `ViewMode::Grid`).
- **Tests to add:**
  - `selection.rs` / `browse.rs`: `click_group` with and without Ctrl: new marking, added, removed,
    nothing marked before, the current image among the removed, the last marked removed, the anchor
    (a Shift range after it), and an active star filter.
  - `map_state.rs`: `cluster_files` in display order, with images filtered out or gone since the
    build; the double click's zoom for two places, for one point, and at the largest zoom.
  - `map_draw.rs`: of two overlapping circles the last drawn is hit; just inside and just outside the
    radius + 2, also for the larger current one; the colour of a current, a marked and a plain
    cluster; the outer ring only on a current cluster with a marked image, 3:1 against land and sea
    in both themes.
  - `main.rs`, through the pointer on the drawn map (separate clicks more than egui's
    `max_double_click_delay` apart in `RawInput::time`): a click on a group of three marks them and `3`
    then rates all three; Ctrl+click on another group adds it, again removes it; a click on a single
    pin makes it current with nothing marked; a click on the sea changes nothing; a drag that starts
    on a pin pans and marks nothing; a double click on a group zooms in and one on a pin opens the
    preview; no click reaches the map behind the metadata window.
  - The contact sheet after the switch has the same marking.
  - An arrow step to an image outside the view pans the map and keeps the zoom; inside the view it
    does not move; an image without a position does not move it; the map, then the contact sheet, a
    step there, then the map again: it does not move; the same through the preview: it does; a disk connected
    again and a new query answer, with the current image's pin outside the view: it does not move;
    no click acts on the map beside the Settings window; a
    rating under a star filter and a delete that make an image elsewhere current do not move it.
- **Not in this task:** the filmstrip (T579), right-clicks on the map and dragging images (L5).
- **Rules:** `docs/tasks/README.md`. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (ADR 0028 L3); waits for T577 |
| 2026-12-14 | Blocked | Cold read: where the followed image is kept and reset; double click with Ctrl; the anchor after Ctrl+click; the splitting zoom's signature and what it counts; the click handled before the painting; the outer ring's colour; tests for `map_draw.rs` |
| 2026-12-14 | Blocked | Chain review: see T575 |
| 2026-12-16 | Open | T577 done |
| 2026-12-16 | Ready for review | Added map selection and following with twelve tests. All checks passed with 4528 passed, 144 ignored and 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD bd7831bc8fd1f9e2714a26b7844cab58080ab972<br>Tested state: files dc9975b612f3b5c4b05e7699c3e96816162c6ec6f243de13c90d093a56fccc7e<br>Tested state at end:<br>Tested state: HEAD bd7831bc8fd1f9e2714a26b7844cab58080ab972<br>Tested state: files dc9975b612f3b5c4b05e7699c3e96816162c6ec6f243de13c90d093a56fccc7e<br>Tested state: unchanged during the run |
| 2026-12-16 | Done | Review: the diff matches points 1–6 and every test asked for is there; only the named files changed; no user-visible texts, no panic paths. The reviewer's `check.ps1`: all OK, 4528 passed, 0 failed, 144 ignored, no clippy warnings, the same `files` hash as the agent's run. No extra code review (one crate, eight files). Noted for the owner's hand check of L3, nothing else left: the map surface now senses clicks as well as drags, so a pan may start only after egui's drag threshold; opening the preview on the first marked image makes the map follow it on the return. |
