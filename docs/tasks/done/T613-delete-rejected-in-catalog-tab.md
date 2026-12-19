# T613. ADR 0030 K9: Delete Rejected Images in a catalog tab — Done

- **Why:** ADR 0030 K-Q124 ("apart from where the images come from, a catalog tab and a folder tab
  behave the same") and K-Q153 (owner, 2026-12-18): Image ▸ Delete Rejected Images works in a
  catalog tab, on the tab's images; in All Photos that is the whole archive. The confirmation says
  how many images in how many folders; images on a disk that is not connected are not counted.
  K-Q173 (owner, 2026-12-19): a RAW+JPEG partner not in the tab's list is looked up in the
  catalog. K-Q174 (owner, 2026-12-19): one confirmation, the existing one, also over many images;
  no cap (K-Q172). T612 made the delete scale. Chain: T602 → … → T622 → T613 (this task) → T623.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/deletes.rs`, `crates/rawstride/src/deletes_text.rs`,
  `crates/rawstride/src/tab_files.rs` (only if a helper for the flags is needed; the flags are
  already public through `TabFiles::catalog_entry(index).flags`), `crates/rawstride/src/catalog_query.rs`
  (the partner lookup's request, point 2), `crates/rawstride/src/lib.rs` (exports only),
  `tools/check.ps1` (the skipped list), `docs/test-inventory.md`.
- **Model:** Opus — the delete runs across folders and threads (`DeleteStep`), and the catalog
  tab's model is the one T606–T610 built.
- **Looks like:** the existing Delete Rejected Images confirmation of a folder tab (the delete
  window, `draw_delete_window`, with `delete_confirm_text`); nothing new is drawn. The command is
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
       (`image_partners` in `still_rejected`). `still_rejected` is split: the targets still
       rejected are kept before the lookup, `refuse_unrejected_partners` runs after its answer
       (its doc comment's "not possible after point 3" no longer holds and is corrected). When the
       cache knows a partner (as above) the cache decides; only partners it does not know are
       looked up, in one request to the catalog worker of a **new request kind** in
       `catalog_query.rs`, for example `CatalogRequest::Partners { path, number, keys }` answered
       by `CatalogAnswer::Partners { number, result: DetailsResult }`: queued beside the details
       requests but never replaced by another request (unlike `Details`, which `send` replaces
       for the same tab, so the active tab's own details would take the delete's place), matched
       in `poll_catalog_queries` by a number the delete owns, and never handed to
       `apply_catalog_details`. The keys: the target's stored identity (`catalog_identity_of`) for
       volume and folder, with the partner's file name as the worker gives it; `hit_details`
       matches the name exactly, so a name differing in case is not found (refused, which is
       safe); a partner is rejected when `stars == Some(-1)`. `hit_details` reads every value of
       each key, so a lookup of thousands of partners is one slow request; that cost is accepted.
     - **The wait** is a new `DeleteStep` variant, for example `DeleteStep::LookingUp { prepared,
       number }`, so `busy()` holds the switch and a second Delete or Delete Rejected gets
       `delete_running_text` as today; `follow_deletes`' match and its repaint condition include
       it. Like `Preparing` it has no window and so no Cancel. When its answer comes:
       `delete_tab_active()` false → `delete_idle()`, nothing shown, as `delete_prepared` does;
       otherwise the plan as today. When the catalog is not `Open` when the prepare answers,
       nothing is sent and every partner to look up counts as not rejected; an error answer, or a
       partner the catalog does not have, counts the same, and the image is refused as today
       (B-Q16).
     - **While `Running`**, the result of the reject check is recorded per path (each target and
       each partner, looked-up partners included, keyed by `same_path_key` so `partners_of` finds
       it) when `Confirming` begins. While `Running` a path is rejected by the cache when the
       cache knows it or a write is pending for it, otherwise by that recorded result: the cache
       can forget a path no longer shown once the tab holds more than `CATALOG_DETAILS_LIMIT`
       details (`trim_active_catalog_details`, `trim_details`), and no tab is read in
       each frame (All Photos can hold 500,000 hits).
  3. **The targets** in a catalog tab are the tab's hits as the query lists them (`tab.files`,
     not `visible`: an image rejected just now under a filter that hides it is still a target;
     its search and filter run in SQL, K-Q55), exports hidden under their original left out as
     today. Images on a disk that is not connected (`tab.files.is_offline_at(index)`) and Missing
     images (`catalog_entry(index).flags.missing()`, or marked Missing during the session,
     `search.missing`) are left out and not counted (K-Q153 for the disk not connected; Missing
     and that no text says how many are the reviewer's reading, as other catalog commands do).
     In a Missing tab the command therefore always gives `no_rejected_in_tab_text`. An unreadable
     hit is a target when the reject check says rejected, as any other hit. "The ratings are not
     read yet" does not apply to a catalog tab. `delete_folder` stays `None` for a catalog tab
     (`delete_rejected` sets it from `tab.folder` today), or `delete_tab_active` fails. The
     targets are fixed, as paths, when the command is chosen (`DeleteStep::Preparing`; catalog
     answers are held from then on, `catalog_answer_held`): a follow answer (T609) or an image added later does not add to them. A file gone from disk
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
- **Tests to add:**
  - in `deletes_text.rs`: every case of `delete_rejected_confirm_text` (1 image in 1 folder, 1 image
    with several files, several images in 1 folder, several images in several folders),
    and `no_rejected_in_tab_text`;
  - in `main.rs`, `mod catalog_window`, beside the existing test
    `delete_rejected_menu_does_not_open_a_catalog_confirmation` in
    `catalog_window::connected::search`. Its `SearchWindow` holds three real images
    (`sample-alder.jpg` and `cedar.jpg` in `Photos`, `sample-birch.jpg` in `Photos\Other\Photos`
    with `with_folders(_, true)`); the prepare needs the files on disk. The tests add the
    records and files they need with `write_changes` and `stamp_file`, as the existing tests do:
    - **counts:** a tab with rejected and other images in both folders, one rejected image
      offline and one Missing. Offline: `add_offline_image` marks `paths[2]` Missing in the
      catalog and adds an offline copy rated 5, so a further `write_changes` sets that copy to
      -1. Missing in a tab that is not the Missing tab: a listed file deleted from disk and
      marked Missing with `SearchWindow::delete_and_mark`. Delete Rejected Images through
      the menu bar opens the confirmation with the right counts and folder count, the offline and
      Missing images not counted;
    - **the reject check:** one target the cache does not know (forgotten with
      `forget_catalog_details`, or chosen before its details arrive) is counted by its flag; a
      rejection written in the tab just before is counted, and an image un-rejected in the cache
      while its catalog flag still says rejected is not. These two write XMP, so they use
      `SearchWindow::with_writes` (it needs ExifTool and skips without it, as the existing write
      tests do) and wait until the write is done (`!metadata.write_pending(path)`, with
      `current_rating` as expected) before the command is chosen: `current_rating` changes at
      once and proves nothing, and a write that fails is rolled back;
    - a tab with no rejected image, and a Missing tab, show `no_rejected_in_tab_text`; the tab's
      query not yet answered gives `catalog_command_dropped_text`; the item is greyed while the
      catalog is not open; the same from the Map view;
    - **the follow:** a follow answer adding a rejected image while the confirmation is open
      does not change `plan.images` (`send_catalog_follow` needs `follow_due`, which
      `write_changes` sets, `catalog_follow_interval` at zero, and a search with a condition, as
      `open_hits` makes);
    - **partners (K-Q173):** an `.ARW` beside a JPEG, both on disk and both in the catalog (the
      ARW upserted with `stamp_file` and `write_changes`, rated -1; this differs from
      `deleting_a_catalog_hit_recycles_its_raw_and_jpeg`, whose ARW is on disk only), and a
      search that finds only the ARW (a File Type condition; "alder" finds both). The cache
      must not know the JPEG (the fixture opens a folder tab on `Photos` first). Its JPEG
      rejected in the catalog puts the ARW in the plan with the JPEG as its partner; its JPEG not
      rejected refuses the ARW (`partner_not_rejected_text`).
    Rename or replace `delete_rejected_menu_does_not_open_a_catalog_confirmation` (it now passes
    only because the item is greyed; K-Q153 changes what it asserted) and say so in the report.
  - **No test without `#[ignore]` clicks Delete** in a confirmation that would start the delete:
    that puts files in the real Recycle Bin (ADR 0018 B-Q15). They check `DeleteStep::Confirming`
    (`plan.images`, the files, the folder count), then Cancel and wait for `Idle`. The waits name
    what they wait for and the state they saw (`docs/TESTING.md` §4.8): `DeleteStep::Confirming`
    (the metadata worker's prepare answer, and the catalog worker's partner answer when there is
    one); for the rejection written just before, the write done (`!metadata.write_pending(path)`)
    before the command is chosen; for the follow
    answer, `catalog_follow_deferred` holding the tab's answer (held while the delete is not
    `Idle`, `catalog_answer_held`), then after Cancel the follow merged.
  - an `#[ignore]` test, run by hand in the review (ADR 0018 B-Q15, as
    `deleting_a_catalog_hit_recycles_its_raw_and_jpeg`), that a confirmed Delete Rejected in a
    catalog tab puts the rejected RAW and JPEG in the Recycle Bin and they leave the tab, the ARW
    catalogued and rejected as in the partner tests (with an ARW on disk only it is a partner the
    catalog lacks, so the image is refused and nothing is recycled): `Confirming`, Delete,
    `Idle`, then `window.finish()` before checking the tab;
    `$skippedIgnoredTests` gets its name.
