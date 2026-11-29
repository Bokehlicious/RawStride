# T363. ADR 0017 U17-Q8–U17-Q10: Favorites, Recent's menu and the bands on the right — Done

- **Why:** ADR 0017 §6.7, U17-Q8–U17-Q10 (decided by the owner 2026-11-29 at T361's hand check).
  The section is spelt "Favourites", against the glossary's G5 (American spelling in every program
  text); a recent folder's right-click menu has only Clear Recent Folders, so a recent folder
  cannot be made a favorite from there; and the right columns still draw egui's collapsing
  headings, so they look different from the left column's bands (T361). The metadata window's
  sections get the same band in T364, after this task.
- **What the reviewer checked (2026-11-29):**
  - `crates/pw-loupe/src/library_text.rs`: `library_text` (about line 43: `Favourites`,
    `AddToFavourites`, `RemoveFromFavourites`) and the test `every_fixed_text_of_the_library`
    (about line 107).
  - `crates/pw-loupe/src/main.rs`: the field `library_has_focus` (about line 1875), reset each
    frame (about line 14939) and read by the central key loop (about line 10509, so Enter and
    Space on a focused band do not also act as keys); `draw_preview_column` (about line 7493:
    four `egui::CollapsingHeader`s Info, Zoom, Histogram, Clipping, about lines 7588–7646, inside
    `add_enabled_ui(!blocked)`, the `toggled` array and the `preview_*` toggles after the panel,
    about line 7664); `draw_columns` (about line 10074: the right column's call of
    `draw_inspector`, about line 10210, and the `inspector_*` toggles after it); `BandSection`,
    `BandItem`, `band_menu`, `band_title`, `band_symbol`, `library_focus_outline`,
    `BandResponse` and `draw_library_band` (about lines 14051–14200); `draw_library` (after
    them); `draw_folder_list` (about line 14581: the right-click menu of an entry, about line
    14662); `draw_inspector` (about line 14688: three `egui::CollapsingHeader`s Info, Metadata,
    Histogram, returning `[bool; 3]`); `library_action` (about line 10018: `AddFavourite` adds
    only when the folder is not a favorite yet); the test
    `library_band_titles_draw_the_section_names_in_capitals` (about line 15638).
  - `crates/pw-loupe/src/library.rs`: `FolderList::contains` (about line 524).
  - `docs/glossary.md`: rows 144, 145 and 149.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`,
  `crates/pw-loupe/src/library_text.rs`, `docs/glossary.md`, `docs/test-inventory.md` (rule 12),
  and this task's own file (status and log).
- **Model:** Sonnet — one layer, four files, the functions named, T361's band reused, no design
  choice left.
- **What:**
  1. **Favorites** (U17-Q8): in `library_text`, "Favourites" → **"Favorites"**, "Add to
     Favourites" → **"Add to Favorites"**, "Remove from Favourites" → **"Remove from Favorites"**.
     The test `every_fixed_text_of_the_library` and `library_band_titles_draw_the_section_names_in_capitals`
     ("FAVORITES") are changed to the new texts, because the requirement changed (U17-Q8), not to
     make them pass. **Not changed:** the `settings.txt` keys (`library_favourites`, `favourite`
     in `settings.rs`), so saved favorites are kept; the names in the code (`LibraryText::Favourites`,
     `BandSection::Favourites`, `library.favourites` and so on); comments; documents other than
     the glossary.
  2. **Recent's right-click menu** (U17-Q9): in `draw_folder_list`, a recent entry's menu holds
     **Add to Favorites** first (`LibraryAction::AddFavourite` with the entry's path), then **Clear
     Recent Folders** as today. Add to Favorites is greyed (`ui.add_enabled`) when the folder is
     already a favorite or no longer exists (`entry.exists` false); a greyed item has no hover
     text. `draw_folder_list` gets the favorites list as a parameter named `favourite_list:
     &FolderList` (from `draw_library`; the local `favourites` bool keeps its name) and asks
     `contains`. A favorite's menu stays Remove from Favorites alone. Whether the item is enabled
     comes from a pure function `fn can_add_recent_to_favourites(exists: bool, is_favourite:
     bool) -> bool` (true only when it exists and is not a favorite; the British spelling, as the
     other names in the code), tested.
  3. **The bands on the right** (U17-Q10):
     - `BandSection` gains `InspectorInfo`, `InspectorMetadata`, `InspectorHistogram`,
       `PreviewInfo`, `PreviewZoom`, `PreviewHistogram`, `PreviewClipping`; `band_menu` returns
       `&[]` for all seven (no "…"). The band's id stays `make_persistent_id(section)`, so each
       band has its own.
     - `draw_inspector` draws each of its three sections with `draw_library_band` (the title from
       `inspector_text` / `histogram_text` as today, the state from `shell.inspector_*`, an empty
       `refresh_hover`, `palette(shell.theme)`), and the section's content only when it is open.
       It still returns `[bool; 3]` (the bands' `toggled`), so the toggles in `draw_columns` stay.
       It gets a `has_focus: &mut bool` parameter, and `draw_columns` passes
       `&mut self.library_has_focus` directly (the left column has set it already; the bands only
       ever set it to true, as in `draw_library_band`, never clear it).
     - `draw_preview_column` does the same for Info, Zoom, Histogram and Clipping (state from
       `shell.preview_*`); `toggled` is filled from the bands. A local `band_focus = false` is
       passed to the bands, and `self.library_has_focus |= band_focus;` follows the panel,
       before the `if blocked { return; }`. The code after the panel that gives up the keyboard
       after a click stays, and a band's toggle counts as a click there (as the collapsing
       heading's does today), also from Enter or Space.
     - **Disabled:** when the band's `ui` is disabled (the preview column while a dialog is open,
       `add_enabled_ui(!blocked)`), `draw_library_band` checks `ui.is_enabled()` itself (egui
       still reports `hovered()` there) and draws the title and symbols in the palette's
       `weak_text`, with no hover strip and no focus outline. The left column is unchanged by
       this (it is not drawn disabled).
     - **Spacing:** egui's `item_spacing.y` in these columns stays as it is. Under an open band,
       `ui.add_space(PANEL_ROW_SPACING)` before the content and after it; after every closed
       band, the last one included, `ui.add_space(2.0)`. The content has no indent of its own
       (egui's collapsing heading indented it). The file name above the first band stays as
       today.
     - The doc comment of `library_has_focus` says it is set by the left column and by the bands
       of the right columns; the doc comment of `draw_library_band` (add one) says where it is
       used. The function keeps its name.
  4. **Glossary:** rows 144, 145 and 149: "Favourites" → "Favorites", "favourite" →
     "favorite" in the English texts; row 145 also says that a recent folder's right-click menu
     has Add to Favorites (U17-Q9, T363). Row 144 says the inspector's and the preview column's
     sections have the same band, without "…" (U17-Q10, T363). Named in the report.
- **Tests to add:** `main.rs`: a new test of `can_add_recent_to_favourites` for the four cases;
  in the existing test `library_band_menus_follow_the_section` (about line 15621), seven added
  asserts that `band_menu` is empty for the new `BandSection`s (adding, not changing). Changed as point 1 says: the two tests' "Favourites"
  texts. The look and the menus are the owner's hand check.
- **Not in this task:** the metadata window's sections (T364); the groups Address and More in the
  metadata window (U17-Q10: they keep their heading); U17-Q4–U17-Q7; `settings.txt`; what any
  library action does.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Blocked | Added after U17-Q8–U17-Q10 (owner, 2026-11-29, at T361's hand check); waits for its cold read |
| 2026-11-29 | Open | Cold read: line numbers right; no other file needed. Decided by the reviewer: the parameter `favourite_list`, the focus flag passed directly in `draw_columns` and with `|=` before the early return in the preview column, a band's toggle still gives up the keyboard there, the disabled band without hover strip or focus outline, `add_space(2.0)` after every closed band, `item_spacing` unchanged, no hover text on the greyed item, the seven asserts added to `library_band_menus_follow_the_section`, `can_add_recent_to_favourites` keeps the British spelling of the code |
| 2026-11-29 | Ready for review | Updated the Favorites labels and Recent menu, reused the section bands in the inspector and preview, and added test coverage. The menus and appearance await the owner's hand check. |
| 2026-11-29 | Done | Reviewed: points 1–4 and the tests as written; the disabled band also gives no `toggled` (harmless, a disabled `ui` gives no click). Reviewer: the glossary rows 144 and 145 keep "; added by T135" (the agent had changed it to a comma, not asked). `.\tools\check.ps1` all OK, 3010 passed, 0 failed, 116 ignored; no clippy warnings (only the incremental cache's hard-link warnings). `docs/test-inventory.md` updated by the agent (+1). CHANGELOG line under Changed. No leftovers. Awaits the owner's hand check (the menus and the look of the right columns' bands) |
| 2026-11-29 | Done | Hand-check fix (owner, 2026-11-29): the inspector's Metadata section draws each label in the weak text colour instead of bold, as the Info section does (`draw_inspector_metadata`); recorded in ADR 0017 §6.7. The rest of the hand check is still to come |
| 2026-11-29 | Done | Hand-checked by the owner 2026-11-29: approved, with the one fix above (f9af761) |
