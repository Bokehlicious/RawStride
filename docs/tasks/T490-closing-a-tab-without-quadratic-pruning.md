# T490. Closing a tab: the metadata cache pruned through a lookup table (ADR 0030 K5) — Open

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
