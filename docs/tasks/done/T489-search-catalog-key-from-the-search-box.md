# T489. Search the Catalog's key also from the search box (ADR 0030 K5) — Done

- **Why:** the owner's hand check of K5 (2026-12-08, point B5): Ctrl+Shift+K does nothing right
  after the user has typed in the command bar's search box; it works from the menu, and from the
  key when the grid has the keyboard. In the window's key loop (`main.rs`, where
  `keyboard_taken` is computed before `self.key_map.action_of`) no action of the key map acts
  while a text field has the keyboard, so a key moved to a letter cannot act while the user types.
  Search the Catalog is meant to be pressed right after typing a word: it takes the box's text
  into a new catalog tab (`open_catalog_search`).
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/main.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — the order of drawing and key handling within a frame, and egui's own handling
  of Ctrl+K in a text field (cold read).
- **What:**
  1. **Which box:** `draw_search_box` keeps the search box's `response.id` in a new field of the
     window (for example `search_box_id: Option<egui::Id>`). "The search box has the keyboard"
     means `ctx.memory(|m| m.focused()) == self.search_box_id`. Only this box is meant; any other
     text field (for example the camera-data search box of the side column) keeps today's rule.
  2. **The key taken before the box sees it:** the command bar (and its search box) is drawn in
     `ui()` before `draw()`, where the key loop runs, and egui's single-line text field treats
     Ctrl+K, also with Shift, as "delete the text after the cursor" (with all text selected, as
     after Ctrl+F or after a new catalog tab, it clears the box). So in `ui()`, before the command
     bar is drawn, when the search box has the keyboard (point 1) and a pressed key's chord is the
     one the key map gives `KeyAction::SearchCatalog` in `KeyView::Sheet` and holds Ctrl or Alt,
     the key event is taken out of the frame's input (`ctx.input_mut`, for example
     `consume_key`) and a new field (for example `search_catalog_key: bool`) is set.
  3. **The action:** in the key loop of `draw()`, when that field is set (taken with
     `std::mem::take`), the search box's text is applied first if an edit is waiting
     (`search_edited_at` is `Some`: `apply_search_when_due(ctx, true)`, which applies at once and
     also gives the folder tab that search, as the delay would have), then
     `key_map_action(.., KeyAction::SearchCatalog, ..)` runs as for the key in the grid. In the
     preview the key map gives the action no chord (`acts_in` is `Sheet`), so nothing changes
     there. Every other action, Search the Catalog moved to a key without Ctrl or Alt, and every
     other text field keep today's rule (nothing while a text field has the keyboard).
  4. **A held key** (review, 2026-12-09): a key event of point 2 with `repeat: true` is taken out
     of the input as well, but does not set the field. `open_catalog_search` gives the new tab's
     search box the keyboard, so without this a held Ctrl+Shift+K opens a new catalog tab at each
     repeat of the key, from the box and also after a first press in the grid.
- **Tests to add** (in the `SearchWindow` tests of `main.rs`, through the key as
  `search_catalog_shortcut_opens_in_grid_and_does_nothing_in_preview` does):
  - A word typed in the search box of a folder tab (`type_search`), without `finish_delay` and
    without Enter, then Ctrl+Shift+K: a catalog tab opens whose search is the word, and its hits
    come (`wait_for_reply`).
  - The same after `finish_delay`, still without Enter: the same result.
  - Ctrl+F in a folder tab whose search is applied (the box's text all selected), then
    Ctrl+Shift+K: the new catalog tab searches the word, and the box still shows it.
  - Search the Catalog moved in the key map to a letter not bound to another action in the
    contact sheet (a keys file and `load_key_map`, as the key map tests near the end of `main.rs`
    do; the action's name is `search_catalog`): typing that letter in the search box (a key event
    and its `egui::Event::Text`, in one `draw_frame`) puts it in the box and opens no catalog tab.
  - Ctrl+Shift+K while the side column's camera-data search box has the keyboard opens no catalog
    tab.
  - Point 4: Ctrl+Shift+K in the search box of a folder tab, then in the next frames the same key
    with `repeat: true` (three repeats): one catalog tab is opened, not four, and the box's text is
    unchanged.
- **Not in this task:** other actions of the key map while a text field has the keyboard (they
  keep today's rule); the menu (it already works).
- **Rules:** `docs/tasks/README.md`; no new user-visible text.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-09 | Open | Added from the owner's hand check of K5 (point B5) |
| 2026-12-09 | Open | Cold read: the command bar is drawn before the key loop and egui's text field deletes after the cursor on Ctrl+K, so the key is now taken in `ui()` before the box is drawn (points 2–3, a test with the text selected); "the box has the keyboard" defined by its id (point 1), so the camera-data search box keeps today's rule (a test); the preview's path corrected (the key map gives no chord there); how to move the key in a test named; Model Opus |
| 2026-12-09 | Ready for review | The focused command bar search box dispatches the modified Catalog shortcut after applying a pending edit. Five regression tests passed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD f650e6312664d867ecbb29b1630172fe0017885f<br>Tested state: files b4a98bd22fab63e57530de3d55d90ad5923657423de09369e033269ba37cadd5<br>Tested state at end:<br>Tested state: HEAD f650e6312664d867ecbb29b1630172fe0017885f<br>Tested state: files b4a98bd22fab63e57530de3d55d90ad5923657423de09369e033269ba37cadd5<br>Tested state: unchanged during the run |
| 2026-12-09 | Open | Review, sent back: points 1–3 and the five tests are done as written, and the reviewer's `check.ps1` is all OK (3,859 passed, 138 ignored, 0 failed, no code warnings). Left: (a) a held Ctrl+Shift+K opens a new catalog tab at each key repeat, since the new tab's box gets the keyboard and the repeats are taken as presses: point 4 and its test added; (b) `docs/test-inventory.md`: the total at the top (still 3854, without T489) is not updated, only the crate row. The code so far stays uncommitted; go on from it. |
| 2026-12-09 | Ready for review | The focused search box consumes Catalog shortcut repeats without opening another tab. The new test covers a first press in the search box and in the contact sheet. The inventory includes all six T489 tests and the updated workspace total of 3860 passed, 138 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD f50524f4d846ab71306da7bfaa44b74f132dba53<br>Tested state: files 53888e57fe82d40f2c5060e5ba6b40dec11d1641647e8c38ac1e329b20e5517e<br>Tested state at end:<br>Tested state: HEAD f50524f4d846ab71306da7bfaa44b74f132dba53<br>Tested state: files 53888e57fe82d40f2c5060e5ba6b40dec11d1641647e8c38ac1e329b20e5517e<br>Tested state: unchanged during the run |
| 2026-12-09 | Done | Review of the second run: point 4 done (a repeated key is taken out but does not act) with its test from the box and from the grid; the inventory's total and crate row updated. The reviewer's `check.ps1`: all OK, 3,860 passed, 138 ignored, 0 failed, no code warnings. No leftovers. CHANGELOG: the Search the Catalog line under Added names the search box. |
| 2026-12-09 | Done | Hand-checked by the owner: Ctrl+Shift+K straight from the search box opens one catalog tab with the word, also with the key held. |
