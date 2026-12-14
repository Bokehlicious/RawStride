# T564. ADR 0030 K8a: the index counts the editor links and reads the exports' preserved names — Done

- **Why:** ADR 0030 K-Q134, K-Q138, K-Q139 (§5.9). T562 gave the catalog its links and the
  export's `xmpMM:PreservedFileName`; T563 the plain functions that count the links from a
  listing. This task puts them into the index: every change check of a catalog folder, and the
  watcher's check of one open folder (K-Q48), counts the links of every listed image against
  the editor profiles and writes those that differ; the value is read with each image's other
  metadata; an export read before schema 6 is read again once; and a catalog folder checked
  whole stores the profiles it was counted with. No edit file is opened (ADR 0029 §2.2) and no
  image is read again for a link alone (K-Q139), except an export whose value was never read
  (indexed before schema 6), once. Nothing is shown yet (K8b; T565 the page
  Catalog's line). The chain: T562 → T563 → T564 → T565.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:**
  `crates/rawstride-metadata/src/catalog_values.rs`,
  `crates/rawstride-metadata/tests/catalog_values.rs`, `crates/rawstride/src/catalog_index.rs`,
  `crates/rawstride/src/main.rs`, `crates/rawstride/src/catalog_scan.rs` and
  `crates/rawstride/src/editor_files.rs` (point 7 only), `docs/test-inventory.md`.
- **Model:** Opus — two crates; the index's disk threads, deferred marks and quiet reads.
- **What:** (find functions by name; line numbers move)
  1. **The value (`catalog_values.rs`).** `CatalogValues` gets `preserved_name: Option<String>`,
     taken in `from_read` from `folder.preserved_names` (already read by `read_folder_values`
     in the same ExifTool call, ADR 0029 §2.3.2), as `xmp_capture_time` is.
  2. **The value written (`catalog_index.rs`).** For every image read (`image_record`'s
     `values` is `Some`), the value travels with its record: `RecordBatch` (the tuple
     `send_records` sends, and its destructuring in `send`) gets a field for it, as
     `ImageRecord` itself is not changed (T562). Where `CatalogIndex::poll` turns a record into
     `Change::Upsert` after K-Q37's stamp comparison (`local_stamp == stamp`), a
     `Change::SetPreservedName` (T562) follows right after it, inside the same `if`: the
     value, or `""` when it has none. So a record dropped there drops its value too. An image
     that could not be read gets none, so its column stays NULL (T562's upsert clears it, and
     `unread_preserved` leaves unreadable images out). Own writes and imports go the same way.
  3. **The profiles in the index.** `CatalogIndex::set_profiles(&mut self, programs:
     Vec<ExternalProgram>)` keeps the programs in a `CatalogIndex` field
     `Arc<Mutex<Vec<ExternalProgram>>>`, which `Run::new` passes on to `Shared` as it does
     `yielding` (a run is made lazily, so `set_profiles` may come before any run). Each plan
     clones the set when it starts, so one plan uses one set. `main.rs` calls it after `CatalogIndex::new` with `settings.external_programs`, and on
     Save in the Settings window beside `folder_watcher.set_suffixes(...)`. A check that is
     running keeps the set it started with.
  4. **The plan (`plan` in `catalog_index.rs`), for `Work::Root` and `Work::Folder`.** When
     `profiles_active` (T563) is true, list with names (`list_root(…, true)`,
     `list_folder(…, true)`). For a `Work::Folder`, read the profiles' subfolders with
     `read_pattern_subfolders` (T563). Keep the one `Reader` that `plan` opens for the stamps
     open for the stored links (`Reader::links` or `Reader::folder_links`, T562) and the unread
     values. Then:
     - `listing_links` (T563) gives the counted links and the images to leave as stored;
       `link_changes` (T563) the changes; each becomes a `Mark::Links { folder, file_name, links
       }`, after the Missing and Found marks.
     - `catalog_scan::plan` gets as `reread` the `export_targets` (T563) of the counted links
       that are also in `unread_preserved` or `folder_unread_preserved` (T562, the same
       `Reader`), so an export read before schema 6 is read again once; the in-flight filter of
       a `Work::Folder` applies to it as to any read.
     - With no profile active, the counted links are empty: `link_changes` then clears the
       stored ones (a profile removed, K-Q139).
     - For a `Work::Root` (a change check or a full re-read of a whole catalog folder), the last
       mark is `Mark::Profiles { signature }` with `profile_signature` (T563) of the set the plan
       used, also when `listing_links` left an image uncertain (a subfolder that cannot be read
       would otherwise keep the page Catalog's line on for good; those images keep their stored
       links, and the folder that could not be read is already reported in the Tasks list). A
       `Work::Folder` writes no signature: it counted one folder only. A full re-read
       reads every image anyway; it writes its links and signature as a change check does.
  5. **The marks.** `Mark::Links` turns into `Change::SetLinks` (T562) without a check on disk
     (the image's row may have been written in this item; a link to a row that is gone is a
     no-op, T562), and `Mark::Profiles` into `Change::SetRootProfiles { volume_key, path:
     root.path, profiles }`. They go through `DeferredMarks` and `flush_marks` as the other marks
     do, so they are written after the item's records. When the item is stopped, its disk
     removed or its folder not found before its marks are pushed, nothing of it is written (as
     today). A stop between `flush_marks`' batches can leave some links written without the
     signature, which comes last; the next check counts again. `Mark::revalidate` keeps its
     current behaviour for Missing and Found.
     **Two at once:** a watcher's `Work::Folder` and a `Work::Root` of the same catalog folder
     can both have marks waiting in `deferred`, in either order of counting: a folder check can
     run between the root's chunks (counted later, pushed earlier), or as an item of its own
     before the root's plan (counted earlier, still waiting because the root is not quiet). So
     each plan takes a number from a counter in `Shared` when it lists, and its `Mark::Links`
     carry it. When `next_item` drains `deferred`, a `Mark::Links` is dropped when another item
     of the same root in the same drain counted the image's folder with a higher number (the
     newest listing wins, whatever the order of the drain).
     **Accepted, not handled:** `plan` reads the stored links while an earlier item's
     `SetLinks` may still be on its way to the writer (the in-flight filter covers stamps only),
     so a change can compare against links about to change; the next check counts again. Say so
     in the comment over `Mark::Links`.
     **A failed batch:** a write error stops the index (`CatalogIndex::poll`'s handling of a
     failed batch). Check, and show with a test where the fixture can make a batch fail, that
     `Mark::Profiles`, which comes last, is not written after a batch of the same item's marks
     has failed; otherwise the page Catalog would say the links are counted when they are not.
     `Mark::revalidate` gets arms for the two new marks, and both places that destructure
     `RecordBatch` (in `send` and in `poll`) take the new field.
  6. **Own writes and imports** (`Work::Files`) count no links: after a write, the original's row
     keeps its links through an upsert (T562). After a move or a move back (K-Q46: the row at
     the old place is removed, the new place read), the links go with the removed row. That is
     right for the export, which does not follow its original (ADR 0029 §2.6, P-Q8); the edit
     file, which follows as a companion, gets its link back at the destination folder's next
     watcher check or change check. Say so in a comment. An export written by an editor is seen by the watcher's
     folder check (K-Q48, ADR 0029 P-Q23), or at the next change check when it lies in a
     subfolder (not watched, P-Q23).
  7. **T563's `#[allow(dead_code)]`** lines in `catalog_scan.rs` and `editor_files.rs` are
     removed from the items this task calls (those two files are touched for this only).
  8. **Comments:** over `Mark::Links`, that the links follow the profiles' names only (ADR
     0029 §2.2) and are written after the item's reads; over the export reads, why an export
     from before schema 6 is read again (T562, K-Q134).
