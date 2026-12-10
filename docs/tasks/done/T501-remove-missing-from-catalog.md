# T501. Remove from Catalog… in the Missing tab — Done

- **Why:** ADR 0030 K-Q71, K-Q83 and K-Q96 (§5.6–§5.7): missing images can be removed from the
  catalog, so "Missing ({count})" goes down. RawStride asks first, names the count, and changes
  nothing on a disk. It acts on the marked images, or on every image listed in the Missing tab when
  none is marked. T496 added `Change::RemoveMissing`; T499 made the Missing tab; T500 made
  `CatalogShell` report each committed batch with its `WriteReport`.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/shell.rs`, `crates/rawstride/src/shell_text.rs`,
  `crates/rawstride/src/catalog_text.rs`, `crates/rawstride/src/lib.rs` (exports only),
  `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — a confirmation, a catalog write and the tab's and section's reload in
  `main.rs`'s catalog paths (ADR 0030 §5.7: Opus throughout).
- **What:**
  1. **The command (`shell.rs`, `shell_text.rs`, `main.rs`).** A new `Command::RemoveFromCatalog`
     (`shell.rs:915`), named "Remove from Catalog…" by `command_text` (`shell_text.rs:794`):
     - in the Catalog menu (`MENUS`, near `shell.rs:1440–1454`), last, after a separator;
     - in the right-click menu of an image (`image_context_entries`, near `shell.rs:1527`), last,
       only in a Missing tab (as `in_catalog` adds Go to Folder; a new parameter or a
       `CatalogKind` test, in the contact sheet, the preview and the compare's held side, which
       all call `image_context_menu`);
     - available in the grid and the preview (`Where::Both`, the default arm of `acts_in`,
       `shell.rs:1103`); enabled (`command_enabled`, `main.rs:12008`) only when the active tab is a
       Missing tab (T499's `CatalogKind::Missing`) with at least one shown image and the catalog
       is `Open`; greyed in the Catalog menu otherwise. No default key (`KeyAction::of_command`
       needs no change).

     The existing tests that list the Catalog menu's entries exactly (near `shell.rs:2209–2223`)
     and the right-click entries (`only_catalog_image_menus_offer_go_to_folder`, near
     `shell.rs:2752`, and the default-key test) change only by the new entry; this task allows that
     (`docs/tasks/README.md` rule 5).
  2. **Which images (K-Q96).** Here "marked" is the grid's selection (`marked_in`), not the
     Missing mark, which every image of this tab has. In the grid: the selected images that are
     shown (`marked_in(visible)`) when at least one is selected; otherwise every image shown in
     the tab (after its search and filters). In the preview and the compare: the image shown, as
     `Selection::targets` does there. Missing images not shown (on a disk not connected, past the
     cap, or hidden by a filter) are not touched. The images are taken when the question opens
     and kept with it, so a reload of the tab meanwhile does not change what is removed or the
     count asked about.
  3. **The question.** An in-app dialog drawn as Delete's confirmation is (`egui::Modal` with its
     own state, as `DeleteStep::Confirming`, near `main.rs:11491–11530`), not a Windows message
     box, and counted in `dialog_open` so other commands wait. Its text is
     `remove_missing_question_text(count)`: "Remove 1 missing image from the catalog? Nothing on
     the disk changes. This cannot be undone." / "Remove {count} missing images from the catalog?
     Nothing on the disk changes. This cannot be undone."; the buttons **Remove** and **Cancel** (`CatalogText::Cancel` exists). Esc and Cancel
     change nothing.
  4. **The write.** On Remove, the command's conditions are checked again (the catalog may have
     been turned off meanwhile); if they no longer hold, nothing is written and the status line
     says the catalog's state as Search the Catalog does. Otherwise one `self.catalog.write` with
     a `Change::RemoveMissing` per image, from each entry's `CatalogFileMetadata` (volume key,
     stored folder, file name); the batch's number (T500) and the Missing tab's id are kept. While
     that batch waits, the command is greyed, so a second removal cannot start. A submit error
     (`Closed`) is handled as in `catalog_after_write`; a later error comes with the batch's
     number in `poll`'s report (T500) and is shown as other catalog write errors; the kept number
     is dropped, nothing is removed, and the tab stays as it is.
  5. **After the batch is committed** (its number in `poll`'s report, T500, also when it finished
     while `turn_off` drained it): the Missing tab's query runs again through
     `queue_catalog_query` with that tab's id (not `mark_catalog_query`, which acts on the active
     tab), so the removed images leave it also when another tab is active; if the tab was closed,
     only the text is shown. The section's counts are read again (T500 does this for every
     committed batch). The status line (`self.message`) shows
     `removed_from_catalog_text(count)`: "No images were removed from the catalog." / "1 image
     removed from the catalog." / "{count} images removed from the catalog.", with the count from
     the batch's `WriteReport::removed` (0 when every image's mark was cleared meanwhile).
  6. **Texts (`catalog_text.rs`, `shell_text.rs`, `docs/tasks/README.md` rule 13).** The command's
     name in `command_text`; the question, **Remove** and the result in `catalog_text.rs`, each a
     whole sentence from one template, the plural inside the function. Glossary rows for **Remove
     from Catalog…** and **Remove**, naming ADR 0030 K-Q71, K-Q83 and T501.
- **Edge cases (approved with this text):**
  - an image whose file came back but is still Missing in the catalog is removed too; nothing on
    the disk changes, and the next change check stores it again as a new image;
  - an image whose Missing mark the catalog cleared after the tab was loaded is kept
    (`RemoveMissing`, T496), and the result's count says how many were removed;
  - the catalog turned off or failing between the question and the write: nothing is removed, and
    the state or the error is shown;
  - more than 10,000 Missing images: the shown 10,000 are removed; F5 lists the next ones;
  - Missing images on a disk not connected are not shown and not removed, so "Missing ({count})"
    does not reach 0 while that disk is away (K-Q96);
  - Ctrl+Z after a removal undoes the last move, as anywhere, not the removal; the question says
    it cannot be undone.
