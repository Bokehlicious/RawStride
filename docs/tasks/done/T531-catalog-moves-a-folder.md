# T531. The catalog moves a folder's rows to a new path on the same volume — Done

- **Why:** ADR 0030 K-Q91 and K-Q112 (owner, 2026-12-09 and 2026-12-11). Locate Folder… gives a
  catalog folder a new path; its images keep their rows (ratings, texts, thumbnails, Last Import)
  and are not read again. ADR 0035 FO1 (FO-Q16) uses the same move later for a folder RawStride
  renames or moves, so it is written for any folder, not only a catalog folder (a root). First task
  of K6d's chain 2 (T531 → T532 → T533). Nothing in the program uses it yet.
- **Crates:** `rawstride-catalog`. **Files:** `crates/rawstride-catalog/src/record.rs`,
  `crates/rawstride-catalog/src/writer.rs`, `crates/rawstride-catalog/src/lib.rs`,
  `crates/rawstride-catalog/src/tests.rs`, `docs/test-inventory.md`.
- **Model:** Opus — it rewrites the paths of every image of a folder; a fault would cost the owner
  a new index of the whole archive.
- **What:**
  1. **`Change::MoveFolder { volume_key: String, from: String, to: String }`** (`record.rs`), both
     paths from the volume's root, as `AddRoot`'s. `apply_batch` (`writer.rs`) calls a new
     `move_folder(&transaction, …)` beside `remove_root`. The batch is one transaction as today,
     so an error leaves the catalog exactly as before it. `WriteReport` is not changed.
  2. **What moves:** every row of `folders` **and** of `roots` on that volume whose path is `from`
     or lies under it (`path_under_root`, whose SQL names the candidate `f.path`: the query on the
     roots therefore says `roots AS f`, as `add_root`'s does; `schema.rs` is not changed), its prefix `from` replaced by `to`. An empty `to` (the
     volume's top) gives the rest without a leading `\`. Nothing else is written: images, their
     texts, `search`, `last_import`, the `volumes` row and the thumbnails follow the folder's or
     the image's id. The Missing and unreadable marks stay as they are.
  3. **`from` and `to` may lie inside each other** (`Photos` → `Photos\2026`, `A\B` → `A`), and
     `UNIQUE (volume_id, path)` is checked row by row. So the paths are changed in two steps, in
     both tables: first to `:` followed by the new path (no path RawStride writes holds a `:`), then the `:`
     is taken away.
  4. **Checked before the change, in this order, each a `CatalogError` that ends the batch:**
     - `volume_key` as `validate_volume_key`; both paths as `add_root` checks its path (share that
       check in one helper that takes the field's name: `path` for `AddRoot`, as today, `from` and
       `to` here, so the error is `InvalidRecord("from")` or `InvalidRecord("to")`); an empty
       `from`: `InvalidRecord("from")`; an empty `to` is valid;
     - no folder and no root of the volume is `from` or under it, or the volume is unknown:
       `FolderNotInCatalog { path: from }`;
     - `from == to`: nothing is changed, no error, and the checks below are not made;
     - an **image** (Missing ones too) in a folder that is `to` or under it and not under `from`,
       or a root that is `to` or under it and not under `from`: `FolderHeld { path: to }`.
  5. **Folder rows without images** at or under `to` and not under `from` are deleted first: a
     removed image leaves its folder's row, and such a row must neither refuse the move nor break
     the unique rule.
  6. **Checked after the change:** a **moved** root that lies in a root that was **not** moved:
     `NestedRoot { path }` with the moved root's new path, the first in byte order when there are
     several. Roots that were nested before the move (`add_root` allows a parent over its children)
     do not stop it. A moved folder that no root
     covers: `FolderOutsideRoots { path: to }` (K-Q112: a place that would take a folder out of
     every catalog root).
  7. **The three new `CatalogError` variants** get their sentences in `Display` (`lib.rs`):
     "{path} is not in the catalog.", "The catalog already holds {path}." and "{path} lies outside
     the catalog folders."; an empty path is written `\` in all three. `rawstride` matches the enum with a catch-all arm
     (`catalog_error_text`) and shows write errors through `Display`
     (`catalog_write_error_text`), so it needs no change.
- **Tests to add** (`tests.rs`; each reads the catalog back through `Reader`, and through
  `open_read` and SQL for empty folder rows and Last Import, which `Reader` does not show; each
  error test shows that roots, folders and images are as before; every test of a move that
  succeeds adds its root, since `Upsert` alone makes none and the move would then end in
  `FolderOutsideRoots`):
  - a root with images in it, in a subfolder and in a deeper one: the roots, `stamps` and
    `library` show the new paths; the image ids, every field of `image(…)` but `folder`, `search`
    hits, keywords, Last Import, Missing and unreadable marks and the stored thumbnails are the same;
  - a folder inside a root to another place inside it, the rest of the root untouched;
  - a folder that holds two roots, with images only under them: both follow;
  - roots nested before the move, elsewhere on the volume: the move is made;
  - not touched: a folder with a similar name (`Photos2`, `Photos_x`, `photos`), the same path on
    another volume, a name with `å`, `%` and `_` in it handled as plain text;
  - into itself (`Photos` → `Photos\2026`, with a folder `Photos\2026` already in it) and out of
    itself (the root `A\B` → `A`, with a folder `A\B\B`);
  - to the volume's top: the root `Photos`, with images directly in it and in a subfolder, to ``:
    the root and its folder have the empty path and the subfolder no leading `\`; with another
    image or root elsewhere on the volume: `FolderHeld`;
  - only the letter case changed (`photos` → `Photos`);
  - `from == to`;
  - held: an image in `to`, one under it, a Missing one; a root at `to` and one under it;
  - an empty folder row at `to` and one under it do not refuse;
  - the three sentences of point 7, with a path and with an empty one;
  - a root moved to a free place inside another root: `NestedRoot`; a folder moved out of every root:
    `FolderOutsideRoots`; an unknown folder and an unknown volume: `FolderNotInCatalog`;
  - invalid paths: empty `from`, a leading or trailing `\`, `/`, a drive letter;
  - a batch of a `SetMissing` and a `MoveFolder` that fails: the mark is not stored either;
  - after a move, `Upsert` and `SetThumbnail` with the new path change the same row, and
    `SetThumbnail` and `SetMissing` with the old path change nothing and give no error.
- **Not in this task:** any change in `rawstride` (T532, T533); files on the disk; a move to
  another volume (chain 3); putting two folders' rows together.
- **Rules:** `AGENTS.md` §3; `README.md` rules 11 and 12. No schema change.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Added (K-Q91, K-Q112). Taken up here (`plans/adr-0018-0025-steps.md`, "Taken up when a step is written", K6d chains 2 and 3): (a) the move is a function of its own in `rawstride-catalog`, for ADR 0035 FO1 (FO-Q16). Waits for its cold read and the chain review |
| 2026-12-12 | Blocked | Cold read (fresh agent): doable as written, the named files are enough; the two-step path change is safe for both unique rules. Made clear: only a moved root inside one not moved is `NestedRoot` (older nesting would have stopped every move); the field names of `InvalidRecord`; the checks' order; the sentences for an empty path and for a root without images, with a test; the roots the tests need and what they read through SQL |
| 2026-12-12 | Open | Chain review (T531–T533, one fresh agent, owner's yes): no order of events loses rows through the move; nothing in T531 changed. Changed in T532 and T533: an image is found by name and size, and a wrong folder accepted all the same is a known limit (owner, K-Q117); a folder reached through a link is refused; Settings does not open while the write waits; a running import follows the move; a row whose folder is back. K-Q112's "keeps its place in the list" means it stays in the list (owner). For ADR 0035 FO1: the change fits; `FolderNotInCatalog` is normal there for a folder without catalog rows and is not shown as an error. Set Open |
| 2026-12-12 | Ready for review | Implemented the atomic same-volume move and added 19 tests. The ordinary check passed every step.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 29410fa306f4185c788a7f6ad24c5a18f67a4ad0`<br>`Tested state: files 7fea869e30a213fc993ec4b9055734e8abe435de371b8ab191debacd7271a5d5`<br>`Tested state at end:`<br>`Tested state: HEAD 29410fa306f4185c788a7f6ad24c5a18f67a4ad0`<br>`Tested state: files 7fea869e30a213fc993ec4b9055734e8abe435de371b8ab191debacd7271a5d5`<br>`Tested state: unchanged during the run` |
| 2026-12-12 | Done | Review (reviewer): the checks, their order and errors, the two-step path change in both tables and the checks after it are as points 1–7 say. No other table holds a folder's path, and the writer keeps no folder id between the changes of a batch, so later changes in the same batch find the new path. After the move only moved rows are at or under `to`, which the two last checks rely on: everything else there was refused or, without images, deleted. All the named tests are there, and one more (a root without any folder or image rows). As point 6 says, a root that already lay inside another root and is moved alone to a place still inside it is `NestedRoot`. Reviewer's `.\tools\check.ps1`: all seven steps OK, 4142 passed, 0 failed, 140 ignored, no clippy warnings, `Tested state: unchanged during the run` (HEAD 29410fa, files 7fea869e…, the same as the agent's run). The total in `docs/test-inventory.md` also takes in T534's four tests, which T534's commit had left out of it. No leftovers. No `CHANGELOG.md` line: nothing in the program uses it yet |
