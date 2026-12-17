# T589. ADR 0028 L9: the settings page Map — Done

- **Why:** ADR 0028 L9, §4.10, L9-Q1, L9-Q2, L9-Q3, L9-Q7 (owner, 2026-12-17). The user turns the
  street map on in Settings ▸ Map, where a plain text says what the provider sees, and sets how much
  disk the kept tiles may use. The maps start drawing it in T590. Chain: T587 → T588 → T589 (this
  task) → T590.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/settings.rs`,
  `crates/rawstride/src/shell.rs`, `crates/rawstride/src/shell_text.rs`,
  `crates/rawstride/src/lib.rs`, `crates/rawstride/src/main.rs`, `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Model:** Opus — the cold read found the window's fixture, its fields and a background job to
  settle; five code files.
- **Looks like:** the page General (`draw_general_settings` inside `draw_settings_card`,
  `settings_grid`, `draw_settings_note`); the choice as the histogram scale's radio buttons in
  `with_field_border` (`draw_marks_section`); Restore Defaults in the bottom panel as the page
  Preview's (`restore_preview`).
- **What:** (find functions by name; line numbers move)
  1. **The settings** (`settings.rs`), in `Settings`, read in `load_settings_and_library` and
     written in `save_settings_with_library` as `check_updates_at_startup` is (a line only when not
     the default; a value that is not valid keeps the default and reports its key as a problem, as
     today's keys):
     - `map_source: MapSource` (`pub enum MapSource { BuiltIn, Street }`, deriving `Debug`, `Clone`,
       `Copy`, `PartialEq`, `Eq`), key `map_source`, values
       `built-in` and `street`, default `BuiltIn` (L-Q2);
     - `map_tile_address: String`, key `map_tile_address`, default
       `https://tile.openstreetmap.org/{z}/{x}/{y}.png`; and `map_attribution: String`, key
       `map_attribution`, default `© OpenStreetMap contributors` (L9-Q1). They are not shown in the
       window: they let the source change without a new version, by the settings file;
     - `map_cache_mb: u32`, key `map_cache_mb`, default 500, kept within 50–20,000: a number
       outside is clamped when read without a problem reported; a value that is no number is a
       problem as above (L9-Q7);
     - `pub fn tile_source(&self) -> TileSource`: `TileSource::parse(&self.map_tile_address,
       &self.map_attribution, 19)` (T587); an address that does not parse gives
       `TileSource::openstreetmap()`, with its own attribution.
     `MapSource` is exported from `lib.rs` with the other settings items.
  2. **The page** (`shell.rs`): `SettingsPage::Map`, last in `SettingsPage::ALL` (seven to eight),
     its scroll id `settings-map`, and every `match` on the page extended (the bottom panel, the
     scroll id and the page body in `draw_settings_window`, `settings_text`). The two tests that
     list the pages, `settings_menu_lists_pages_in_order` (`shell.rs`) and
     `the_settings_pages_are_in_order_with_distinct_names` (`shell_text.rs`), are extended with
     Map, and only that.
  3. **What the page shows** (`main.rs`, a free function `draw_map_page(ui, &mut chosen, empty:
     &MapEmpty) -> bool` (returns the click on Empty), drawn in one `draw_settings_card` as the page
     General):
     - a choice of two (`ui.radio_value` on `chosen.map_source`, each in `with_field_border`):
       `Built-in map` and `Street map from the internet (OpenStreetMap)`;
     - under it the note (L9-Q3): `Map tiles are fetched from OpenStreetMap's servers. They see this
       PC's IP address and which area is viewed. No images or positions are sent.`;
     - a row in a `settings_grid`: the label `Disk space for map tiles`, an `egui::DragValue` on
       `chosen.map_cache_mb` with the range 50–20,000 and the suffix ` MB` (with its space), in
       `with_field_border`, and a button `Empty`;
     - under the row the note `Map tiles already seen are kept on this PC and shown without network.
       When the space is used up, the tiles used longest ago are removed.`, and the result of Empty
       (point 4) when there is one.
     The choice and the size take effect at Save, which keeps them through `save_settings_window`'s
     `..chosen`; `save_settings_window` also clamps `map_cache_mb` into 50–20,000. Cancel drops them.
  4. **Empty** (L9-Q7) acts at once, not at Save, and never on the window's thread (a full cache
     can be many thousands of files):
     - new `Loupe` fields: `map_tile_folder: Option<PathBuf>`, set in `prepare_loupe` from T588's
       `map_tile_folder()` (tests set it to a test folder); and `map_empty: MapEmpty`, an enum
       `Idle`, `Running(Receiver<io::Result<()>>)`, `Done(Result<(), String>)`;
     - a click starts a thread that runs `TileCache::empty_all` (T587) on the folder and sends the
       result; `Loupe::ui` polls it every frame, the window open or not. The button is disabled
       while `Running` and when `map_tile_folder` is `None`;
     - `Done(Ok)` shows the note `The kept map tiles were removed.`, `Done(Err)` the line `The map
       tiles could not be removed: {error}`; `close_key_page` (which runs at Save and at Cancel)
       turns `Done` into `Idle`, so the line is gone at the next opening; it leaves `Running` as it
       is, so a second Empty cannot start while one runs;
     - the tile worker, which T590 adds, is moved into that thread and stopped there with
       `MapTiles::stop` before `empty_all`, so nothing writes while the folder is emptied and the
       window never waits; T590 says so in its own points.
  5. **Restore Defaults** in the bottom panel's new Map arm, as the page Preview's: sets
     `map_source`, `map_cache_mb`, `map_tile_address` and `map_attribution` of the window's copy to
     their defaults; the Empty line stays.
  6. **The texts** (rule 13), in `settings_text` (`shell_text.rs`): the page's name `Map`, the two
     choices, `Disk space for map tiles`, ` MB`, `Empty`, the two notes and the result note; the
     failure from a function `map_empty_error_text(error: &str) -> String`, as
     `settings_save_error_text`, exported from `lib.rs`. `docs/glossary.md`: a row for the page,
     written "Map (Settings page)" to keep it apart from the Map view's row, with Built-in map,
     Street map, map tiles and the page's texts.
