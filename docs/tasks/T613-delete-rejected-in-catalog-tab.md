# T613. ADR 0030 K9: Delete Rejected Images in a catalog tab — Blocked: waits for T611

- **Why:** ADR 0030 K-Q124 ("apart from where the images come from, a catalog tab and a folder tab
  behave the same") and K-Q153 (owner, 2026-12-18): Image ▸ Delete Rejected Images works in a
  catalog tab, on the tab's images; in All Photos that is the whole archive. The confirmation says
  how many images in how many folders; images on a disk that is not connected are not counted.
  K-Q154: no new cap. T612 made the delete scale. After this task the owner hand-checks K9 against
  ADR 0030 §5.8's walkthrough. Chain: T602 → … → T611 → T613 (this task, the last).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/deletes.rs`, `crates/rawstride/src/deletes_text.rs`,
  `crates/rawstride/src/tabs.rs` (reading the reject flags), `crates/rawstride/src/lib.rs`
  (exports only), `tools/check.ps1` (the skipped list), `docs/test-inventory.md`.
- **Model:** Opus — the delete runs across folders and threads (`DeleteStep`), and the catalog
  tab's model is the one T606–T609 built.
- **Looks like:** the existing Delete Rejected Images confirmation of a folder tab (the delete
  window, `draw_delete_window`, with `delete_confirm_text`); nothing new is drawn. The command is
  in the menu bar's Image menu, as today: reached in the contact sheet and the Map view, not in the
  preview (no menu bar there), as in a folder tab.
- **What:** (find functions by name; line numbers move)
  1. `command_enabled`: `Command::DeleteRejected` is enabled in a catalog tab as in a folder tab
     (today it needs `tab.folder`), while the catalog's state is `CatalogState::Open`; otherwise
     greyed. The `read_error` guard of a folder tab applies.
  2. **One reject check** for a catalog tab, used by every step of the delete (the targets,
     `still_rejected`, the partner check `refuse_unrejected_partners`, and the check in
     `follow_deletes` while `Running`): `MetadataCache`'s shown rating when present (RawStride's
     own writes since the list was read), else the image's `CatalogEntry` reject flag (T606; T609's
     merge keeps it current). A partner not in the tab's list (for example a JPEG the search does
     not find) is checked by its catalog rating through `Reader::hit_details`, fetched with the
     targets.
  3. **The targets** in a catalog tab are the tab's hits, as the query lists them (its search and
     filter run in SQL, K-Q55; unlike a folder tab, whose filter hides none, a catalog tab's list
     is what the tab shows), exports hidden under their original left out as today. Images on a
     disk that is not connected and Missing images are left out and not counted. "The ratings are
     not read yet" does not apply to a catalog tab. The targets are fixed, as paths, when the
     confirmation opens: a follow answer (T609) or an image added later does not add to them, and
     one that left the catalog meanwhile is skipped as a delete skips a file gone today. The delete
     carries its tab's catalog id and reads that tab by id (T610's `catalog_tab_by_id`), also if
     the tab is hidden by the switch; Undo identifies the images by path.
  4. With no rejected image left: a new text `no_rejected_in_tab_text()`, "There are no rejected
     images in this tab.", in `deletes_text.rs` (`no_rejected_text` stays for a folder tab).
  5. The confirmation in a catalog tab names the folders: a new function
     `delete_rejected_confirm_text(images, files, bytes, folders)` in `deletes_text.rs`, one
     template per case as `delete_confirm_text` (singular and plural of images and folders inside
     the function, numbers written as `delete_confirm_text` writes them), for example "Move 1204
     rejected images (2311 files, 41.2 GB) in 37 folders to the Recycle Bin? You can restore them
     from the Recycle Bin in Windows." The folders are the distinct parent folders of the images
     to delete. A folder tab's confirmation is unchanged.
  6. **The Recycle Bin's capacity for the whole delete** (K-Q160): before the confirmation, the
     delete's total size on each drive is checked against that drive's Recycle Bin capacity (today
     only per group, so Windows may empty the oldest items, also from earlier in the same delete,
     for good). What the user is shown when it is over is the owner's to decide before this task
     is Open; asked at its cold read.
  7. The rest is the existing delete as T612 and T615 left it: partners and sidecars, the refusals, the
     failures, the catalog following by K4's after-write hook. The images deleted leave the tab and
     every other catalog tab, as a Delete of marked images in a catalog tab does today.
