# T613. ADR 0030 K9: Delete Rejected Images in a catalog tab — Blocked: waits for its second cold read

- **Why:** ADR 0030 K-Q124 ("apart from where the images come from, a catalog tab and a folder tab
  behave the same") and K-Q153 (owner, 2026-12-18): Image ▸ Delete Rejected Images works in a
  catalog tab, on the tab's images; in All Photos that is the whole archive. The confirmation says
  how many images in how many folders; images on a disk that is not connected are not counted.
  K-Q173 (owner, 2026-12-19): a RAW+JPEG partner not in the tab's list is looked up in the
  catalog. K-Q174 (owner, 2026-12-19): over 1,000 images a second confirmation follows, in folder
  and catalog tabs alike; otherwise no cap (K-Q172). T612 made the delete scale. Chain: T602 → … →
  T622 → T613 (this task) → T623.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/deletes.rs`, `crates/rawstride/src/deletes_text.rs`,
  `crates/rawstride/src/tabs.rs` (reading the reject flags), `crates/rawstride/src/catalog_query.rs`
  (the partner lookup's request, point 2), `crates/rawstride/src/lib.rs` (exports only),
  `tools/check.ps1` (the skipped list), `docs/test-inventory.md`.
- **Model:** Opus — the delete runs across folders and threads (`DeleteStep`), and the catalog
  tab's model is the one T606–T610 built.
- **Looks like:** the existing Delete Rejected Images confirmation of a folder tab (the delete
  window, `draw_delete_window`, with `delete_confirm_text`); the second confirmation of point 7 is
  the same window with its own text, Cancel focused as `delete_focus_cancel` does. The command is
  in the menu bar's Image menu, as today: reached in the contact sheet and the Map view, not in the
  preview (no menu bar there), as in a folder tab.
- **What:** (find functions by name; line numbers move)
  1. `command_enabled`: `Command::DeleteRejected` is enabled in a catalog tab as in a folder tab
     (today it needs `tab.folder`), while the catalog's state is `CatalogState::Open` and its
     worker runs (`catalog_queries.is_ok()`, as `catalog_command_targets` asks); otherwise greyed.
     `delete_rejected` keeps its `read_error` check (it is there, not in `command_enabled`) and
     skips `ratings_ready` for a catalog tab. While the tab's own query has not answered
     (`search.request != search.answered`) the command does as the other catalog commands:
     `catalog_command_dropped_text`, nothing started.
  2. **One reject check** for a catalog tab, used in every place that today calls
     `current_rating(..).stars == Some(-1)` for the delete: the targets (`delete_rejected`),
     `still_rejected` with `refuse_unrejected_partners`, and the check in `follow_deletes` while
     `Running`. A path counts as rejected by `MetadataCache` when the cache knows its rating
     (`rating_known`, or a rating write pending for it; the cache also holds ratings seeded from
     the catalog's details, `add_catalog_details`); otherwise by the catalog's reject flag
     (`HitFlags` of its `CatalogEntry`, T606; T609's merge keeps it current). `current_rating`
     alone does not do this: it answers "not rejected" for a path it does not hold.
     - **A partner not in the tab's list** (K-Q173; for example the JPEG of a RAW when the search
       finds only RAW files): the partners are known only from the worker's prepare answer
       (`image_partners` in `still_rejected`). After that answer, the partners not in the tab's
       list are looked up in one request to the catalog worker (`Reader::hit_details`, a `HitKey`
       of the target's volume and stored folder with the partner's file name; rejected when
       `stars == Some(-1)`), and the confirmation opens when it answers. Either through
       `CatalogRequest::Details` with its answer routed to the delete (not to a tab:
       `apply_catalog_details` drops an answer whose numbers do not match the tab,
       `details_match`) or through a new request kind in `catalog_query.rs`. A partner the
       catalog does not have, an error, or a catalog no longer `Open` counts as not rejected,
       and the image is refused as today (B-Q16). The delete waits in a step or field of
       `DeleteStep` for this answer; Cancel and the catalog's closing end it as `Preparing` does.
     - **While `Running`**, the reject flags of the targets and their partners are those recorded
       when the confirmation opened (a map by path); only the cache can change the result then,
       so no tab is read in each frame (All Photos can hold 500,000 hits).
  3. **The targets** in a catalog tab are the tab's hits as the query lists them (`tab.files`,
     not `visible`: an image rejected just now under a filter that hides it is still a target;
     its search and filter run in SQL, K-Q55), exports hidden under their original left out as
     today. Images on a disk that is not connected and Missing images are left out and not
     counted; no text says how many (K-Q153). "The ratings are not read yet" does not apply to a
     catalog tab. The targets are fixed, as paths, when the command is chosen
     (`DeleteStep::Preparing`; catalog answers are held from then on, `catalog_answer_held`): a
     follow answer (T609) or an image added later does not add to them. A file gone from disk
     is refused as today (`DeleteRefusal::Missing`). The delete carries its tab's catalog id
     (`delete_catalog_id`); the switch is held while the delete is not `Idle`
     (`library_mode_held`, `delete.busy()`), so the tab cannot be hidden by it. When the delete's
     tab is no longer active or was closed, the prepare's answer is dropped as today
     (`delete_prepared`, `delete_tab_active`); while `Running` the recorded flags of point 2 are
     used, so the tab is not needed.
  4. With no rejected image left: a new text `no_rejected_in_tab_text()`, "There are no rejected
     images in this tab.", in `deletes_text.rs`, shown in both places that show `no_rejected_text`
     today (`delete_rejected` and `delete_prepared`) when the delete's tab is a catalog tab;
     `no_rejected_text` stays for a folder tab. The same text when every rejected image is on a
     disk that is not connected or Missing.
  5. The Delete Rejected confirmation in a catalog tab names the folders: a new function
     `delete_rejected_confirm_text(images, files, bytes, folders)` in `deletes_text.rs`, one
     template per case as `delete_confirm_text` (singular and plural of images and folders inside
     the function, numbers written as `delete_confirm_text` writes them), for example "Move 1204
     rejected images (2311 files, 41.2 GB) in 37 folders to the Recycle Bin? You can restore them
     from the Recycle Bin in Windows." Only when `delete_rejected` is set and the delete's tab is
     a catalog tab; a Delete of marked images and a folder tab's confirmation are unchanged. The
     folders are the distinct parent folders (`same_path_key` of the parent) of the plan's images
     (`plan.images`), not of refused images or partners.
  6. The rest is the existing delete as T612 and T615 left it: partners and sidecars, the refusals,
     the failures, the catalog following by K4's after-write hook, the Recycle Bin's capacity per
     group (the whole delete's is T623's, K-Q175). The images deleted leave the tab and every other
     catalog tab, as a Delete of marked images in a catalog tab does today. A delete has no undo;
     the moves' undo list forgets deleted files by path (`moves.undo.forget_deleted`) as today.
  7. **A second confirmation over 1,000 images** (K-Q174, owner 2026-12-19): when Delete Rejected
     Images, in a folder tab or a catalog tab, would move more than 1,000 images (`plan.images`),
     the first confirmation's Delete does not start the delete but shows a second one in the same
     window: a new function `delete_many_confirm_text(images)` in `deletes_text.rs`, for example
     "You are about to move 4210 images to the Recycle Bin. Are you sure?", with Delete and
     Cancel, Cancel focused (as `delete_focus_cancel`); its Delete starts the delete as the first
     one does today, Cancel ends it as Cancel does today. At or under 1,000, and for a Delete of
     marked images, nothing changes. The limit is one constant named in `deletes.rs`.
- **Tests to add:**
  - in `deletes_text.rs`: every case of `delete_rejected_confirm_text` (1 image in 1 folder, 1 image
    with several files, several images in 1 folder, several images in several folders),
    `no_rejected_in_tab_text` and `delete_many_confirm_text`;
  - in `deletes.rs`: the limit of point 7 (1,000 images: one confirmation; 1,001: two);
  - in `main.rs`, `mod catalog_window` (the existing test
    `delete_rejected_menu_does_not_open_a_catalog_confirmation` is in
    `catalog_window::connected::search`; its fixtures `SearchWindow::with_folders(_, true)` for two
    folders, `add_offline_image` and `open_catalog_with_offline` for an offline image,
    `write_changes`, and `catalog_follow_interval` for the follow are used, not new ones): a
    catalog tab over two made-up folders with rejected and other images, one rejected image
    offline and one Missing: Delete Rejected Images through the menu bar opens the confirmation
    with the right counts and folder count (the offline and Missing images not counted); a
    rejection written in the tab just before is counted (the cache's rating wins over the flag),
    and an image un-rejected in the cache while its catalog flag still says rejected is not; a
    tab with no rejected image shows `no_rejected_in_tab_text`; a follow answer adding a rejected
    image while the confirmation is open does not change `plan.images`; the item is greyed while
    the catalog is not open; the same from the Map view; the tab's query not yet answered gives
    `catalog_command_dropped_text`. Partners (K-Q173), with a RAW and JPEG pair as
    `deleting_a_catalog_hit_recycles_its_raw_and_jpeg` makes one and a search that finds only the
    RAW: its JPEG rejected in the catalog puts the RAW in the plan with the JPEG as its partner;
    its JPEG not rejected refuses the RAW (`partner_not_rejected_text`). Point 7: a plan of 1,001
    images (set as `DeleteStep::Confirming` by the test, no files needed) whose Delete shows the
    second confirmation without starting the delete, and its Cancel goes to `Idle`. Rename or
    replace `delete_rejected_menu_does_not_open_a_catalog_confirmation` (K-Q153 changes what it
    asserted) and say so in the report.
  - **No test without `#[ignore]` clicks Delete** in a confirmation that would start the delete:
    that puts files in the real Recycle Bin (ADR 0018 B-Q15). They check `DeleteStep::Confirming`
    (`plan.images`, the files, the folder count), then Cancel and wait for `Idle`. The waits name
    what they wait for and the state they saw (`docs/TESTING.md` §4.8): `DeleteStep::Confirming`
    (the metadata worker's prepare answer, and the catalog worker's partner answer when there is
    one); for the rejection written just before, the cache showing it
    (`current_rating(path).stars == Some(-1)`) before the command is chosen; for the follow
    answer, `catalog_follow_deferred` holding the tab's answer (held while the delete is not
    `Idle`, `catalog_answer_held`), then after Cancel the follow merged.
  - an `#[ignore]` test, run by hand in the review (ADR 0018 B-Q15, as
    `deleting_a_catalog_hit_recycles_its_raw_and_jpeg`), that a confirmed Delete Rejected in a
    catalog tab puts the rejected RAW and JPEG in the Recycle Bin and they leave the tab:
    `Confirming`, Delete, `Idle`, then `window.finish()` before checking the tab;
    `$skippedIgnoredTests` gets its name.