- **Tests to add:**
  - `settings.rs`: each of the four settings saved and read; the default writes no line; an unknown
    `map_source` value and a `map_cache_mb` of `x` keep the default and report their keys; 10 and
    99,999 are clamped to 50 and 20,000 with no problem; `tile_source()` with the default, with a
    valid other address and with an address without `{y}` (gives the default and its attribution).
  - `shell_text.rs`: every new text.
  - `main.rs`, with the map's `MapWindow` fixture (it draws the settings window), its
    `loupe.settings_path` set to a settings file in a test folder (so Save writes there and shows no
    message box) and `map_tile_folder` to a test folder, never the real `%LOCALAPPDATA%`:
    - the page Map is listed last and opens;
    - choosing the street map and Save sets `map_source` and writes it to the file; Cancel does not;
    - `map_cache_mb` set to 10 in the window's copy and saved gives 50;
    - Restore Defaults sets the four defaults in the window's copy;
    - Empty removes a file in the test folder, shows the note after the job ends (the test waits on
      it, at most 5 s), and the note is gone after Cancel and a new opening; Cancel while the job
      is held running and a new opening leave the button disabled;
    - `#[cfg(windows)]`: with a file in the folder opened by the test with
      `OpenOptionsExt::share_mode(0)` (a plain open does not stop a delete), Empty shows the failure
      line;
    - with `map_tile_folder` `None` the button is disabled.
- **Not in this task:** the tile worker in the shell and the drawing (T590). Showing the tile
  address and attribution in the window: a later provider is a task of its own (L9-Q1).
- **Rules:** `docs/tasks/README.md` (rules 13 and 14). No new dependencies. Existing tests change
  only as point 2 says. `docs/test-inventory.md` has very long lines: change its rows by a script.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-17 | Blocked | Added (ADR 0028 L9); waits for T588 |
| 2026-12-17 | Blocked | Cold read: `lib.rs` added (`MapSource` and the failure text exported); the two tests that list the pages extended; Restore Defaults as the page Preview's, the page drawn as General's; `parse`'s arguments; a clamped size reports nothing, a bad value its key; the fields `map_tile_folder` and `map_empty` named, the result cleared in `close_key_page`; Empty on a thread of its own, with the worker dropped first (in T590), so T588 has no `empty`; the fixture `MapWindow` with `settings_path` set, so Save shows no message box; the clamp tested through Save; `share_mode(0)` for the failure test; the suffix ` MB`; `with_field_border`. Model changed to Opus |
| 2026-12-17 | Blocked | Chain review: `MapSource`'s derives; the job polled every frame; `close_key_page` clears only a finished result, so two Empty jobs never run at once; the worker stopped on the Empty thread before the folder is emptied (in T590). The real worker never starts in these tests after T590: its start goes through T590's `start_map_tiles` field, set to a fake by `MapWindow` |
| 2026-12-17 | Open | T588 Done; cold read and chain review noted |
| 2026-12-17 | Ready for review | Done as written, with three additions for review: `draw_map_page` takes a fourth argument `has_folder: bool`, since `&MapEmpty` alone cannot disable Empty without a tile folder; a text `SettingsText::MapEmptyStopped` ("the job stopped before it finished") for a job that ends without sending its result; and `Settings::restore_map_defaults`, `MAP_CACHE_MB_RANGE` and `MAP_CACHE_MB_DEFAULT` in `settings.rs`. The window tests call `poll_map_empty` themselves, as `ui()` does, because `MapWindow` does not run `ui()`. `.\tools\check.ps1` all OK: 4646 passed, 145 ignored, 0 failed. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 21646a7a18c662aea5cf12ff1d3ff437d43ae331, files d4719cdf86de786a8b926bd2a04289ff5ae93c5d287d3cdd238168c9fe52c114, unchanged during the run |
| 2026-12-17 | Done | Review: points 1–6 and every test done; the page drawn as General's (`draw_settings_card`, `settings_grid`, `draw_settings_note`, the radio buttons in `with_field_border`, Restore Defaults as Preview's); the texts in `settings_text` and `map_empty_error_text`, the glossary row added. The three additions accepted: `has_folder`, `MapEmptyStopped` and the map constants with `restore_map_defaults`. Reviewer's `check.ps1` all OK: 4646 passed, 145 ignored, no clippy warnings; same files hash as the agent's run. Noted, not changed: an Empty whose job ends while the window is closed shows its result at the next opening (`close_key_page` clears only `Done`), which tells the user how it went. Leftovers: none; the change log line for the street map comes with T590, when the page has an effect. T590 Open |
