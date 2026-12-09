# T489. Search the Catalog's key also from the search box (ADR 0030 K5) — Open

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
- **Not in this task:** other actions of the key map while a text field has the keyboard (they
  keep today's rule); the menu (it already works).
- **Rules:** `docs/tasks/README.md`; no new user-visible text.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-09 | Open | Added from the owner's hand check of K5 (point B5) |
| 2026-12-09 | Open | Cold read: the command bar is drawn before the key loop and egui's text field deletes after the cursor on Ctrl+K, so the key is now taken in `ui()` before the box is drawn (points 2–3, a test with the text selected); "the box has the keyboard" defined by its id (point 1), so the camera-data search box keeps today's rule (a test); the preview's path corrected (the key map gives no chord there); how to move the key in a test named; Model Opus |
