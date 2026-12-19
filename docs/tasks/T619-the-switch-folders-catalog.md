# T619. ADR 0030 K9: the switch Folders | Catalog drawn, and when it is held — Open

- **Why:** ADR 0030 §5.8 (owner, 2026-12-13), the owner's walkthrough: one window in three
  states. The catalog off: as today. The catalog on, Folders: the same. The catalog on, Catalog:
  the library shows only its Catalog section, and the tabs are catalog tabs. K-Q124 (the switch)
  and K-Q133 (the switch held on Folders while the catalog cannot be used). T610 built the two
  sets of tabs and the shell's function that switches them, T624 the answers by id. Chain: T602 →
  … → T610 → T624 → T619 (this task) → T620 → T611 → T621 → T622 → T613 → T623.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/library_text.rs`, `crates/rawstride/src/catalog_text.rs` (one text),
  `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — the switch's holds depend on the catalog's state and on a busy move or delete,
  over T610's two sets of tabs.
- **Looks like:** the folder tabs' row at the top of the contact sheet (the `selectable_label`s
  drawn from `self.tabs.titles()` in the frame's tab row), which is RawStride's own tab row though
  egui draws it: the switch is two such labels, "Folders" and "Catalog", the chosen one selected,
  at the top of the library column above its first section band (`draw_library`, before
  `draw_library_band`), with the band's text colours from `palette(shell.theme)` and its focus
  outline (`library_focus_outline`). The word "Folders" above the Folders band in Folders mode is
  intended.
- **What:** (find functions by name; line numbers move)
  1. **K-Q124, the switch:** with the catalog off nothing is drawn and the program is as today.
     With it on, the switch is drawn as **Looks like** says, its texts `LibraryText::Folders` and
     `LibraryText::Catalog`, and a click calls T610's switch function. In Folders the library and
     the program are as with the catalog off, except the Catalog section is not shown; in Catalog
     only the Catalog section is shown (Folders, Favourites and Recent are not drawn) and it can be
     collapsed as today. Every tab of Catalog is a catalog tab: switching to an empty Catalog set
     and closing its last tab open All Photos (`open_catalog_kind`). The search box of a catalog
     tab searches the catalog (it does today). `sync_search_edit` loads the box anew after the
     switch.
  2. **Until T621 and T622:** in Catalog mode, opening a folder (File ▸ Open Folder…, a drop, the
     library's row of a root not found) or an import first switches to Folders and opens there as
     today, so no folder tab enters the Catalog set.
  3. **K-Q133:** while the catalog cannot be used (`CatalogState` other than `Open`) the switch is
     drawn but held on Folders and does not react; its tooltip is `catalog_state_text`'s reason
     (K-Q85, K-Q27), and while `Opening` a new text `catalog_opening_hover()` in `catalog_text.rs`,
     "The catalog is being opened.". If it happens while Catalog is shown, the program switches to
     Folders; the Catalog tabs are kept and shown again when the switch is used once the catalog
     is open. The switch is also held, without a new text, while a delete or a move is busy, so the
     tabs they work on stay shown until they end; the switch to Folders when the catalog cannot be
     used waits for them too. It is held the same way while an import runs (`import_tabs`), since
     `import_placed` opens folder tabs in the shown set until the import ends (owner, 2026-12-19,
     ADR 0030 K-Q133). When the owner turns the catalog off in Settings
     (`save_catalog_page`), the Catalog tabs are closed and Folders is shown.
  4. The glossary gets the switch ("Folders | Catalog", with the two modes).
  5. **Saved tab indexes:** a map drag in progress (`MapDrag`) holds a tab index only; it is
     cleared by a switch or carries the tab's catalog id, so a switch never lets it point at a tab
     of the other set (T610's cold read). `SearchTab` already compares the folder and the catalog
     id beside its index; `sync_search_edit` after the switch (point 1) is enough for it.
- **Tests to add:** in `main.rs` (the shell's test fixture, through clicks on the drawn switch):
  with the catalog off no switch is drawn; with it on, a click on "Catalog" shows only the Catalog
  section and All Photos; "Folders" brings back the folder tabs as they were; the switch does not
  react while a move is busy, nor while an import runs; closing the last catalog tab opens All Photos; held on Folders with
  the tooltip while the catalog is held by another window; turning the catalog off in Settings
  while Catalog is shown shows Folders; in Catalog, Open Folder switches to Folders (point 2).
  The tests that wait for the catalog's open or a query answer name what they wait for
  (`docs/TESTING.md` §4.8). Existing tests that opened a catalog tab beside folder tabs are changed
  only where K-Q124 changes the behaviour; each is named in the report.
- **Not in this task:** the mode at start, Search the Catalog and the View menu (T620; until then
  Search the Catalog in Folders still opens a catalog tab among the folder tabs, accepted by the
  owner, 2026-12-19, ADR 0030 K-Q124); Show in
  Folders and Catalog (T611); opening from outside into a catalog tab (T621); an import into Last
  Import (T622).
- **Rules:** `docs/tasks/README.md` (rule 13 for the texts, rule 14 for the switch's look). No new
  dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Split from T610 (owner, 2026-12-19): T610's points 3–5 and the switch's part of point 9; their cold read and chain review notes (2026-12-18, in T610's log) stand. Point 2 now names T621 and T622, which replace it. Waits for T610 and its own cold read |
| 2026-12-19 | Blocked | Cold read 1 (names checked against the code by the reviewer first; point 5 corrected: `SearchTab` already compares the folder and the catalog id). Nothing harms files. Written in: point 3, the switch to Folders when the catalog cannot be used waits for a busy move or delete. Two questions to the owner: (1) an import that runs places folder tabs at each `Placed` event (`import_placed`, `open_import_folder` open in the shown set), so a switch to Catalog during an import lets a folder tab into the Catalog set; (2) Search the Catalog (`open_catalog_search`, `Tabs::open_catalog`) still opens a catalog tab in the Folders set until T620. The cold read's estimate: 4–6 hours |
| 2026-12-19 | Open | Owner, 2026-12-19, recorded in ADR 0030: the switch is held on Folders while an import runs, as for a move or a delete (K-Q133); between this task and T620, Search the Catalog in Folders opening a catalog tab among the folder tabs is accepted (K-Q124). Point 3, its test and "Not in this task" written in (checked against the code by the reviewer: `import_placed`, `open_import_folder`, `open_catalog_search`). Cold read 1 found nothing more that stops it; no second cold read |
