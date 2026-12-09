# T490. Closing a tab: the metadata cache pruned through a lookup table (ADR 0030 K5) — Done

- **Why:** the owner's hand check of K5 (2026-12-08): closing a tab (Ctrl+W or File ▸ Close Tab)
  freezes the window for 8–12 s with three catalog tabs and one folder tab open, about 30,500
  images. `prune_metadata_to_open_tabs` (`main.rs`, called from `tab_action(TabAction::Close)`)
  collects every open tab's files into a `Vec<PathBuf>` and gives `MetadataCache::prune` a `keep`
  that runs `open_files.iter().any(..)` for each cached path, so the work grows with the number of
  cached paths times the number of open files.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/main.rs`;
  - `crates/rawstride/src/metadata.rs` (a test-only query, point 3);
  - `docs/test-inventory.md`.
- **Model:** Sonnet — one crate, three files, the functions and tests named, no design choice left
  after the cold read.
- **What:**
  1. **A lookup table** (`main.rs`, `prune_metadata_to_open_tabs`): the open files are collected
     into a `HashSet<PathBuf>`, each made absolute against the current folder exactly as today,
     and `keep` is a lookup in that set. Which paths are kept does not change: the same paths,
     compared by `PathBuf` equality as today.
  2. Move the building of the set into a free function in `main.rs` (for example
     `open_tab_files(tabs: &[Tab], current_dir: &Path) -> HashSet<PathBuf>`), so the tests can
     call it; `prune_metadata_to_open_tabs` calls it and passes
     `|path| open.contains(path)` to `MetadataCache::prune`.
  3. **A test-only query** (`metadata.rs`): `#[cfg(test)] pub fn keeps_rating(&self, path: &Path)
     -> bool`, true when the ratings store (the one `MetadataCache::prune` prunes through
     `ratings.prune`) holds `path`, independent of which tab is loaded (`shown_rating` and
     `has_image` look only at the active tab's images, so they cannot be used).
- **Tests to add** (`main.rs`):
  - The function: a relative and an absolute path in two tabs are both in the set, as absolute
    paths; a path in no tab is not.
  - Through the interface: the window helper `contact_sheet(ctx, folder)` (its two images read by
    the metadata worker; wait for the reads), a second folder tab with an image of its own opened
    and read the same way, then Ctrl+W through the helper `press` (`egui::Key::W`, Ctrl) on the
    second tab: `keeps_rating` is false for the closed tab's image and true for the first tab's.
  - Size, without the window and without files on disk: four tabs' worth of 10,000 made-up
    absolute paths each, loaded into a `MetadataCache` with `begin_known` (four calls; each
    path with a rating), then the set of the function built from three of the four lists and
    `MetadataCache::prune` called with it, timed around the set and the prune: under 1 s in the
    test build (the old code takes minutes there; the limit has a wide margin and needs no
    tolerance); `keeps_rating` is false for the 10,000 left out and true for the other 30,000.
- **Not in this task:** `Tabs::matching_file` and `Tabs::record_capture` (one path against the
  tabs' files per answer, not quadratic; the owner's `latency.ps1` run at K5's hand check found
  no slowdown with a 10,000-hit catalog tab open); `retain_added_files` (the same shape, but over
  the few files added since the last listing).
- **Rules:** `docs/tasks/README.md`; no new user-visible text.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-09 | Open | Added from the owner's hand check of K5 (closing a tab) |
| 2026-12-09 | Open | Cold read: the prune runs `keep` in about seven stores, nothing else on the close path is quadratic, and Ctrl+W and File ▸ Close Tab are the only ways to close a tab (both through `tab_action`); no test can see whether a path is still cached, so `metadata.rs` gets a test-only `keeps_rating` (point 3); the size test's route named (`begin_known` and `prune`, no window); the interface test's helpers named; Model Sonnet |
| 2026-12-09 | Ready for review | Replaced the per-entry scan with an absolute-path lookup and verified path collection, Ctrl+W, and pruning 40,000 ratings to 30,000 in under one second. All five checks passed, with 3,854 tests passed, 138 ignored and 0 failed. <br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state: HEAD cd1d21ba4d40764b053031d40c861c2162a85c9c`<br>`Tested state: files 1e1fe7fc852a2ce777d02510a4c7ac2de0e5c624d7e96b390d0adcb25268ea88`<br>`Tested state: unchanged during the run` |
| 2026-12-09 | Done | Review: the diff matches points 1–3 and the three tests; only the named files changed; the paths kept are the same as before (`PathBuf` equality, made absolute as before). The reviewer's `check.ps1`: all OK, 3,854 passed, 138 ignored, 0 failed, no code warnings. The inventory's total also counts the shared-sidecar test of PR #16, which had not been added to it. No leftovers: `Tabs::matching_file`, `Tabs::record_capture` and `retain_added_files` were left out on purpose (Not in this task). CHANGELOG: one Fixed line. |
| 2026-12-09 | Done | Hand-checked by the owner: closing a tab no longer holds the window. |