- **Tests to add** (in `catalog_index.rs`'s tests, with their fixture and `FakeReads`; a fake read
  can give a `preserved_name`):
  - **A first check with the DxO PhotoLab profile:** a catalog folder with `IMG_1.ARW`,
    `IMG_1.ARW.dop`, `IMG_1_DxO.jpg` (fake value `IMG_1.ARW`), `IMG_2.ARW`, and `IMG_3.ARW` with
    `Exports\IMG_3_DxO.jpg` under a profile whose export rule is `Exports\{base}_DxO.jpg` on a
    second program: `IMG_1.ARW` has one link with the edit file, its mtime and the export;
    `IMG_3.ARW` one with `Exports\IMG_3_DxO.jpg`; `IMG_2.ARW` none; no image is in
    `unread_preserved` (each read stored its value, `IMG_1_DxO.jpg`'s the fake one); the root's
    `link_profiles` (`root_profiles`) is the signature.
  - **Keeping up (K-Q138):** after the `.dop` is touched (a new mtime), the next check changes
    only that link's `edit_mtime_ns` and reads no image again (count the fake reads); after the
    export is deleted, the link loses its export, and `IMG_1_DxO.jpg` is marked Missing as
    before; after the `.dop` is deleted too, `IMG_1.ARW` has no link.
  - **A changed profile (K-Q139):** `set_profiles` with the export rule changed to
    `{base}.jpg`, then a check: no `IMG_1.jpg` exists, so `IMG_1.ARW`'s link keeps only its
    edit file and `IMG_3.ARW`'s second program is unchanged; no image is read again; the
    signature is the new one; with `set_profiles(Vec::new())` and a check, every link is gone
    and the signature is `""`.
  - **An export from before schema 6:** rows for `IMG_1_DxO.jpg` and `IMG_2.ARW` upserted
    without a `SetPreservedName` (as a migrated catalog holds them), with stamps matching the
    disk: the next check reads `IMG_1_DxO.jpg` once and not `IMG_2.ARW`; a second check reads
    neither. An unreadable export is not read again unless it changes.
  - **A read dropped by K-Q37:** an export whose stamp changes during its read gets neither its
    record nor its `SetPreservedName`, and is read at the next check.
  - **The watcher's folder check:** `check_folder` on the original's folder, with the export in
    `Exports\`: the link to it is kept (the subfolder's names were read), and the root's
    `link_profiles` is not written. A new `IMG_2.ARW.dop` gives `IMG_2.ARW` its link at that
    folder check.
  - **Two at once:** a `check_folder` that runs between a root check's chunks (as the existing
    tests of quiet items between chunks do) after a `.dop` is created: the `.dop`'s link stays
    after both are flushed.
  - **Uncertain:** a root whose listing marks a subfolder unreadable keeps that folder's stored
    links, and still writes its signature.
  - **Two at once, the other order:** a `check_folder` that runs as an item of its own before a
    waiting root check, then an export added in the unwatched `Exports\` before the root lists:
    after the drain the root's newer link to it stays.
  - **A failed batch:** as point 5 says, no signature after a failed batch of links.
  - **Stopped:** a check stopped or with the disk gone before its marks are pushed writes no
    link and no signature (follow the existing tests of deferred marks, for example
    `a_renamed_root_does_not_discard_deferred_marks_from_a_sibling`).
  - Helpers: the value comes from `fake.set` returning `CatalogValues { preserved_name:
    Some(…), ..values() }`; rows from before schema 6 from `seed_without_thumbnails`; the
    K-Q37 case as `drops_a_record_if_the_file_changes_during_its_read`; `Exports\` made with
    `fs::create_dir`; rows in a subfolder read through `reader()`, since `Fixture::image` and
    `missing` look only at the root's folder.
  - `rawstride-metadata` (`tests/catalog_values.rs`, beside the test of the other folder values):
    `preserved_name` is the export's value, and `None` for an image without one.
- **Not in this task:** the page Catalog's line (T565); anything in a catalog tab (K8b) or the
  thumbnail (K8c). An export in a hidden or system subfolder, or in a folder outside the catalog
  folders, is not linked (K-Q138, a known limit for Done).
- **Rules:** `AGENTS.md`; `README.md`. `docs/TESTING.md` for the tests on disk.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (waits for T563) |
| 2026-12-14 | Blocked | Cold read: the named files are enough (`CatalogValues` derives `Default`; the other `CatalogIndex::new` calls can stay). Corrected: the `Upsert` and K-Q37's comparison are built in `CatalogIndex::poll`, not `send_records`, so `SetPreservedName` goes there and the value travels in `RecordBatch`; the profiles live in a `CatalogIndex` field passed to `Run::new`; one `Reader` for the plan's queries; "nothing flushed" corrected for a stop between batches. Added: a rule for a folder check counted while a root check runs (its newer links win in the drain); no signature while an image is uncertain; the full re-read; the changed-profile test spelled out; the fixture's helpers named. `set_profiles` is reached at start (after `CatalogIndex::new`) and on Save (beside `set_suffixes`) |
| 2026-12-14 | Open | T563 done |
| 2026-12-14 | Ready for review | The index counts editor links on catalog and watcher checks, stores preserved names with successful reads, and stores the whole-root profile signature after earlier marks batches commit. Twelve regression tests added. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state at start:` `Tested state: HEAD ad832d25286456714ba74d36a179d0644017214f`, `Tested state: files 33a135af0cfb1f11add7d4a19eacca1387cd037f417a3d57acad5e320eb853c5`; `Tested state at end:` `Tested state: HEAD ad832d25286456714ba74d36a179d0644017214f`, `Tested state: files 33a135af0cfb1f11add7d4a19eacca1387cd037f417a3d57acad5e320eb853c5`; `Tested state: unchanged during the run`. 4416 passed, 144 ignored, 0 failed. All seven checks OK. |
| 2026-12-14 | Open | Review: the reviewer's `check.ps1` all OK (4416 passed, 0 failed, 144 ignored; same tested state). Accepted outside the list: `set_profiles` before `save_catalog_page` in `main.rs` (a check started by Save uses the new profiles); the shared `root_not_found` flag (a root check now always pushes its signature mark, so the notice could come twice); `collect_writes` stopping the index on a failed marks receipt. Independent code review (a fresh agent, `reviewing.md` §8.3, with the owner's yes): no definite bugs; accepted, not changed: a newer watcher listing that left an image uncertain still drops an older root's `Mark::Links` for its folder while the root writes its signature (same class as point 4's uncertain images; the next check counts again); the stop test cannot fail on the new `!self.cancelled(item)` guard alone (`stop()` drops the run), kept as a regression test. **Sent back; left to do:** (1) `CatalogIndex::poll` skips a marks batch with `continue` when `can_write` fails (for example the root folder briefly not reachable), and a later batch of the same item carrying `Mark::Profiles` can then pass `can_write` and be written: the signature without those links, which point 5 forbids. Fix: when a marks batch of an item is skipped, a later `Mark::Profiles` of that item is not written (for example a flag in `ItemState`); add a test where the root folder is not reachable for the first links batch and back for the last (the fixture's `before_write` or a hook like `after_listing` may be used), asserting the stored signature is unchanged. (2) `root_listing_after_a_standalone_watcher_check_wins_over_its_older_links` passes without the drain filter, since push order equals listing order there; add the case where the filter matters in that order: the older watcher listing has a change (it sees a `.dop` that is deleted before the root lists) and the newer root listing matches the store and emits nothing; assert no link remains. (3) The comment over `sync_channel(2)` in `Run::new` overstates why it is needed (the barrier alone keeps the order); reword it to say what it does, or return to `sync_channel(1)` if the tests pass without it. Same files as the task; `docs/test-inventory.md` updated for any new test |
| 2026-12-14 | Ready for review | Skipping a marks batch now prevents that item's later profile signature. Added a regression test with a temporarily unavailable root and extended the watcher-first overlap test to cover a newer root listing with no link change. Clarified the two-slot channel comment. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state at start:` `Tested state: HEAD ad832d25286456714ba74d36a179d0644017214f`, `Tested state: files d44b068d0f3a5fc54ad7432a92c011202d11017f6b23dcd85d1a25f01f450da1`; `Tested state at end:` `Tested state: HEAD ad832d25286456714ba74d36a179d0644017214f`, `Tested state: files d44b068d0f3a5fc54ad7432a92c011202d11017f6b23dcd85d1a25f01f450da1`; `Tested state: unchanged during the run`. 4417 passed, 144 ignored, 0 failed. All seven checks OK. |
| 2026-12-14 | Done | Second review: (1) a skipped marks batch (the item gone, `can_write` failing, or its folder not reachable) sets `ItemState::skipped_marks`, and a later `Mark::Profiles` of that item is filtered out; `a_skipped_links_batch_prevents_the_later_profile_signature` shows it with the root folder renamed away for the first links batch and back for the last. (2) `root_listing_after_a_standalone_watcher_check_wins_over_its_older_links` also runs the case where the older watcher listing has a change and the newer root listing emits none: no link remains. (3) The comment over `sync_channel(2)` says only what it does. The reviewer's `check.ps1` all OK (4417 passed, 0 failed, 144 ignored; no clippy warnings; same tested state as the agent's run). No owner decision in this task. Leftovers: the export in a hidden or system subfolder is already in `known-limits.md` (T563); the accepted, not handled cases (a stored link compared while a `SetLinks` is in flight; a newer listing with an uncertain image dropping an older root's link change) are theoretical and stay in this log, as the next check counts again. No change-log line: nothing is shown yet (K8b). T565 Open |
