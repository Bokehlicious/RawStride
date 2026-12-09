# T494. A catalog tab marks an image Missing when its file is not found — Done

- **Why:** ADR 0030 K6a (K-Q75–K-Q77, §5.7, owner 2026-12-09). The catalog does not search the
  disks in the background. Instead it notices a missing file when a catalog tab shows the image.
  Today a file deleted outside RawStride shows in a catalog tab as an unreadable thumbnail, and the
  catalog still counts it as present until the next change check (`known-limits.md`, "Changes made
  outside RawStride"). This task covers the thumbnail and the preview. T495 covers writes and
  "Open in {name}".
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_index.rs`,
  `crates/rawstride/src/catalog_tab.rs`, `crates/rawstride/src/tabs.rs`,
  `crates/rawstride/src/catalog_text.rs`, `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/lib.rs` (exports only), `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — the check runs beside the background index's writes to the same rows, and the
  shell's thumbnail, filmstrip, preview and compare paths in `main.rs` must be followed.
- **What:**
  1. **The check (`catalog_index.rs`).** Add
     `pub fn missing_change(root: &IndexRoot, folder: &str, file_name: &str, mut same_volume: impl FnMut(&IndexRoot) -> bool) -> Option<Change>`
     (`FnMut`, so the shell's closure can keep its answers).
     It returns `Change::SetMissing { missing: true, .. }` only when both of these hold, and `None`
     otherwise:
     - `same_volume(root)`: the disk on that letter is still the one the catalog knows;
     - the file is absent by the rule of `Mark::Missing` in `Mark::revalidate`: the folder or the
       file is not found, or the name on the disk differs from `file_name` in case. Call
       `Mark::Missing { .. }.revalidate(root)` rather than writing the rule again.

     A file that exists but cannot be read, a folder that cannot be listed for another reason
     (access denied, a junction), and a disk that is gone or replaced on that letter all give
     `None`. Make `volume_matches` public and export it and `missing_change` through `lib.rs`; the
     shell passes `volume_matches` (through its cache, point 5), and tests pass their own
     closures. The shell builds the `IndexRoot` from the tab's
     `CatalogFileMetadata` and the path's letter, with `label: None` and `path: String::new()`
     (`revalidate` and `volume_matches` use only `letter` and `volume_key`).

     Nothing more is needed for the background index: it checks the disk again before each of its
     own writes, and a second `SetMissing` on the same row changes nothing.
  2. **What a catalog tab keeps (`catalog_tab.rs`, `tabs.rs`).**
     - `CatalogFileMetadata` also keeps the hit's `volume_key`, its stored `folder` and its
       `file_name`, filled in `catalog_files` from the `Hit`. The check uses these, not the shown
       path, so a folder deleted with its files is found too. The existing test
       `catalog_files_follow_hit_order_across_volumes_and_skip_a_lost_disk` may be widened with
       the three new fields; nothing else in it changes.
     - The count field `CatalogSearch::missing: u64` (K-Q57's "not shown" count) is renamed
       `missing_hits`, with its uses in `tabs.rs` (`load_catalog_files`' counts, and the existing
       tests' assertions near `tabs.rs:955` and `:979`, which change only by the name) and
       `main.rs`; its meaning stays.
     - `CatalogSearch` gets `missing: HashSet<PathBuf>`, the paths this tab has marked Missing,
       each as the tab's own entry in its file list (found with `Tabs::matching_file`; a resolved
       path, such as the preview's `frame.path`, is mapped back to it). It is emptied in
       `Tab::load_catalog_files`, when a query answer is loaded into the tab. With the catalog off,
       F5 sends no query, so the marks stay. A path taken out of the tab by a move or delete may
       stay in the set; it is not listed, so nothing shows it.
  3. **When the thumbnail read fails (`main.rs`, `poll_thumbnails`).** When a thumbnail result is
     `Err(ThumbError::Unreadable(_))` for an image of the active tab, the tab is a catalog tab, and
     the path is not in its `missing` set, run the check for that image. `NoPreview` is not
     checked: the file was read. Only failed results are checked; the thumbnail cache keeps only
     results that succeeded, so no `stat` is made for a thumbnail that was read. No check runs for
     a path whose write is still pending (`write_pending`, as `poll_thumbnails` already uses):
     the safe write renames the original away for a moment. This covers the contact sheet and the preview's filmstrip, which both call
     `poll_thumbnails`.
  4. **When the preview cannot open the image (`main.rs`).** After the preview's frame is
     computed (where `frame.status` and `frame.path` are known, before `draw_image_area`), when the
     status is `Status::Error` for an image of the active catalog tab, run the check once for that
     path, unless its write is pending (point 3). Keep the last path checked, so an image that
     exists but cannot be read is not checked on every frame. In the compare view, the held side is checked the same way, with its own last
     path.
  5. **One helper for the check and the mark (`main.rs`).** Points 3 and 4 (and T495) go through
     one method, for example `fn mark_missing(&mut self, path: &Path, volumes: &mut VolumeCache)`.
     It builds the `IndexRoot` (point 1), runs `missing_change`, and when it says Missing:
     - puts the path into the `missing` set of **every** open catalog tab that lists it
       (`catalog_tabs_mut`), not only the active one;
     - writes the `Change` once, with `self.catalog.write(vec![change])`, only when no tab had the
       path marked before and only while the catalog's state is `Open`. A write error is handled
       as in `catalog_after_write`: `add_catalog_write_error(error, self.catalog_index.running())`,
       then `self.catalog_index.stop()`. The marks stay when the write fails;
     - while the catalog is off, the tabs still show the mark, but nothing is written.

     The volume cache keeps `volume_matches`' answer per `(letter, volume_key)`, not per letter
     alone: two tabs loaded at different times can hold different disks on one letter. One cache
     lives for one `poll_thumbnails` call, one preview check, or (T495) one `take_written` call.

     What the mark shows:
     - The cell keeps its place. `paint_cell` gets a `missing: bool` and draws
       `missing_cell_text()` ("Missing", from `catalog_text.rs`) in place of the failed
       thumbnail's text, the way it draws that text. Both callers pass it: the contact sheet and
       the filmstrip. Do not use the thumbnail grid's `CellState::Missing`: that state means "not
       yet requested".
     - The preview (and each side of the compare) of a marked image shows
       `missing_image_text(file)` in place of the decode error: "{file} was not found. It is marked
       Missing." `ImageAreaShown` gets the marked state per side, so the held side shows its own.
     - The status line and the Tasks list get nothing more. The mark is the message.
     - A mark made in a poll is drawn from the next frame.
  6. **Not Missing.**
     - An image on a disk that is no longer connected, or whose letter now belongs to another
       disk: the check returns `None`, and the cell and the preview show the read error as today.
       K6d brings the Offline mark.
     - A file that exists but cannot be read: as today.

     A file whose name changed only in case is Missing under the old spelling, as in the change
     check. The new spelling is found at the next change check.
  7. **After F5.** The tab's query runs again, and loading its answer empties the `missing` set.
     The images the catalog now has as Missing are left out with K-Q57's status text ("… not
     shown: their file is missing") until K6c. A file that came back (restored from the Recycle
     Bin) is listed again after F5, once a change check has cleared its mark, or at once if the
     catalog never stored it.
  8. **Texts (`catalog_text.rs`, exported through `lib.rs`, `docs/tasks/README.md` rule 13).** Add
     `missing_cell_text()` and `missing_image_text(file_name: &str)`, each a whole sentence from
     one template. Update `docs/glossary.md`'s row for **Missing** to name where it is now shown (a
     catalog tab's cell and filmstrip, and the preview, ADR 0030 K-Q76, T494).
  9. **A test hook (`main.rs`).** A `#[cfg(test)]` counter of the `SetMissing` changes the shell
     writes, so a test can tell one write from several.
- **Tests to add:**
  - `catalog_index.rs`, with the module's test fixture:
    - a file deleted after it was indexed gives `SetMissing { missing: true }`;
    - a file that exists gives `None`;
    - a file whose name on the disk now differs only in case gives `SetMissing`;
    - a file whose whole folder was deleted gives `SetMissing`;
    - a deleted file with `same_volume` returning false gives `None`.
  - `catalog_tab.rs`: `catalog_files` keeps each hit's `volume_key`, `folder` and `file_name`.
  - `catalog_text.rs`: both texts, with a file name holding a non-ASCII letter.
  - `main.rs`, through the shell's `SearchWindow` tests (a catalog tab on a temporary catalog
    folder, the real thumbnail worker):
    - an image deleted after the query, before the first grid frame: after its failed thumbnail
      and one more frame, the cell draws "Missing", the tab's `missing` set holds it, the hook
      counts one write, and after the writer has stored it `root_counts` shows one more missing
      image;
    - the same with the catalog turned off before the thumbnail result: the mark, and no write;
    - two catalog tabs listing the same deleted image: after the active tab's thumbnail fails,
      both tabs hold the mark, and the hook counts one write;
    - a thumbnail failure while a write to the same path is pending: no check, no mark;
    - an image overwritten with bytes that cannot be decoded: no mark, and no write;
    - the preview opened on a deleted image without a grid frame first: "{file} was not found. It
      is marked Missing." after some frames, and the hook counts one write;
    - F5 after a mark: the `missing` set is empty, and the image is not listed while the catalog
      has it as Missing.
- **Not in this task:**
  - a rating, a turn, another write or "Open in {name}" on a missing image (T495);
  - folder tabs, whose watcher already takes a deleted file out of the tab;
  - the library's Missing section and Remove from Catalog… (K6c);
  - the catalog's own thumbnails (K6b);
  - the Offline mark (K6d);
  - an image whose thumbnail or preview was made before its file was deleted. It keeps its
    picture while the tab stays loaded (the thumbnail cache, the preview's decoded and prefetched
    images), and is marked when the tab is loaded again (F5, a new search, a switch of tabs), or
    when a write fails (T495).
- **Known limits, written in `known-limits.md` by the reviewer at Done** (and the entry "Changes
  made outside RawStride" brought up to date):
  - the image made before its file was deleted (above);
  - K-Q57's "… not shown" count and the tab's total do not count marks made before F5;
  - marks made while the catalog is off are not written; the image is marked and written again
    at the first F5 after the catalog is on;
  - a mark whose catalog write failed is written again only when the image is shown again after
    F5;
  - the metadata window and the inspector do not show the mark;
  - during RawStride's own move or delete, a moved file's cell can show "Missing" until the batch
    takes it out of the tab;
  - the page Catalog's counts are read when Settings opens: a new Missing image is counted after
    the catalog has stored it and Settings is opened again (also K-Q77's hand check).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency. The check makes no
  read of an image file, and no `stat` runs for a thumbnail that was read.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-09 | Blocked | Written from ADR 0030 K-Q75–K-Q77; waits for the owner's approval of the text and the edge cases |
| 2026-12-09 | Blocked | Cold read: the test for a name in another case now agrees with points 1 and 6 (Missing); `missing_change` takes `impl Fn`, so the shell can keep each letter's answer; `volume_matches` made public and exported; the `IndexRoot`'s `label` and `path` named; `tabs.rs` added (the count renamed `missing_hits`, the set emptied in `load_catalog_files`); the widened existing test allowed; `NoPreview` not checked; the filmstrip and the compare's held side covered (`paint_cell`'s two callers, `ImageAreaShown` per side); the preview's check before `draw_image_area`, with the last path checked kept; the write error handled as in `catalog_after_write`; a test hook counting writes; the limit corrected (the cache is emptied at F5 and at a switch of tabs, so such an image is marked then) |
| 2026-12-09 | Blocked | Chain review (T494–T495): `missing_change` takes `FnMut` and is exported; one helper (`mark_missing`) marks every catalog tab listing the path and writes once, for T495 to call; the volume cache keyed by letter and volume key; the set holds the tab's own entry (`matching_file`); the renamed count's test assertions named; no check while a write to the path is pending (the safe write's rename); the marks stay when the catalog write fails; a two-tab test and a pending-write test added; the known limits to write at Done listed |
| 2026-12-09 | Open | The owner approved the text and the edge cases of T494 and T495 |
| 2026-12-09 | Ready for review | Added Missing marks after failed catalog thumbnails and previews and verified the requested cases. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD f8b978836f3fbeb5fecfb654fb290d2c4b562c4d`<br>`Tested state: files 11ee872973d121fde61885fc6ba9fa885f327581be32084e1f635a767cbb5231`<br>`Tested state at end:`<br>`Tested state: HEAD f8b978836f3fbeb5fecfb654fb290d2c4b562c4d`<br>`Tested state: files 11ee872973d121fde61885fc6ba9fa885f327581be32084e1f635a767cbb5231`<br>`Tested state: unchanged during the run` |
| 2026-12-09 | Done | Review: the diff covers points 1–9 and every test named; only the task's files changed. `draw_image_area` split into `prepare_image_area` and `draw_image_area` so the check runs before drawing (point 4); the order of mouse, textures and picking unchanged. No extra code review (one crate, six code files). The reviewer's `check.ps1` all OK, no clippy warnings (`Mode: ordinary`, `PW_TESTDATA: set`, same tested state, unchanged during the run). Leftovers: the seven known limits listed above, in `known-limits.md` under the catalog area, and "Changes made outside RawStride" brought up to date. `CHANGELOG.md`: one line under Added. T495 set Open |
