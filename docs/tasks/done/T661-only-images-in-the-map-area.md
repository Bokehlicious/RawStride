# T661. The filmstrip can show only the images in the map area — Done

- **Why:** ADR 0028 L3-Q19 (owner, 2026-12-22), as Lightroom Classic's filter on what is visible on
  the map: the owner moves the map to a place and sees the images taken there.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/map_state.rs`,
  `crates/rawstride/src/map_text.rs`, `crates/rawstride/src/browse.rs`,
  `crates/rawstride/src/tabs.rs`, `crates/rawstride/src/main.rs`, `crates/rawstride/src/lib.rs` (the
  `pub use` of what is added), `docs/glossary.md`, `docs/test-inventory.md`.
- **Branch:** `map/only-in-map-area`, on top of T660's `map/right-click-on-pin`: the owner's
  exception to `README.md` rule 1, as in T660. Nothing is committed.
- **Looks like:** the check box "Show only images without a position" under the map's filmstrip
  (`draw_map_strip` and `map_strip_checkbox` in `main.rs`) and the list it gives (`strip_list` in
  `map_state.rs`): the new box stands beside it and works on the same list.
- **What the user will notice:** a second box under the map, **Show only images in the map area**.
  Ticked, the filmstrip holds only the images whose place is seen on the map, and follows when the
  map is dragged or zoomed or its size changes.
- **What:**
  1. **In the area** is the rule the map already uses when it decides whether a chosen image's pin
     is seen (L3-Q5, in `draw_map`): the point is within the map's rectangle, its edges included, in
     the view drawn last. Images without a position, not read yet or not readable are not in it. An
     image whose position is read or changed comes in or leaves without a click. Until the map has
     been drawn in the tab nothing is hidden, and an area from another folder is never used.
  2. **The boxes** exclude each other: ticking one unticks the other; both can be unticked. The new
     box starts unticked, is kept per tab and through a reload (F5) as the other one is, and is not
     saved between starts. In a narrow window both boxes can be read and clicked, and the
     filmstrip's height allows for them.
  3. **The filmstrip only** (L3-Q18): the pins, the counts in the status line, the contact sheet and
     the preview's images do not change.
  4. **The current image** that leaves the area stays current, and the map does not move because
     of the box or because the list changed. The arrows, Home and End, Shift, Ctrl+click and Ctrl+A
     work on the filmstrip's list by the rules that hold for a current image the other box hides
     (T581); a step to an image in the area does not move the map. Also a written position that
     takes the current image out of the area leaves it current: L5-Q12's move to the next image
     stays the other box's alone. The filmstrip scrolls by today's rule.
  5. **Marked images** that leave the area stay marked (L3-Q10).
  6. **No image in the area:** the filmstrip's place shows "No images in the map area" and keeps its
     height; the keys that step do nothing.
  7. Dragging and zooming are as smooth as with the other box ticked; with both unticked nothing
     more is worked out than today.
  8. The texts are made in `map_text.rs` (`README.md` rule 13) and go into the glossary.
- **Protects the files:** the box writes nothing and changes neither the marking nor the current
  image, so moving the map never changes what a command acts on.
- **Tests to add** (in `main.rs` with `MapWindow`, through the box, the map and the keys;
  `map_state.rs` and `browse.rs` for the plain rules):
  - ticked with images inside the area, outside it, without a position and not read (the view then
    has to be set by the test: it is not kept while positions are read): only those inside are in the filmstrip; after a drag and after a zoom of the map the list follows; the pins
    and the status line's counts are the same as before;
  - a point on the edge is in the area, one just outside in x only and in y only is not;
  - the current image and a marked one leave the area: both are kept and the map's view is unchanged
    over the next frames; Right then goes to an image in the area, the view still unchanged;
  - Ctrl+A marks only the filmstrip's images;
  - each box unticks the other;
  - a narrow window, where the boxes do not fit side by side: both are drawn whole within the
    window, below the filmstrip, and a click on each works;
  - no image in the area: the text is shown, and an arrow changes nothing;
  - an image given a position in the area, by a write, comes into the filmstrip;
  - a reload keeps the box; another tab has its own; a tab opened on another folder does not use the
    old area.
- **Not in this task:** a filter for the contact sheet or the catalog's search; saving the choice
  between starts; a key; a search by radius (backlog).
- **Rules:** `AGENTS.md` §3; `README.md` rules 5 and 10–14. No existing test is changed.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added after the owner's wish and approval of the proposal; waits for its cold read. Number after T660, as T645–T659 are left free for ADR 0035 FO5 |
| 2026-12-22 | Open | Cold read (fresh agent): nothing stops the task, no existing test has to fail. Added from it: a written position leaves the current image current, the scrolling, the narrow window's test and the view in the first test. A window too low for the filmstrip shows neither box and the keys use all the shown images, as today |
| 2026-12-22 | Ready for review | Points 1–8 done, 16 new tests (9 through the window, 7 on the plain rules); no existing test changed, the test window got a width field. Run on Linux: a clippy type-check of the Windows code with its tests (no warnings but the missing rc.exe), `cargo fmt --all --check` and `git diff --check`, all OK. NOT run: `check.ps1`, and no test, old or new; the new tests are traced by hand only and the program has not been seen running |
| 2026-12-22 | Ready for review | The reviewer read the diff: it follows the task, only the named files, no existing test changed. The type-check and fmt run again: OK. Waits for `check.ps1` in CI |
| 2026-12-22 | Done | The owner's hand check on the branch's release build: approved. `check.ps1` on the code merged into `feature/gui-workspace` (after T648) all OK: 5119 passed, 0 failed, 169 ignored. Mode: ordinary. PW_TESTDATA: set. Tested state: HEAD ed09d16f5c51758ab7d76f9ee271b2f3e932854e, with the merge not yet committed. Tested state: files 05fbe94c869adf92ab8bd8c05fa849cdf81ef25aa3035b8dfa79d60c12f6ea14. Tested state: unchanged during the run. CI's `check.ps1` on the branch (`0a0bd1b9`) all OK as well. The decision is in ADR 0028 L3-Q19. Left: nothing. CHANGELOG: Added |