- **Tests to add:**
  - `catalog_text.rs`: the question for 1 and 3 images; the result for 0, 1 and 3.
  - `shell.rs`: the Catalog menu's new last entry; the right-click entry only for a Missing tab.
  - `main.rs`, through the shell's tests with a temporary catalog and two Missing images:
    - Remove from Catalog… with none marked asks about 2 images; Remove removes both, the tab is
      empty after its reload, the status line says "2 images removed from the catalog.", and the
      section shows "Missing (0)";
    - with one marked in the grid: the question names 1, and only that image is removed;
    - from the preview: only the shown image;
    - Cancel, and Esc: nothing removed;
    - the command is greyed in an All Photos tab and in a folder tab, and while the catalog is off;
    - the catalog turned off while the question is open: Remove writes nothing;
    - no file or folder on the disk changes (the test folder's listing is the same before and
      after);
    - a Missing image whose mark the catalog cleared before Remove is kept, and the result says
      1 image;
    - another tab made active before the batch commits: the Missing tab still reloads, the active
      tab does not; the Missing tab closed before the commit: only the text;
    - the command greyed while the batch waits;
    - a batch that fails: no image removed, the error shown, the command enabled again.
- **Not in this task:** removing images that are not Missing; an undo of the removal; the Offline
  images of K6d.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Blocked | Written from ADR 0030 K-Q71, K-Q83, K-Q96; waits for T500, the owner's approval of the text and the edge cases, the cold read and the chain review (T496–T502) |
| 2026-12-10 | Blocked | Cold read: the command, the Catalog menu and the right-click entries are in `shell.rs` and its name in `shell_text.rs` (both added), with the existing menu tests allowed the new entry; the question an in-app modal like Delete's, in `dialog_open`, with Esc; "marked" defined by the grid's marks and the preview's shown image, "listed" as shown; the batch's `removed` read from T500's committed-batch report (T500 changed to give it); a later write error comes through `poll`; the conditions checked again at Remove; the status line named |
| 2026-12-10 | Blocked | The owner approved the text and the edge cases; waits for T500 |
| 2026-12-10 | Open | T500 is Done |
| 2026-12-10 | Ready for review | Added the Missing tab command, confirmation, numbered removal batch and refresh on commit. Ordinary check all OK: 3954 passed, 138 ignored, 0 failed. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD eeb029f3e98299d5c2c5736b50123a18e64153b4`<br>`Tested state: files 984e2ef3e84eacba27fb7d40c8600a222b04a4d0ffe5335721c2a887fff2ce36`<br>`Tested state at end:`<br>`Tested state: HEAD eeb029f3e98299d5c2c5736b50123a18e64153b4`<br>`Tested state: files 984e2ef3e84eacba27fb7d40c8600a222b04a4d0ffe5335721c2a887fff2ce36`<br>`Tested state: unchanged during the run` |
| 2026-12-10 | Open | Review: sent back; the rest of the diff matches the task (the reviewer's `.\tools\check.ps1` all OK, 3954 passed, 0 failed, 138 ignored, no clippy warnings) and stays as it is. Left: (1) `catalog_text.rs`: the two new tests `remove_missing_question_names_the_count` and `remove_missing_result_names_the_committed_count` stand after the end of `mod tests`; move them into it. (2) `main.rs`, `confirm_remove_missing` (point 4 and the edge case of a cleared mark): when the catalog is `Open` and the question's Missing tab is still the active tab, but the tab shows no image after a reload (every mark cleared meanwhile), Remove writes nothing and `catalog_unavailable_message` leaves the status line empty, since `catalog_state_text(Open)` is `None`. Write the question's kept changes then too, so the result says "No images were removed from the catalog." (the shown-image condition belongs to opening the question, not to Remove); keep the state message for a catalog not `Open` or another active tab. Add a test: both marks cleared while the question is open, Remove gives "No images were removed from the catalog." and both images stay in the catalog. Then `.\tools\check.ps1` and a new log row |
| 2026-12-10 | Ready for review | Moved the two text tests into the test module. Confirmation submits its saved targets when all Missing marks cleared and the active tab is still the origin, and the new regression test checks the zero result and both retained records. Ordinary check all OK: 3955 passed, 138 ignored, 0 failed. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD eeb029f3e98299d5c2c5736b50123a18e64153b4`<br>`Tested state: files 4bb7017d5c3f812c1f004ca8fcdc8bebda5d210a7eb54113cd3468d9f81b2aaa`<br>`Tested state at end:`<br>`Tested state: HEAD eeb029f3e98299d5c2c5736b50123a18e64153b4`<br>`Tested state: files 4bb7017d5c3f812c1f004ca8fcdc8bebda5d210a7eb54113cd3468d9f81b2aaa`<br>`Tested state: unchanged during the run` |
| 2026-12-10 | Done | Second review: both points left by the first review are done (the text tests inside `mod tests`; `confirm_remove_missing` writes the kept changes when the origin Missing tab is active and the catalog `Open`, also with the tab empty, tested by `missing_removal_reports_zero_when_all_marks_were_cleared`). The reviewer's `.\tools\check.ps1` all OK, 3955 passed, 0 failed, 138 ignored, no clippy warnings. No extra code review (§8.3): eight files in one crate. No leftovers. Change log: one line under Added. T502 set Open |
