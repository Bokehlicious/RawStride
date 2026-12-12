# T536. The catalog moves a disk's rows to another volume key — Open

- **Why:** ADR 0030 K-Q92 and K-Q113 (owner, 2026-12-09 and 2026-12-11). This Volume Moved to… lets
  a disk under a new id (for example formatted and restored) take over the old disk's rows: its
  catalog folders, images, ratings, texts, thumbnails and Last Import stay, and nothing is read
  again here. First task of K6d's chain 3 (T536 → T537 → T538). Nothing in the program uses it yet.
- **Crates:** `rawstride-catalog`. **Files:** `crates/rawstride-catalog/src/record.rs`,
  `crates/rawstride-catalog/src/writer.rs`, `crates/rawstride-catalog/src/lib.rs`,
  `crates/rawstride-catalog/src/tests.rs`, `docs/test-inventory.md`.
- **Model:** Sonnet — one layer, four code files, functions and tests named, no design choice left.
- **What:**
  1. **`Change::MoveVolume { from: String, to: String, label: Option<String>, letter: Option<char>
     }`** (`record.rs`), `from` and `to` volume keys, `label` and `letter` the new disk's.
     `apply_batch` (`writer.rs`) calls a new `move_volume(&transaction, …, last_seen)` beside
     `move_folder`. The batch is one transaction as today, so an error leaves the catalog exactly as
     before it. `WriteReport` is not changed.
  2. **What changes:** only the old disk's row in `volumes` (and an empty row of `to`, point 4):
     `volume_key` becomes `to`, `label` and
     `last_letter` (through `volume_letter`) the given values, also when they are `None` (the old
     disk's name and letter say nothing about the new one), and `last_seen` the batch's. Roots,
     folders, images and everything under them follow the row's id; paths and the Missing and
     unreadable marks stay.
  3. **Checked before the change, in this order, each a `CatalogError` that ends the batch:**
     - both keys as `validate_volume_key`: `InvalidRecord("volume_key")`;
     - `from` is not in `volumes`: `VolumeNotInCatalog`;
     - `from == to`: nothing is changed, no error, and the check below is not made;
     - `to` has a root or an image: `VolumeHeld` (K-Q113: two disks are never merged).
  4. **A `volumes` row of `to` without roots and images** (folder rows alone do not count) is deleted
     before the change, with its folders, so that it neither refuses the move nor breaks the unique
     key.
  5. **The two new `CatalogError` variants**, without fields, get their sentences in `Display`
     (`lib.rs`): "The disk is not in the catalog." and "The catalog already holds images or folders
     of the new disk.". `rawstride` matches the enum with a catch-all arm and shows write errors
     through `Display`, so it needs no change.
- **Tests to add** (`tests.rs`, beside the `MoveFolder` tests, with their helpers; what `Reader`
  does not show is read through `open_read` and SQL; each error test shows that volumes, roots,
  folders and images are as before). `assert_move_error` is extended for this: it also compares
  every row of `volumes` (key, label, letter, last seen) and the stamps and images of every disk, not
  only `ROOT_VOLUME`; its comparisons of today stay. A new helper `move_volume(from, to, label,
  letter)` stands beside `move_folder`; ids on two disks with the same file name are read with the
  volume key (`search_image_id` looks at the name only). The old `last_seen` is set to 1 through a
  plain `Connection::open` before a move, as `seeing_a_volume_updates_only_known_volumes` does:
  - a disk with two roots and images in them and in subfolders: `roots`, `stamps`, `library` and
    `root_counts` show them under the new key with the same paths, and nothing under the old one; the
    image ids, every other field of `image(…)`, `search` hits, keywords, Last Import, Missing and
    unreadable marks and the stored thumbnails are the same;
  - another disk with the same paths is untouched;
  - the label, letter and last seen are the new disk's; with `None` for both the old ones are gone;
  - `from == to`: nothing changed, the label and letter too;
  - held: `to` has a root without images; `to` has an image without a root;
  - `to` known without roots and images (the bare row inserted by SQL through a plain connection), and
    the same with an empty folder row (`Upsert`, then `Remove`), also with the same path as one of
    the moved disk's folders: the move is made, one `volumes` row is left, and `folder_rows` shows
    only the moved disk's folders;
  - such a move followed by a failing change in the same batch: the row of `to` and its folder are
    still there;
  - an unknown `from`; an empty and a blank key, for `from` and for `to`;
  - a batch of a `SetMissing` and a `MoveVolume` that fails: the mark is not stored either;
  - after a move, in the same batch and in a later one: `Upsert` and `SetThumbnail` with the new key
    change the same row; `SetMissing` and `SetThumbnail` with the old key change nothing and give no
    error; `SeeVolume` with the old key makes no row;
  - the two sentences of point 5.
- **Not in this task:** any change in `rawstride` (T537, T538); merging two disks; files on the
  disk.
- **Rules:** `AGENTS.md` §3; `README.md` rules 11 and 12. No schema change.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Added (K-Q92, K-Q113). Waits for its cold read and the chain review |
| 2026-12-12 | Blocked | Cold read (fresh agent): doable as written, the named files are enough; only `volumes` holds the key. Made clear: `assert_move_error` also compares the `volumes` rows and every disk's images; how the empty rows of `to` and an old `last_seen` are made; what is left in `folders`; a later failure in the same batch; point 2 names point 4's deletion. K-Q113's "already has rows" means catalog folders or images. Model: Sonnet kept |
| 2026-12-12 | Open | Chain review (T536–T538, one fresh agent, owner's yes): no order of events found that loses rows, puts them under the wrong disk or marks images Missing wrongly; nothing in T536 changed. Changed in T537: the question's text on a catalog folder that is not on the new disk. Changed in T538: the accepted limits. Decided by the owner (K-Q119): a wrong internal disk is a known limit; a disk without images is moved after the question. Set Open |
