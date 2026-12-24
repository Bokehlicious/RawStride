# T689. L7: Mark Written Images — Blocked

- **Why:** ADR 0028 L7 (§4.17: L7-Q1, L7-Q13, L7-Q49–L7-Q51), task 5b, the last one of [`plans/l7-chain.md`](plans/l7-chain.md). The user notices it: a button in the window "Positions Written" marks the images that got a position, so that
  Remove Position can take it away again.
- **Crates:** `rawstride`. **Files:** `src/match_gpx_summary.rs`, `src/main.rs`, `src/match_gpx_text.rs`, `src/lib.rs`; `CHANGELOG.md`, `docs/glossary.md`, `docs/test-inventory.md`.
- **Looks like:** `draw_matched_summary` and `images_not_in_strip` (`main.rs`); `mark_here` in the map's short menu for the marking.
- **What:**
  1. **The button** "Mark Written Images" stands before OK, which keeps the focus when the window appears. It is there when at least one outcome is `Written`, and greyed when the run's tab is gone or none of the written images is shown in it.
  2. **Which images:** exactly those whose outcome is `Written` and that are in the active tab's `visible` when it is clicked; never one that was left, failed or not reached. The tab is the run's own, since the window is shown only there or when it is gone.
     Found in one pass over `visible`, by resolved path and `same_path_key` (`TabFiles::position` for each is quadratic, `positions_in` compares exact paths); offline ones are left out. Worked out again only when `Tab::change_value` has changed, not in every frame.
  3. **The list not known yet:** while `ratings_ready` is false in a folder tab with a star or label filter, whose list is then empty, and while `pending_catalog_sort` gives an order in a catalog tab, whose answer clears the marks, the button is greyed and nothing is said of images not
     shown; a repaint follows when it is known. `catalog_answer_held` does not name the window.
  4. **The click:** the marks there were go, and the images are marked; one image alone is marked too, though `Tab::click_group` clears the marking for one. The first in display order becomes the current one, with `cancel_pending_current_after_move`; the preview closes (`switch_mode`); the
     list, and the map's filmstrip, scroll to it; the window closes. Nothing is written.
  5. **The lines,** below the others and only when not 0: "{n} of them are not shown in the tab now and will not be marked."; with the map shown and a box under it ticked, "{n} of them are not shown in the filmstrip." (L7-Q50), which are marked all the same. The line on failed images becomes "{n} of them may have
     got the position and will not be marked." (L7-Q51). When the tab is gone neither of the first two is there.
  6. **Keys:** Enter with the focus on the button presses it and does not close the window first; Tab goes between the two. Otherwise as in T688.
- **Tests to add:** exactly the written ones among all five outcomes; one image; a filter, and the filter changed while the window is open; a reload, a sort, an image moved and one deleted; ratings not read yet, and a catalog query not answered; the tab gone; from the preview; with the map and each of its two boxes;
  marks from before are gone; Remove Position is then enabled and asks for exactly those, for one image when its Location has been read; the keys; a list of several thousand made-up paths, found in one pass; no file changed.
- **Tests to change:** those of T688 that hold the window's texts, its one button or its keys. No other existing test.
- **Rules:** no new dependency. Tests keep to `docs/TESTING.md` §4.8, and none lets the real worker change a file; at most six images in a run that frames are drawn for.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and `git status` show only files named above and this task's file.

## Log

| Date | Status | What |
|---|---|---|
| 2026-12-24 | Blocked | Written from the chain, 5b, and the code of the summary, the marking, the tabs' lists and the catalog's queries; waits for its cold read |
