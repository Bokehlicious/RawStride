# T623. ADR 0030 K9: the Recycle Bin's capacity checked for the whole delete — Done

- **Why:** ADR 0030 K-Q160 (owner, 2026-12-19): Delete Rejected Images in All Photos (T613) can
  delete the whole archive's rejects at once. Today the Recycle Bin's capacity is checked only per
  image's group, so when the delete is larger than the bin, Windows empties its oldest items for
  good, also images from earlier in the same delete (`known-limits.md`, "A very large delete can
  push older items out of the Recycle Bin for good"). K-Q161: the delete is measured on 20,000
  images. After this task the owner hand-checks K9 against ADR 0030 §5.8's walkthrough. Chain:
  T602 → … → T613 → T623 (this task, the last of K9).
- **Crates:** `rawstride`, `rawstride-metadata`. **Files:**
  `crates/rawstride-metadata/src/recycle.rs` (the group's drive and capacity from `inspect_group`;
  the comparison, beside `check_group`), `crates/rawstride-metadata/src/worker.rs` (`DeleteGroup`,
  `DeleteFiles::inspect`, `DiskDeleteFiles`, `prepare_delete`, the test fakes that build a
  `DeleteGroup`), `crates/rawstride-metadata/src/lib.rs` (exports only),
  `crates/rawstride/src/main.rs`, `crates/rawstride/src/deletes.rs`,
  `crates/rawstride/src/deletes_text.rs`, `crates/rawstride/src/metadata.rs` (only the tests'
  `DeleteGroup` literals), `crates/rawstride/src/lib.rs` (the `pub use` lists only),
  `tools/check.ps1` (the skipped list), `docs/test-inventory.md`.
- **Model:** Opus — two crates; each group's drive goes from the metadata worker's prepare answer
  to the shell's `confirm_delete`.
- **Looks like:** the status line, as when every image of a delete is refused (`confirm_delete`);
  nothing new is drawn. No new command, menu item, key or `DeleteStep`: Delete to Recycle Bin and
  Delete Rejected Images reach it as today (contact sheet, Map view, and Delete in the preview).
- **What:** (find functions by name; line numbers move)
  1. **K-Q160:** in `confirm_delete`, after `plan_delete` and when `plan.images` is not empty,
     before `DeleteStep::Confirming`, the delete's total size on each drive is compared with that
     drive's Recycle Bin capacity. It holds for Delete and Delete Rejected Images, in a folder tab
     and a catalog tab alike: all of them reach `confirm_delete` (through `delete_prepared`, a
     catalog tab's Delete Rejected through `confirm_catalog_rejects`), after the images that are
     not deleted are left out, so the check runs here and not in the worker's `prepare_delete`.
     - **The drive:** `imp::inspect` already has it from `drive_of` (the folder resolved, a
       junction or link followed) with the capacity, but returns only the total. `inspect_group`
       returns the group's drive (its volume root, as `volume_root` gives it) and capacity with the
       total, and `DeleteGroup` gains both fields; never the path's drive letter. Everything that
       builds a `DeleteGroup` follows (`DeleteFiles::inspect`, `DiskDeleteFiles`, the fakes in
       `worker.rs`, the tests in `metadata.rs`, `main.rs` and `deletes.rs`).
     - **The totals:** `plan_delete` gives `DeletePlan` the total bytes per drive of the kept `Ok`
       groups only (refused groups and left-out answers not counted), with each drive's capacity.
       The comparison is a pure function in `recycle.rs` beside `check_group`, taking the totals
       and capacities and giving the first drive over, in plan order.
     - **Equal fits**, as the per-group check (`imp::inspect` refuses only `total > capacity`).
       **What the bin already holds is not counted** (owner, 2026-12-19, ADR 0030 K-Q175).
  2. **When it is over** (K-Q175): nothing is moved and no confirmation opens; the status line
     (`self.message`) gets the new text, then `delete_idle()`, as `confirm_delete` does when every
     image is refused. A new function in `deletes_text.rs`, for example
     `delete_too_large_text(bytes, capacity, drive)`, one template, the sizes with `format_bytes`
     as `delete_confirm_text`; it names the drive (owner, K-Q175), the delete's size on it and
     the bin's capacity, and suggests deleting fewer images at a time, for example "The delete is
     412 GB on D:, but its Recycle Bin holds 120 GB. Nothing was moved. Delete fewer images at a
     time, for example a folder at a time." When several drives are over, the first in plan order
     is named; images refused for other reasons are not named then.
     - Already covered by today's code, not changed: the tab or catalog gone before the check
       (`delete_tab_active` in `delete_prepared` and `delete_partner_answer`); a second delete
       (`delete.busy()`); the bin's settings changing between the confirmation and `Running`
       (`check_group` per group in the running delete stays the guard).
  3. At Done the reviewer removes the `known-limits.md` item named under **Why** and adds one
     (owner, K-Q175): the sum counts the files' sizes, while the bin also counts their space on
     disk and its own small file per item, so a delete just under the capacity can still push
     older items out.
- **Tests to add:**
  - in `recycle.rs`: the comparison with given totals and capacities, not read from the real bin:
    under, equal (fits), over, and two drives with the second over (that drive given);
  - in `deletes.rs`: `plan_delete`'s totals per drive from the kept `Ok` groups only, a refused
    group and a group on a second drive included;
  - in `deletes_text.rs`: the new text;
  - in `main.rs`: **over**, in a folder tab and a catalog tab: made-up `PreparedDelete` answers
    whose `DeleteGroup` capacity is smaller than its bytes, handed to the delete as the existing
    `still_rejected` test hands them (no worker waited for; the real bin's capacity cannot be
    exceeded with test files, and its settings are not changed): `DeleteStep::Idle`, the message,
    the files still on disk. **Under**, through the menu bar on real files: Image ▸ Delete to
    Recycle Bin, a wait that names `DeleteStep::Confirming` (the worker's prepare answer) and the
    state it saw (`docs/TESTING.md` §4.8), then Cancel and `Idle`; it never presses Delete
    (ADR 0018 B-Q15);
  - an `#[ignore]` test `timing_of_a_delete_of_20000_images_in_2000_folders` in `main.rs` that
    calls T616's timing function (`measure_catalog_delete`) with 10 found in each of 2,000 folders
    and the stand-in (K-Q161), its name in `$skippedIgnoredTests`. Its fixture makes 50 images
    (RAW, JPEG and XMP) in each folder, 300,000 files in all; it measures a Delete of search hits,
    which takes the same path as Delete Rejected Images from `confirm_delete` on.
- **Not in this task:** a cap on the number of images or a second confirmation (K-Q172,
  K-Q174: none).
- **Rules:** `docs/tasks/README.md` (rule 13 for any text). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own. Then, as K9's last step: the reviewer reruns T608's measurements (tab, map),
  T609's merge measurement and T616's delete measurement on the finished chain, also on 20,000
  images (K-Q161), runs `latency.ps1` with the owner (T608 point 4), and the owner hand-checks K9
  against ADR 0030 §5.8's walkthrough.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Split from T613 (owner, 2026-12-19): T613's old point 6 (K-Q160), the measurement on 20,000 images (K-Q161) and K9's closing measurements and hand check. Checked against the code by the reviewer: the per-group check is `check_group` in `rawstride-metadata/src/recycle.rs`, the timing function `measure_catalog_delete` in `main.rs`. Waits for T613, the owner's decision on point 2 and its own cold read |
| 2026-12-19 | Blocked | Owner, 2026-12-19, recorded in ADR 0030 K-Q175 (raised at T613's cold read): point 2 written in; the "Not in this task" line now names K-Q172 and K-Q174 (K-Q154 does not cover deletes). Waits for T613 and its own cold read |
| 2026-12-19 | Blocked | Owner, 2026-12-19, ADR 0030 K-Q174: one confirmation, no second one; the "Not in this task" line follows. Waits for T613 and its own cold read |
| 2026-12-19 | Blocked | T613 done; waits for its own cold read |
| 2026-12-19 | Open | Cold read (one fresh agent); the reviewer read the findings against the code: `DeleteGroup` holds only `files` and `bytes` while `imp::inspect` has the drive and capacity from `drive_of` (so `worker.rs`, `metadata.rs`'s tests and both `lib.rs` exports added to Files); `confirm_delete` is where Delete and Delete Rejected meet after the left-out images, its all-refused case ends on the status line and `delete_idle()`; `imp::inspect` refuses only `total > capacity`; `SHQueryRecycleBinW` is available (`Win32_UI_Shell`); tests build `PreparedDelete` answers by hand (`still_rejected`'s test), so the over test needs no hook in the code (simpler than the agent's function field); `DELETE_MEASUREMENT_IMAGES_PER_FOLDER` is 50. Owner, 2026-12-19, recorded in ADR 0030 K-Q175: the bin's contents not counted, equal fits, the text names the drive, the size counted against the bin's own accounting a known limit. Written in: Files, Model, Looks like (new), points 1–3, the tests (`deletes.rs` and `deletes_text.rs` added; over and under in `main.rs`; the timing fixture's size). Open |
| 2026-12-19 | Ready for review | T623 checks kept groups by resolved volume root before confirmation. Equal fits. Folder and catalog refusal, status text and Cancel through the Image menu covered. Added the ignored 20,000-image stand-in timing for review. Ordinary check all OK (4865 passed, 153 ignored). `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD afac77967bff09f784539d6ec372841d2d6e278e`<br>`Tested state: files 41e19bb748074c29517aac3afdc500b906da8909343881aad5a3b0d546f52621`<br>`Tested state at end:`<br>`Tested state: HEAD afac77967bff09f784539d6ec372841d2d6e278e`<br>`Tested state: files 41e19bb748074c29517aac3afdc500b906da8909343881aad5a3b0d546f52621`<br>`Tested state: unchanged during the run` |
| 2026-12-19 | Review | The reviewer's `.\tools\check.ps1`: all OK, 4865 passed, 153 ignored, no clippy warnings; `Tested state` the same as the agent's run (HEAD `afac779`, files `41e19bb7…`). The diff stays within Files; `docs/tasks/` only status and log. Extra code review (§8.3: two crates, 11 files; one fresh agent, the owner's yes): no bugs. Noted, not changed: the under test shows no false refusal but does not look at the plan's drive; the over test uses plain Delete (Delete Rejected reaches the same `confirm_delete`); two doc-comment lines over 100 columns (`drive_of`, `DeleteGroup`); a file in two kept groups is counted twice, as in `plan.bytes` (only over-counts); one volume reached as a drive letter and as a mounted folder would count as two drives (theoretical) |
| 2026-12-19 | Done | Reviewed and committed. `known-limits.md`, "Delete to the Recycle Bin": the old item replaced by "A delete just under the Recycle Bin's size can still push older items out of it" (point 3, K-Q175). `CHANGELOG.md`: a line under Changed. K-Q160 and K-Q175 already in ADR 0030. The review's notes are theoretical or style and stay here. K9's row in `plans/adr-0018-0025-steps.md`: awaiting the closing measurements and the owner's hand check; T617 (K9b) waits for it |
| 2026-12-20 | Done | K9's closing measurements (owner, 2026-12-19), by the reviewer on the finished chain: HEAD `b4a6fa9`, no changes (`Tested state` the same at start and end), the machine of T608 and T616, `cargo test --workspace --release -- --ignored --nocapture --test-threads=1 <name>`, medians of 5 runs, earlier figure in brackets. **Tab** (`catalog_tab_with_500000_hits`): query to the open tab 1.013 s (1.099 s, limit 2 s); memory 53.1 MB (52.6), every image marked 61.1 MB (60.7), the marked images' paths built 103.3 MB (103.0, accepted over 100 MB). **Map** (`timing_of_the_map_view_with_500000_positions`): opening 876.7 ms (905.4 ms, limit 1 s); idle frame 327–339 ms, pan frames 329–335 ms and at zoom 10 242–248 ms, as before (T617, T618). **Merge** (`follow_merge_into_a_tab_of_500000`): 0.096 s (0.100 s, limit 0.200 s), peak 72.0 MB. **Delete, stand-in** (no limit, K-Q172): 10,000 in 1,000 folders, command to confirmation 26.9 s (16.7 s), delete to done 71.3 s (67.8 s), peak 103.7 MiB; 20,000 in 2,000 folders (K-Q161), command to confirmation 54.1 s, delete to done 157.2 s, peak 182.8 MiB, so about twice the 10,000. The confirmation's 10 s more than T616 is not the code: the same 10,000 measurement on T616's commit (`f722eac`, run the same night) gave 27.2 s and 83.8 s, so the difference is the machine's state, not the chain. The Recycle Bin variant (100 images) not run (it puts files in the owner's bin). Left: `latency.ps1` with the owner, then the owner's hand check |
| 2026-12-20 | Done | `latency.ps1` with the owner (T608 point 4, K-Q126, L-Q22): HEAD `1164da4` release built by the owner, the program started with `LOCALAPPDATA` on the made-up 500,000 catalog left by `catalog_tab_with_500000_hits` (`RAWSTRIDE_K9_CATALOG`), window maximized on 1920×1200, region 384,240,1152,720, DXGI; results in the owner's `pm-study\results\latency-k9.csv` and `run-log-k9.txt`. A first series with PGDN in `s6\a1` is void (14 images fit on one page). **Scrolling, DOWN ×10 in the contact sheet from the first image** (the first press of each series changes nothing): folder tab `RAW` (about 90 images, the tenth press at the end) first change median 55.2 ms, settled 250.3 ms, about 11 frames a press; All Photos of 500,000 (offline cells) first change median **161.2 ms** (158.6–179.8), settled 357.6 ms, about 5 frames a press: **slower than a folder tab, K-Q126 not met**; each frame seems to cost about 150 ms (the reviewer's reading, not measured: per-frame work over every image, as T608's log names for `FileList::paths()`'s callers). **Preview, RIGHT ×13 in folder tab `RAW`:** All Photos open in the Map view (450,000 positions) median 5.4 ms; control with All Photos closed 5.3 ms: **the map does not slow a folder tab** (L-Q22) |
| 2026-12-20 | Done | K9's hand check by the owner against ADR 0030 §5.8's walkthrough, 23 points (the three states, each mode's tabs and the switch, the search box, folders from outside and the start, import, the mode at start, Search the Catalog, Show in Folders and Show in Catalog, the catalog not usable, following changes, the map, Ctrl+A, Delete Rejected over the archive with its confirmation, partners and the Recycle Bin's capacity): all approved. Point 17 found no fault but a missing command, opening the image's own folder in Catalog from All Photos or a month: decided as K-Q176, a task at the end of K9b. The scrolling (K-Q126) was not checked again: it is K9b's |