- **Not in this task:** the Recycle Bin's capacity for the whole delete and the measurement on
  20,000 images (T623, K-Q175); a cap on the number of images or a second confirmation (K-Q172,
  K-Q174: none); Delete Rejected over a disk that is not connected; a progress display (none
  exists today).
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
| 2026-12-19 | Blocked | Cold read 2 (one fresh agent); the reviewer read the code behind A, B, F and the fixtures, and checked every name added. Several findings were errors in the reviewer's own text of the row above (B: "Cancel and the catalog's closing end it as `Preparing` does", while `Preparing` has no window; the RAW+JPEG fixture, whose ARW is on disk only). Corrected: Files (`tab_files.rs` for the flags, not `tabs.rs`); point 2 (a new request kind `Partners`, since `send` replaces a waiting `Details` of the same tab; `still_rejected` split; the cache decides for a partner it knows; the keys from `catalog_identity_of`, exact file names, the lookup's cost; a new `DeleteStep` variant for the wait, no Cancel, the tab or catalog gone; the check's result recorded per path when `Confirming` begins, used while `Running` when the cache has forgotten a path); point 3 (Missing and offline defined; a Missing tab; unreadable hits; `delete_folder` `None`); point 7 (a field, not a variant; own `push_id`s against a double click or held Enter; Escape and Enter; the second window shows only its text; a pair is one image; `MANY_DELETE_LIMIT` and `needs_second_confirmation`, only for Delete Rejected). Tests: the fixture's three images and how offline and Missing are made; the reject check with `with_writes` waiting for `write_pending`; the flag path; the partner pair with the ARW catalogued and a File Type search; point 7 in both tab kinds with paths not on disk; the `#[ignore]` test's ARW catalogued. ADR 0030 K-Q172: the 20,000 measurement is T623's |
| 2026-12-19 | Blocked | Owner, 2026-12-19, recorded in ADR 0030 K-Q174: the limit counts images as the confirmation does (a RAW+JPEG pair is one image; `plan_delete` leaves the second file of a kept group out of `plan.images`, read by the reviewer). After the owner pointed out that the row above wrote in findings not read against the code, the reviewer read the rest: C (`still_rejected` keeps the worker's path for a partner outside the list), D (`trim_details` forgets only over `CATALOG_DETAILS_LIMIT`, `written` kept; `forget_catalog_details` empties `images`, so `rating_known` is false after it), E (Missing listed only in the Missing scope, `eligible` in the query), I (`DETAILS_BY_PATH` matches `file_name` exactly, no `NOCASE`; one value read per key), `catalog_identity_of` (volume and stored folder of a listed path), `follow_due` (`write_changes` → `finish` → `poll_catalog` → `catalog_images_changed` → `follow_changed` when a record is upserted), the delete window's keys (Enter clicks Delete only while `delete_button` has the focus). Corrected: Missing made with `SearchWindow::delete_and_mark` (the example cited before marked an offline path); D's trim limit named; point 7's double click: an own `push_id` does not stop a button in the same place from taking the second click (egui counts press and release on the widget under the pointer), so the second confirmation puts Cancel where Delete stood. Waits for the owner on that layout |
| 2026-12-19 | Open | Owner, 2026-12-19, recorded in ADR 0030 K-Q174 (and K-Q172's note): one confirmation, the existing one, no second one; the second one approved earlier the same day came from the reviewer's proposal, which did not say that the existing confirmation already asks before anything is moved (`delete_rejected` → `Preparing` → `Confirming`; only its Delete starts `Running`, `draw_delete_window`). Point 7, its tests and its text removed; Why, Looks like and Not in this task follow; T623's line too. Every finding of both cold reads is now read against the code (rows above); Open |
| 2026-12-19 | Ready for review | Delete Rejected Images in catalog tabs, including Map, counts eligible hits across folders and checks unlisted partners through the catalog worker. Replaced `delete_rejected_menu_does_not_open_a_catalog_confirmation` for K-Q153. Ordinary check all OK (4860 passed, 152 ignored). The real Recycle Bin test is for manual review (B-Q15).<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 0fca745d94a5d0c845732cbc897fc378eda61b31<br>Tested state: files da3142f84b1974f6721ba3faea5494a49de09458d440fd9c9f804c6fdf8f4b10<br>Tested state at end:<br>Tested state: HEAD 0fca745d94a5d0c845732cbc897fc378eda61b31<br>Tested state: files da3142f84b1974f6721ba3faea5494a49de09458d440fd9c9f804c6fdf8f4b10<br>Tested state: unchanged during the run |
| 2026-12-19 | Open | Review: the reviewer's `.\tools\check.ps1` all OK (4860 passed, 152 ignored, no warnings), same tested state as the row above; points 1–6 and the ordinary tests read against the text, nothing to change there. Sent back for one thing: the `#[ignore]` test `deleting_rejected_catalog_images_recycles_the_raw_and_jpeg`, run by hand (`cargo test --workspace -- --ignored <name>`), fails in `window.finish()`: "sample-alder.ARW could not be moved to the Recycle Bin: the write journal could not be opened". `SearchWindow::rejected_raw` builds on `with_folders(name, true)`, which opens no journal; a delete needs one (`deleting_a_catalog_hit_recycles_its_raw_and_jpeg` uses `with_writes`). Left: that test on a fixture with a journal (for example `rejected_raw` taking the fixture, the ignored test using `with_writes(name, false)`), run by hand before reporting, its result in the log row. Noted, not to change: `delete_rejected_uses_completed_writes_over_the_catalog_flag` reads the tab's flag right after the write is done, before a follow could merge (holds since the follow needs later frames; the outcome is the same either way); `LookingUp` has no way out if the catalog worker's thread dies (it answers even on errors) |
| 2026-12-19 | Ready for review | The ignored test now opens a write journal with `SearchWindow::with_writes`. The two ordinary partner tests still use `with_folders`. Manual run of `cargo test --workspace -- --ignored deleting_rejected_catalog_images_recycles_the_raw_and_jpeg --nocapture` passed (1 passed, 0 failed). Both files left the disk, the tab was empty after `window.finish()` and the Recycle Bin count increased by at least two. Ordinary check all OK (4860 passed, 152 ignored).<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 0fca745d94a5d0c845732cbc897fc378eda61b31<br>Tested state: files 7ab1f496f9f634e460f05ec6c8ebce866feaee3326fa473140e768fcbb47b548<br>Tested state at end:<br>Tested state: HEAD 0fca745d94a5d0c845732cbc897fc378eda61b31<br>Tested state: files 7ab1f496f9f634e460f05ec6c8ebce866feaee3326fa473140e768fcbb47b548<br>Tested state: unchanged during the run |
| 2026-12-19 | Done | Review 2: the only change since the review above is the fixture (`open_rejected_raw`; the ignored test on `with_writes(name, false)`, the two partner tests on `with_folders(name, true)`). The reviewer's `.\tools\check.ps1` all OK (4860 passed, 152 ignored, no warnings; tested state `files 7ab1f496…`, unchanged during the run). The `#[ignore]` test `deleting_rejected_catalog_images_recycles_the_raw_and_jpeg` run by hand (owner's yes): 1 passed, not skipped. Owner decisions K-Q173 and K-Q174 are in ADR 0030. Leftovers: none; the two items noted in the review above are theoretical and stay in this log. CHANGELOG: one line under Changed. T623 waits for its own cold read |
