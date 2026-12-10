# T510. Catalog section: folders sorted without case, a disk's letter once, one tab per folder, the disk's own icon — Done

- **Why:** the backlog sort after K6c's hand check (owner, 2026-12-10: no known limit stays). Four
  items of `known-limits.md`, "The library's Catalog section": subfolders sorted with capitals
  first, a disk without a name showing its letter twice ("D: (on D:)"), a second tab for a folder
  on a disk not connected after the disk's name changed, and the fixed drive's icon on every disk.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/library_catalog.rs`,
  `crates/rawstride/src/library_text.rs`, `crates/rawstride/src/main.rs`,
  `docs/test-inventory.md`.
- **Model:** Sonnet — one layer (the library's Catalog section), three code files, the functions
  named, no design choice left.
- **Looks like:** the Catalog section's rows as T503 drew them (`draw_catalog_rows`); a disk row's
  icon as the Folders section's drive rows choose it (`icons::icon_of_drive`).
- **What:**
  1. **Sorting (`library_catalog.rs`).** `FolderChildren::into_rows` (near `:231`) collects
     `(name, row)` pairs, sorts them with `sort_by_cached_key(|(name, _)| (name.to_lowercase(),
     name.to_string()))` as the Folders section sorts subfolders (`library.rs` near `:314`), and
     returns the rows, so "apple" comes before "Banana". The `BTreeMap` stays for building.
  2. **A disk without a name (`library_catalog.rs`, `library_text.rs`).** Today
     `catalog_library_disk_name` (`library_text.rs` near `:111`) falls back to the letter ("D:")
     when there is no label, and `catalog_disk_text` adds " (on D:)" again. Change:
     - `disk_name` (`library_catalog.rs` near `:215`) returns `(String, bool)`: the name and
       whether it is a label (the label it uses, the drive's or else the stored root's, is
       `Some` and not empty).
     - `CatalogRowText::Disk` (`library_text.rs` near `:77`) gets that `bool` as a third field.
       In `catalog_row_text` (near `:95`), a disk without a label in `RootState::Connected(letter)`
       gets `drive_text(letter, None, true)` (near `:152`, "{letter}:", as the Folders section
       shows a drive without a label); every other case calls `catalog_disk_text` as today.
     - `catalog_text.rs` and the Settings ▸ Catalog page (`main.rs` near `:3566–3571`) are
       unchanged.
  3. **One tab per folder (`main.rs`).** `open_catalog_kind` (near `:4201`) finds an open tab of
     a `CatalogKind::Folder` by `volume_key` and `folder` only, not by `name` (as
     `CatalogRow::selected` does). Inside the `if self.tabs.activate(index)` branch, before
     `refresh_catalog_tab`, the active tab's `search.kind` is set to the clicked kind when it
     differs (a new name), through `self.tabs.active_mut()`; the title follows, since it is made
     from the kind each frame. Every other kind compares as today.
  4. **The disk's own icon (`library_catalog.rs`, `main.rs`).** `CatalogRow` gets a public field
     `drive: Option<DriveKind>`: `None` in `CatalogRow::new` (near `:43`) and `folder_row` (near
     `:271`); for a disk row, `catalog_rows` sets it when the disk's state is
     `RootState::Connected(letter)` to the kind of the drive in `drives` with that letter.
     `draw_catalog_rows` (`main.rs`, the icon match near `:18966`) paints a disk row with
     `icon_of_drive(kind)` when it is `Some`, and `LibraryIcon::FixedDrive` otherwise (a disk not
     connected: the catalog does not store a drive's kind).
- **Tests to add:**
  - `library_catalog.rs`: subfolders `"Banana"`, `"apple"`, `"cherry"` come out as apple, Banana,
    cherry; a connected disk without a label has the text `"D:"`; a connected disk with a stored
    label keeps "Label (on D:)"; a connected removable drive's row has
    `Some(DriveKind::Removable)`; a disk not connected has `drive: None` and its text as today.
  - `library_text.rs`: `catalog_row_text` for a connected disk without a label gives `"D:"`.
  - `main.rs`, through the drawing: rows built with `catalog_rows` and a `Drive` of kind
    `Removable` whose `volume_key` matches the root (not the `library_with_catalog_rows` fixture,
    which passes no drives) paint the disk row with the removable drive's icon, checked as
    `catalog_rows_paint_drive_and_folder_icons_and_align_iconless_names` (near `:25713`) checks
    the shapes.
  - `main.rs`, through `click_library_row`: a root at the disk's root (`path: ""`) on a disk not
    connected, stored label "Archive": click "Archive"; then rows built again with the stored
    label "Photo archive", click "Photo archive": one catalog tab, whose kind's `name` is "Photo
    archive".
- **Existing tests changed (owner's decision, this sort; allowed, not a rewrite under rule 5):**
  the `Text::Disk(…)` calls in `library_text.rs`'s tests (near `:228`) gain the `bool` (`true`,
  same expected text); expected row orders or disk texts in `library_catalog.rs`'s tests where a
  point above changes them. Nothing else in them.
- **Not in this task:** storing a drive's kind in the catalog; a right-click menu on catalog rows;
  the Settings ▸ Catalog page's texts.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–14. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Open | Added from the backlog sort after K6c's hand check (owner, 2026-12-10: no known limit stays). Cold read: `CatalogRowText::Disk` and `catalog_row_text` are in `library_text.rs` (named, `catalog_text.rs` left out, the no-label text is `drive_text`); "a label" is the one `disk_name` uses, drive's or stored; the tab test needs a root at the disk's root, the icon test its own rows with a removable drive; `drive: None` in `CatalogRow::new` and `folder_row`; where the kind is replaced and how the sort keeps the names settled; the Settings page unchanged |
| 2026-12-10 | Ready for review | Implemented all four Catalog changes and added six regression tests. 3988 passed, 138 ignored, 0 failed.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD dfd7054dad35d72158b19fd532ae918be4964a28`<br>`Tested state: files 34262c0c2391a913be3db0ecec2d0c4e7271b1a212fabd36922c989278b50d8e`<br>`Tested state at end:`<br>`Tested state: HEAD dfd7054dad35d72158b19fd532ae918be4964a28`<br>`Tested state: files 34262c0c2391a913be3db0ecec2d0c4e7271b1a212fabd36922c989278b50d8e`<br>`Tested state: unchanged during the run`<br>`Summary:`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`commit message hooks: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK`<br>`cargo doc --workspace --no-deps: OK` |
| 2026-12-10 | Done | Review: the diff matches points 1–4 and every test asked for; only the named files changed; existing tests changed only as allowed. Reviewer's `.\tools\check.ps1`: all OK, 3988 passed, 138 ignored, 0 failed, no clippy warnings; same tested state (HEAD dfd7054, files 34262c0c…). Leftovers: none (the four known limits were removed at the backlog sort). Change log: one line under Fixed |
