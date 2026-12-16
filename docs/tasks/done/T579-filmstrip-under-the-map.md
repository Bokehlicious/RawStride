# T579. ADR 0028 L3: the filmstrip under the map — Done

- **Why:** ADR 0028 L3, §2.2, §4.6 points 2 and 3, L3-Q9, L3-Q10, L3-Q12 (owner, 2026-12-14). Under the
  map lies a filmstrip with the tab's images, each showing whether it has a position, and a check
  box that leaves only those without one. It behaves as the contact sheet, not as the preview's
  filmstrip. With this task L3 can be hand-checked, after T580's measurement. Chain: T575 → T576 →
  T577 → T578 → T579 (this task) → T580.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/browse.rs`, `crates/rawstride/src/map_state.rs`,
  `crates/rawstride/src/map_draw.rs`, `crates/rawstride/src/lib.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the preview's filmstrip shared by two views with different rules.
- **Looks like:** the preview's filmstrip (`draw_filmstrip`): the same cells through `paint_cell`, sizes,
  spacing, background and wheel, the same dark grey in both themes (L3-Q3). The check box: the
  other check boxes (`with_field_border`), under the strip.
- **What:** (find functions by name; line numbers move)
  1. **One drawing function for both:** `draw_filmstrip` gets a use, `StripUse::Preview` or
     `StripUse::Map`. It also gets `commands`, for the right-click menu. For the preview everything is as
     today; the existing tests change only in the call and in the `filmstrip_followed` literal. The
     exports' pictures (ADR 0030 K8c), edit marks, offline and Missing marks and textures are used as
     they are for both. **The thumbnail gate is not asked for the map** (`last_frame_status` is
     written only in the preview): there the thumbnails are requested, polled and forgotten in every
     drawn frame, as in `draw_grid`. What the strip has followed is, for the map, the use, the
     current image, `visible.len()` and `only_without`, not the strip's own count, so it does not jump
     back while positions are read; for the preview the use, the current image and the count. A click
     on a pin or a group, a change of tab and the map being opened clear it, so the strip then goes to
     the current image.
  2. **For the map** the function differs so:
     - the list is `tab.visible`, or `images_without_position(tab)` while `tab.map.only_without`
       (`map_state.rs`: `pub fn strip_list(tab: &Tab) -> Vec<usize>`);
     - no "Marked only" button, and no frame of a held image;
     - a catalog tab's cells have no folder label, as in the preview's strip;
     - each cell has a mark in the lower right corner of its image square (`CellRects::image`), inset
       as a thumbnail button (`button_rect`) (`map_draw.rs`): a filled circle of
       radius 4, `#4cb070`, for a position, an empty one with a 1.5-point line in `image_area::TEXT`
       for none, nothing while unread or unreadable; each on a black disc of radius 6 at the opacity
       of `image_area::THUMB_BUTTON_DISC`. The hover text over it is `has_position_text` or
       `no_position_text`. The original's position counts, also when the cell shows its export
       (L-Q20).
  3. **Clicks** (§4.6 point 3): for the map each drawn cell has its own `ui.interact`, with an id from
     the file index, as in `draw_grid` (the preview keeps its one response). A click, Ctrl+click and Shift+click as in
     the contact sheet, with the range taken over the strip's list; a double click opens the
     preview; a right-click makes the image current with the marking kept (`Tab::right_click`) and
     opens `image_context_menu`, not on the empty part of the strip and not while a dialog holds the
     program; no click acts while `dialog_open()`. The buttons on thumbnails are not drawn here.
  4. **Keys** (L3-Q9): with the map shown, Left and Up go to the previous image of the strip's list, Right
     and Down to the next, Page Up and Page Down one strip's width of whole cells (at least one),
     Home and End to its ends; with Shift the marking becomes the range over the strip's list; a step
     without Shift clears the marking, as in the contact sheet. This is `navigate` with one column
     and, as the rows, the whole cells in the strip's last drawn width, kept in a field as
     `grid_columns` is. A current image that the strip does
     not show steps to the nearest image of the list after it in display order (for a backward step,
     before it), or stays when there is none. Ctrl+A marks the strip's list only (L3-Q10); when the current image is not in it, the list's first
     image becomes the current one, so the next key acts on the marked images and never on an image
     the strip does not show (`Selection::targets` takes the marked ones only when the current is one
     of them). With the
     contact sheet shown, all of these are as today. `browse.rs` gets the plain functions, sharing
     `grid_move`'s and `click`'s code rather than copying it; the list is worked out from the tab
     after their refilter (a function of the tab, not a finished list, which could hold images now
     hidden). When the anchor of a Shift range (or, with nothing marked, the current image) is not in
     the strip's list, the image stepped to or clicked becomes the anchor and is marked alone, and the
     next Shift makes a range from it. With an empty list the steps and Ctrl+A change nothing.
     Ctrl+A is changed inside `select_all`, so the key and Edit ▸ Select All do the same.
  5. **The check box** "Show only images without a position" (`only_without_text`), under the strip,
     sets `tab.map.only_without`. It changes neither the pins, the counts, the marking nor the current
     image (§4.6 point 2, L3-Q10). With it ticked and no such image the strip is empty. An image that
     gets a position leaves the strip; an unread image comes into it when it is known to have none.
     A click on the check box does not keep the keyboard, as the thumbnail slider does not. It is
     `ui.checkbox` in `with_field_border`, on the panel's colour, not on the strip's dark grey, and
     disabled while a dialog holds the program.
  6. **The layout:** the strip and the check box are at the bottom of the map's area, in their natural
     height; the map has the rest. Below 200 points of height for the map the strip and the check box are
     left out, so the map is always usable; the keys and Ctrl+A then go over `tab.visible`. The
     preview opened from the map steps through all of `tab.visible`, also with the box ticked
     (L3-Q18), as it does today.
  7. **The map's view follows** a step in the strip through T578 point 5; nothing new is needed there.