- **Tests to add:**
  - in `deletes_text.rs`: every case of `delete_rejected_confirm_text` (1 image in 1 folder, 1 image
    with several files, several images in 1 folder, several images in several folders) and
    `no_rejected_in_tab_text`;
  - in `main.rs`, `mod catalog_window`: a catalog tab over two made-up folders with rejected and
    other images, one rejected image offline: Delete Rejected Images through the menu bar opens
    the confirmation with the right counts and folder count (the offline image not counted); a
    rejection written in the tab just before is counted (the cache's rating wins); a tab with no
    rejected image shows `no_rejected_in_tab_text`; a follow answer adding a rejected image while
    the confirmation is open does not change what is deleted; the item is greyed while the catalog is not
    open; the same from the Map view. Rename or replace
    `delete_rejected_menu_does_not_open_a_catalog_confirmation` (K-Q153 changes what it asserted)
    and say so in the report. The waits name what they wait for (`DeleteStep::Confirming`, then
    `Idle`, and `window.finish()` before checking the tab; the failure messages say what was
    waited for, not a fixed text; `docs/TESTING.md` §4.8);
  - an `#[ignore]` test `timing_of_a_delete_of_20000_images_in_2000_folders` in `main.rs` that
    calls T616's timing function with 10 found in each of 2,000 folders and the stand-in
    (K-Q161; possible once T608 has removed the cap),
    its name in `$skippedIgnoredTests`;
  - an `#[ignore]` test, run by hand in the review (ADR 0018 B-Q15, as
    `deleting_a_catalog_hit_recycles_its_raw_and_jpeg`), that a confirmed Delete Rejected in a
    catalog tab puts the rejected RAW and JPEG in the Recycle Bin and they leave the tab;
    `$skippedIgnoredTests` gets its name.
- **Not in this task:** a cap or a second confirmation for large deletes (K-Q154: none); Delete
  Rejected over a disk that is not connected; a progress display (none exists today).
- **Rules:** `docs/tasks/README.md` (rule 13 for the texts). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat`
  shows only the files above and this task's own. Then, as K9's last step: the reviewer reruns
  T608's measurements (tab, map), T609's merge measurement and T616's delete measurement on the
  finished chain, also on 20,000 images (K-Q161), runs `latency.ps1` with the owner (T608 point
  4), and the owner hand-checks K9 against ADR 0030 §5.8's walkthrough.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added as T612 (ADR 0030 K9, K-Q124, K-Q153, K-Q154); waits for T611 |
| 2026-12-18 | Blocked | Cold read: renumbered T613; the delete's scaling moved to a new T612 (one listing per folder, linear lookups, a measurement); one reject check for every step of the delete; a partner outside the list; the targets are the tab's hits; the guards and states named; the command's reach (no preview); digits as today; "the progress" dropped; the Recycle Bin test ignored and run by hand; waits, failure texts and load run; waits for T612 |
| 2026-12-18 | Blocked | Chain review: moved after T611 (T612 now before T608); the targets fixed as paths at the confirmation; the delete reads its tab by catalog id, also hidden; Undo by path; the measurements rerun and `latency.ps1` before the hand check |
| 2026-12-19 | Blocked | From T612's cold read (owner, 2026-12-19, ADR 0030 K-Q160, K-Q161): point 6, the Recycle Bin's capacity checked for the whole delete per drive (what is shown when it is over: the owner's, asked at this task's cold read); T615's delete measurement run also on 20,000 images in 2,000 folders (a new ignored test); "as T612 and T615 left it" |
| 2026-12-19 | Blocked | T615 split (owner, 2026-12-19): the delete's measurement and its timing function are T616's |