- **Not in this task:** the Recycle Bin's capacity for the whole delete and the measurement on
  20,000 images (T623, K-Q175); a cap on the number of images (K-Q172: none; K-Q174 adds only the
  second confirmation); Delete Rejected over a disk that is not connected; a progress display
  (none exists today).
- **Rules:** `docs/tasks/README.md` (rule 13 for the texts). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added as T612 (ADR 0030 K9, K-Q124, K-Q153, K-Q154); waits for T611 |
| 2026-12-18 | Blocked | Cold read: renumbered T613; the delete's scaling moved to a new T612 (one listing per folder, linear lookups, a measurement); one reject check for every step of the delete; a partner outside the list; the targets are the tab's hits; the guards and states named; the command's reach (no preview); digits as today; "the progress" dropped; the Recycle Bin test ignored and run by hand; waits, failure texts and load run; waits for T612 |
| 2026-12-18 | Blocked | Chain review: moved after T611 (T612 now before T608); the targets fixed as paths at the confirmation; the delete reads its tab by catalog id, also hidden; Undo by path; the measurements rerun and `latency.ps1` before the hand check |
| 2026-12-19 | Blocked | From T612's cold read (owner, 2026-12-19, ADR 0030 K-Q160, K-Q161): point 6, the Recycle Bin's capacity checked for the whole delete per drive (what is shown when it is over: the owner's, asked at this task's cold read); T615's delete measurement run also on 20,000 images in 2,000 folders (a new ignored test); "as T612 and T615 left it" |
| 2026-12-19 | Blocked | T615 split (owner, 2026-12-19): the delete's measurement and its timing function are T616's |
| 2026-12-19 | Blocked | Split (owner, 2026-12-19, after T609 took over an hour with five review points): the Recycle Bin's capacity for the whole delete (old point 6, K-Q160), the measurement on 20,000 images (K-Q161) and K9's closing measurements and hand check to T623. The notes above stand for its points; waits for T622 and its own cold read |
| 2026-12-19 | Blocked | T622 done; waits for its own cold read |
| 2026-12-19 | Blocked | Cold read (one fresh agent); the reviewer read the code behind findings 1, 3, 4, 6 and 14 and checked every name now in the text. Owner, 2026-12-19, recorded in ADR 0030: K-Q173 (a partner not in the list is looked up in the catalog; not found or failed counts as not rejected), K-Q174 (over 1,000 images a second confirmation, folder and catalog tabs; replaces K-Q172's "no warning" there), K-Q175 (T623's point 2). Written in: point 1 (`catalog_queries.is_ok()`, `read_error` in `delete_rejected`, `ratings_ready` skipped, a query not answered gives `catalog_command_dropped_text`); point 2 (the reject check through `rating_known`/pending, else `HitFlags`, since `current_rating` answers "not rejected" for an unknown path; the partner lookup after the prepare's answer, `catalog_query.rs` added to Files; the flags recorded when the confirmation opens, so `Running` reads no tab); point 3 (`tab.files`, not `visible`; targets fixed at `Preparing`; "hidden by the switch" removed, the switch is held while `delete.busy()`; the clause on images that left the catalog replaced by `DeleteRefusal::Missing`); point 4 (both places of `no_rejected_text`); point 5 (only Delete Rejected, folders of `plan.images`); point 6 (no undo; `forget_deleted`); point 7 new (K-Q174). Tests: no test without `#[ignore]` clicks Delete (B-Q15); the partner cases, Missing, un-rejected in the cache, the query not answered, point 7; the existing fixtures named; each wait named. Why: K-Q154 replaced (it covers Ctrl+A and Apply to All Marked). Waits for a second cold read, since the text changed this much |