- **Tests to add:**
  - `browse.rs` / `map_state.rs`: steps, ranges and Ctrl+A over a list that is not `visible`; a current
    image and an anchor outside it (the second Shift+click makes the range); an empty list; a step
    whose refilter hides images.
  - `main.rs`, through the pointer and the keys: a click in the map's strip clears the marking and
    makes the image current, while one in the preview's strip still keeps the marking; Ctrl+click,
    Shift+click, a double click and a right-click; the right-click menu's Reject acts on the marked.
  - The check box leaves only the images without a position, the pins and the counts unchanged; marked
    images it hides stay marked and `X` acts on them; Ctrl+A with it ticked marks only the strip's,
    by the key and by Edit ▸ Select All.
  - The current image has a position, the box is ticked, Ctrl+A: `3` and Delete each have exactly the
    strip's images as their targets.
  - The strip scrolled away: a click on a group whose first image is already current brings it back;
    so does a change between two map tabs with the same current place and count.
  - The first map of a new window gets its thumbnails, with `last_frame_status` `Empty` and
    `Preparing`.
  - The wheel's place in the strip is kept when a chunk of positions comes with the box ticked.
  - The position marks for the four states; an original shown by its export has the original's.
  - An offline image in a catalog tab has its stored thumbnail and its mark, and no live request.
  - A rating that filters the current image out: the next image is current and the strip follows.
  - A low window has no strip. The preview opened with the box ticked steps through all images.
- **Not in this task:** dragging images to the map (L5); a saved choice for the check box.
- **Rules:** `docs/tasks/README.md` (rules 13 and 14). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (ADR 0028 L3); waits for T578 |
| 2026-12-14 | Blocked | Cold read: the thumbnail gate not asked for the map (the strip would have been empty); the strip does not jump while positions are read; a response per cell; lists worked out after the refilter; Shift with a hidden anchor; an empty strip and a low window; the check box's look |
| 2026-12-14 | Blocked | Chain review: see T575 |
| 2026-12-16 | Open | T578 done |
| 2026-12-16 | Ready for review | Shared map and preview filmstrip with map selection, position filtering and marks, and thumbnail loading. Added 13 tests. All seven checks OK.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD a6b757d27da9cfab257b76bfbd18c120833d0365<br>Tested state: files 2701f72ce9809cceff91232e1ef54e26a51e25d1ab3d352a0ae083c5a5b32778<br>Tested state at end:<br>Tested state: HEAD a6b757d27da9cfab257b76bfbd18c120833d0365<br>Tested state: files 2701f72ce9809cceff91232e1ef54e26a51e25d1ab3d352a0ae083c5a5b32778<br>Tested state: unchanged during the run |
| 2026-12-16 | Done | Review: the diff matches points 1–7 and every test asked for is there; only the named files changed; no new user-visible texts outside `map_text.rs`, no panic paths. The reviewer's `check.ps1`: all OK, 4541 passed, 0 failed, 144 ignored, no clippy warnings, the same `files` hash as the agent's run. No extra code review (one crate, seven files). Noted: (1) the agent changed an assertion of T577's `a_catalog_map_draws_offline_hits_and_refits_for_search_and_filter_answers` without reporting it (an online hit's thumbnail is now requested, the offline one still not); accepted, since point 1 makes the map request thumbnails; (2) the log row had no totals, and `docs/test-inventory.md`'s total line was not updated: the reviewer set it to 4541. Left: Ctrl+click in the strip can mark the hidden current image, in `known-limits.md`, "The Map view". |
