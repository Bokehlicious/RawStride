# T499. Catalog tabs for All Photos, a month, a folder, Last Import, Missing and Could Not Be Read — Done

- **Why:** ADR 0030 K6c (K-Q79–K-Q83, K-Q93–K-Q95, §5.7). Each row of the library's Catalog
  section (T500) opens a catalog tab of its own kind. This task makes those tabs and a method that
  opens each; T500 draws the rows that call it. T497 gave the query its scope.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_tab.rs`,
  `crates/rawstride/src/tabs.rs`, `crates/rawstride/src/catalog_query.rs`,
  `crates/rawstride/src/catalog_text.rs`, `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/lib.rs` (exports only), `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — the catalog tab's query queue, its answers and T494–T495's Missing marks in
  `main.rs` must be followed (ADR 0030 §5.7: Opus throughout).
- **What:**
  1. **A tab's kind (`catalog_tab.rs`).** Add
     `pub enum CatalogKind { Search, AllPhotos, Month { year: i32, month: u8 }, Undated,
     Folder { volume_key: String, folder: String, name: String }, LastImport, Missing,
     Unreadable }` (deriving `Debug`, `Clone`, `PartialEq`, `Default` with `Search`, as
     `CatalogSearch` derives them) and a field `kind: CatalogKind` in `CatalogSearch`. `name` is
     the title the opener gives (T500: the folder's last name, or the disk's name for a disk's
     top folder, whose stored `folder` is empty). A method gives the query's scope (T497's
     `Scope`): `Folder` → `Scope::Folder`, `Undated`, `LastImport`, `Missing` and `Unreadable` →
     their scopes, `Search`, `AllPhotos` and `Month` → `Scope::Search`.
  2. **The query (`catalog_query.rs`, `main.rs`).** `QueryRequest` carries the kind (owned), and
     `run_query` passes its scope. In `send_catalog_queries`, a tab whose kind is not `Search` sends
     its query also when the search box and the filters have no condition (K-Q80); a `Search` tab
     without a condition stays empty as today (K-Q53). The empty contact sheet's hint (near
     `main.rs:7504`, "type in the search box…") is shown only in a `Search` tab; a tab of another
     kind with no hits shows the usual "no hits" text.
  3. **A month is a filter row (K-Q81).** A `Month` tab opens with one row in its filter: Capture
     Date between the month's first second and the last second before the next month's first
     (wall-clock seconds, no time zone, as T497's `months`). The row is shown and can be changed in
     "Filter…" like any row; the tab's kind and title stay. No Capture Date is T497's
     `Scope::Undated`, not a row: the filter has no "has no value" for Capture Date.
  4. **Opening (`main.rs`, `tabs.rs`).** Add `fn open_catalog_kind(&mut self, kind: CatalogKind)`.
     If an open catalog tab has an equal kind, it is made active (also when its month row was
     changed or a search typed) and its query runs again, as F5 does, so Last Import after an
     import and Missing after a change agree with the section's counts; otherwise a new catalog tab opens with that kind, in the
     grid, and its query is marked as `open_catalog_search` does. `Tabs::open_catalog` takes the
     kind as a new argument; its callers (`open_catalog_search`, near `main.rs:4041`, and the
     tests in `tabs.rs`) change only by that argument (`CatalogKind::Search`), which this task
     allows (`docs/tasks/README.md` rule 5). The cursor is not put in the search box. While the
     catalog is not `Open` nothing opens. `Search the Catalog` keeps opening a `Search` tab as
     today. Until T500 calls it, `open_catalog_kind` is reached only from tests: mark it
     `#[cfg_attr(not(test), allow(dead_code))]` with a comment naming T500, which removes it.
  5. **The Missing tab (K-Q83).** When a `Missing` tab loads a query answer, every listed path is
     put into its `missing` set, in `Tab::load_catalog_files` (`tabs.rs`) right after it empties
     the set (T494). So each cell shows "Missing", and T495's refusals apply to every write there.
     A file that came back is found by T495's own test before a refusal and written as usual. The
     thumbnails fail, and T494's check passes over paths already marked, so no `SetMissing` is
     written again. Until K6b the cells have no picture.
  6. **Not connected (K-Q93).** A `Folder` tab on a volume not connected lists no images. Its
     images are counted in K-Q57's "not connected" status text, but a catalog folder or an
     in-between folder often has no images of its own, so the count may be 0. So `run_query`
     tells in its answer whether a `Folder` scope's volume was connected, and such a tab shows
     `catalog_folder_not_connected_text(name)`, "{name} is on a disk that is not connected.", in
     its contact sheet in place of the "no hits" text, whatever the count.
  7. **Titles (`catalog_text.rs`, `docs/tasks/README.md` rule 13).** `catalog_tab_title_text`
     takes the kind (it is called only from `Tabs::titles`, near `tabs.rs:725`): "All Photos",
     "{month} {year}" (English month names, for example "March 2024"; the month's name from one
     function, `month_name_text(month)`, which T500 uses too), "No Capture Date", the
     `Folder` kind's `name`,
     "Last Import", "Missing", "Could Not Be Read", and "Catalog" for `Search`; each followed by
     ": {search text}" when the search box is not empty, as "Catalog: {search text}" is today. The
     month name is made inside the same function from one template.
  8. **Glossary (`docs/glossary.md`).** Rows for **All Photos**, **Last Import**, **Could Not Be
     Read**, **No Capture Date**, each naming ADR 0030 K-Q80–K-Q83 or K-Q95 and T499, and the
     row for **catalog tab** updated with the new titles. The row for **Missing** names the Missing
     tab.
- **Edge cases (approved with this text):**
  - the cap: All Photos with 250,000 images lists the newest 10,000, and the status line says
    "Showing 10,000 of {n} images" (K-Q94, T483's text);
  - Missing images and images on a disk not connected are left out of every tab but Missing, with
    K-Q57's status texts;
  - the Missing tab lists only the Missing images on a connected disk; the others are counted in
    K-Q57's "not connected" text (K-Q96);
  - a month or No Capture Date tab whose images were all deleted since the section was read: the
    tab is empty with the usual "no hits" text;
  - the catalog turned off while such a tab is open: as a catalog tab today;
  - Last Import while the index still reads the import: the files read so far; F5 or a new click
    on the row shows more;
  - a move (P or X) in the Last Import tab takes the image out of Last Import (a move is a remove
    and a new row, T498), and Undo Move does not bring it back;
  - a file that came back, in the Missing tab: T495 takes it out of the set and writes; the next
    reload marks it again until the catalog clears its mark (the next change check or K4's hook
    after that write). A known limit, written by the reviewer at Done.
- **Tests to add:**
  - `catalog_tab.rs`: each kind gives its scope.
  - `catalog_text.rs`: each title, with and without a search text; a month name for January and
    December; the not-connected text.
  - `main.rs`, through the shell's `SearchWindow` tests with a temporary catalog (as the K5 tests
    do):
    - All Photos with no condition lists every image of a connected disk, newest first when sorted
      by capture time;
    - All Photos with a hit limit of 2 (`catalog_hit_limit`) of 3 images keeps the two newest, also
      when sorted by name;
    - a month tab lists only that month's images, and "Filter…" shows its Capture Date row;
    - a No Capture Date tab lists the readable image without a capture time, and not an
      unreadable one;
    - an All Photos tab with no hits shows the "no hits" text, not the search hint;
    - a `Folder` tab lists only that folder's images, not a subfolder's;
    - a `Folder` tab on a volume not connected: no images, and "{name} is on a disk that is not
      connected.", also for a folder with no images of its own;
    - Last Import opened, then an import, then Last Import clicked again: the same tab, now with
      the new files;
    - a Last Import tab after an import lists the imported files (T498);
    - a Could Not Be Read tab lists an unreadable image;
    - a Missing tab lists a Missing image with "Missing" in its cell; a star key on it is refused
      with T495's text and nothing is written;
    - opening the same kind twice makes the first tab active; two different months give two tabs;
    - a search typed in an All Photos tab narrows it, and the title becomes "All Photos: {text}".
- **Not in this task:** the section and its rows (T500); Remove from Catalog… (T501); the catalog's
  thumbnails (K6b); the Offline mark (K6d).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Blocked | Written from ADR 0030 K-Q79–K-Q83, K-Q93–K-Q95; waits for T498, the owner's approval of the text and the edge cases, the cold read and the chain review (T496–T502) |
| 2026-12-10 | Blocked | Cold read: No Capture Date is T497's `Scope::Undated`, not a filter row (the filter has no "has no value" for Capture Date); `Tabs::open_catalog` takes the kind, its callers changed by that argument only; the Missing set refilled in `Tab::load_catalog_files`; the search hint near `main.rs:7504` only in `Search` tabs; `open_catalog_kind` allowed as unused outside tests until T500; `Folder` carries its title `name` (a disk's top folder has no last name); "same kind" means an equal kind, as it is; `CatalogKind`'s derives; the came-back file in the Missing tab noted as a known limit |
| 2026-12-10 | Blocked | The owner approved the text and the edge cases; waits for T498 |
| 2026-12-10 | Open | T498 is Done |
| 2026-12-10 | Ready for review | Added catalog tab kinds, scoped queries, refresh on reopening, and 17 tests. The owner approved updating the measurement caller and keeping T483’s counts without thousands separators. Verification: `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 2391c2b1904f045cfa743b71cbb9c186bc9bf6d6`, `Tested state: files 178377841a6b495b1d1adfdc746c922a2f46a803ce24088a6b7b0be2b65f1ec0`, `Tested state: unchanged during the run`. All seven checks OK. |
| 2026-12-10 | Done | Review: every point and test is there (17 tests: 1 in `catalog_tab.rs`, 3 in `catalog_text.rs`, 13 shell tests). The month row uses the same bounds as T497's `months` (`day_number`, the last second before the next month). Outside the file list: `crates/rawstride/tests/catalog_tab_measure.rs`, only the new `CatalogKind::Search` argument of `Tabs::open_catalog`, approved by the owner during the run. The capped text keeps "Showing 10000 of …", as ADR 0030 K-Q59 writes it, so no decision to record. `docs/test-inventory.md`: the crate row was updated but not the total; the reviewer set it to 3932 passed from `test-output.txt`. `.\tools\check.ps1` all OK by the reviewer (same tested state as the agent's run), no clippy warnings. Leftover: the came-back file in the Missing tab, in `known-limits.md` "When the catalog is behind the disk", as the edge cases said. No user-visible change until T500 calls `open_catalog_kind`, so no change-log line. T500 Open |
