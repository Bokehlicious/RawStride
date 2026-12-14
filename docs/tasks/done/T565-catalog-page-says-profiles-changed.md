# T565. ADR 0030 K8a: the page Catalog says that a changed profile needs Update Catalog — Done

- **Why:** ADR 0030 K-Q139 (§5.9): after an editor profile is changed in Settings, the links are
  counted again at the next change check, and the page Catalog says that Update Catalog is
  needed. T564 stores, per catalog folder, the profiles its links were last counted with
  (`roots.link_profiles`, read by `Reader::root_profiles`, T562) when a whole catalog folder
  has been checked;
  this task shows the line while any catalog folder's stored profiles differ from the saved
  settings. It is the only text of K8a; the rest of K8a shows nothing new (ADR 0030 §5.9). The
  chain: T562 → T563 → T564 → T565, each Blocked until the one before is Done.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/editor_files.rs`,
  `crates/rawstride/src/catalog_text.rs`, `crates/rawstride/src/catalog_shell.rs`,
  `crates/rawstride/src/lib.rs` (the two new functions in its `pub use` lines),
  `crates/rawstride/src/main.rs`, `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — five code files, more than Sonnet's four (`reviewing.md` §6); otherwise
  one layer with its functions and text named.
- **Looks like:** the page Catalog's other lines under the list of catalog folders, drawn with
  `ui.label` as `settings_catalog_file_text` is in `draw_catalog_page` (`main.rs`).
- **What:** (find functions by name; line numbers move)
  1. **`editor_files.rs`:** `pub fn links_need_update(stored: &[(String, String,
     Option<String>)], programs: &[ExternalProgram]) -> bool` (the rows of
     `Reader::root_profiles`): true when at least one catalog folder's stored profiles differ
     from `profile_signature(programs)` (T563). Only a stored value counts: `None` (never
     counted: a folder just added, or a catalog just migrated to schema 6) never shows the line,
     since the folder's first check counts it by itself. The caller passes only the catalog
     folders on a connected disk: Update Catalog checks only those, so a folder on a disk that
     is not connected would keep the line on with nothing the user can do.
  2. **`catalog_text.rs`:** `pub fn catalog_profiles_changed_text() -> String`, one sentence:
     "The editor profiles have changed. Choose Update Catalog in the Catalog menu to find the
     edit files and exports again." Check the wording against `docs/glossary.md` ("Update Catalog",
     "Catalog (menu)", and how other texts name a menu command) and use its form; add the text
     to the glossary under the page Catalog's texts, naming this task (`README.md` rule 13).
  3. **`catalog_shell.rs`:** `CatalogShell::root_profiles()`, through `read_roots` as `roots()`
     and `root_counts()` are.
     **`main.rs`:** a field `settings_catalog_profiles_changed: bool` beside
     `settings_catalog_file_text`. `refresh_catalog_page` sets it from `links_need_update` with
     the rows of `self.catalog.root_profiles()` (an error counting as `false`) whose folder is
     connected (`root_state` with `settings_catalog_drives` gives `RootState::Connected`, as for
     the page's own rows) and
     `self.settings.external_programs`, only while the catalog is open (`CatalogState::Open`);
     otherwise `false`. `close_key_page` sets it to `false` with the page's other state; the
     struct literal that starts the window's state gives it `false`.
     `draw_catalog_page` draws the line, when the field is true, between the Add Folder button
     and the `settings_catalog_file_text` block: `ui.add_space(PANEL_ROW_SPACING);
     ui.label(…)`. The file line keeps its own `add_space` before it.
  4. The line follows the **saved** settings, not the draft of an open Settings window: a
     profile changed on the page External Programs shows the line the next time the window is
     opened after Save (as the companion field does, P-Q19). Like `settings_catalog_counts`, it
     is set where `refresh_catalog_page` runs (the window opened, a folder added or removed, a
     new catalog, the catalog opened), not when a change check finishes while the window stays
     open: the line then goes the next time the window is opened. Unticking Use the Catalog
     changes nothing until Save. Say this in a comment over the field.
- **Tests to add:**
  - `editor_files.rs`: `links_need_update` with (a) no roots; (b) a root with `None` and no
    active profile: false; (c) a root with `None` and the DxO PhotoLab profile: false; (c2) a
    root with `Some("")` and the DxO PhotoLab profile: true; (d) a root
    whose stored profiles equal the signature: false; (e) two roots, one equal and one
    differing: true; (f) a program renamed or its export rule changed after the signature was
    stored: true.
  - `catalog_text.rs`: the text, in full.
  - `main.rs`, beside `the_catalog_page_only_shows_thumbnail_size_with_a_catalog_path`: a
    catalog with one connected root whose stored profiles are `Some("")` (a
    `Change::SetRootProfiles` with `""`), the DxO PhotoLab profile set on a program in the
    window's settings. A second root on a disk that is not connected, with an old value, alone
    shows no line. The test opens the window (`window.open()`, so the
    catalog is Open), stores the root, calls `load_catalog_draft(true)` and then
    `refresh_catalog_page`: the field is true, and the page drawn with `page_frame` holds the
    text (`visible_menu_label(&shapes, text)`, as the catalog page's other drawn tests do).
    After a `Change::SetRootProfiles` storing the current signature and another refresh, the
    field is false and the text is not drawn. With the catalog turned off
    (`catalog.turn_off()`), the field is false.
- **Not in this task:** counting the links (T564); a check started by Save (the owner chose the
  line, K-Q139); the catalog tab (K8b).
- **Rules:** `AGENTS.md`; `README.md` (rule 13 for the text, rule 14 for the line).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (waits for T564) |
| 2026-12-14 | Blocked | Cold read: the files are enough (`main.rs`'s import list and the window state's struct literal are in `main.rs`). Written out: where the line goes and its spacing; the field cleared to `false`; the line is not updated when a check finishes while Settings stays open (as the counts); the drawn test's setup (`window.open()`, `load_catalog_draft(true)`, `page_frame`, `visible_menu_label`, `turn_off()`); the text got "the" before "edit files". No user text yet names a menu command, so the glossary's form "the Catalog menu" is used. Model: Opus (five code files) |
| 2026-12-14 | Open | T564 done |
| 2026-12-14 | Ready for review | The page Catalog shows the Update Catalog message when a connected folder was last checked with different editor profiles. The signature, text and drawn-page tests passed. `check.ps1` all OK (4420 passed, 144 ignored, 0 failed).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>Tested state at start and end:<br>`Tested state: HEAD 568a39a055d4504f9afcd0868d5052d1626085e7`<br>`Tested state: files 1b40eb0ddc2572766f3382b8ae3bc5c38eeee1a116a5b25cefbfa0671680e3fb`<br>`Tested state: unchanged during the run` |
| 2026-12-14 | Done | Review: every point and test as written; the line drawn with `ui.label` between Add Folder and the file line, as the page's other lines. Noted, not changed: the drawn test writes the current signature as a literal instead of computing it, so it breaks if the signature's form changes but cannot pass by mistake. The reviewer's `check.ps1` all OK (4420 passed, 0 failed, 144 ignored; no clippy warnings; same tested state as the agent's run). No owner decision in this task. Leftovers: the line not updated while Settings stays open, in `known-limits.md` (Settings ▸ Catalog). `CHANGELOG.md`: one Added line. K8a's chain is done; its row in `plans/` awaits the owner's hand check with K8b |
