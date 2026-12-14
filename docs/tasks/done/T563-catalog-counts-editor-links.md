# T563. ADR 0030 K8a: the editor links counted from a catalog listing — Done

- **Why:** ADR 0030 K-Q134, K-Q138, K-Q139 (§5.9). When indexing, the catalog matches the editor
  profiles' patterns against the file names it already lists (ADR 0029 §2.3.1's rules), and keeps
  whether an edit file exists with its mtime and the link from an export to its original; no edit
  file is opened (ADR 0029 §2.2). This task adds the plain functions: the listing keeps the names
  of every file when asked, the links are counted from it, compared with the stored ones
  (`StoredLinks`, T562), and the exports whose `xmpMM:PreservedFileName` was never read are
  found. Nothing calls them yet except the tests; T564 puts them into the index. The chain: T562
  → T563 → T564 → T565.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_scan.rs`,
  `crates/rawstride/src/editor_files.rs`, `crates/rawstride/src/catalog_index.rs` (the two
  listing calls and the `plan` call only, point 6), `docs/test-inventory.md`.
- **Model:** Opus — the link rules decide which images K8b hides; several rules on case,
  spelling and incomplete listings to keep in step with the folder tab's matching.
- **What:** (find functions by name; line numbers move)
  1. **Names in the listing (`catalog_scan.rs`).** `list_root` and `list_folder` get a last
     parameter `names: bool`. With `true`, `Listing` gets, in a new field `names:
     BTreeMap<String, FolderNames>` (the stored folder path as listed → `FolderNames` of
     `editor_files.rs`), the name and mtime of every regular file of each folder the listing
     reads, images or not (`.dop`, `.jpg`, `.xmp` …): regular files with a UTF-8 name, as
     `read_folder_names` keeps them (a file whose `entry.metadata()` fails is left out; one
     whose `modified()` fails has no mtime). An entry error marks the folder in
     `unreadable_folders`, as `list_entries` does today. Every folder the listing reads has an
     entry, an empty one too; folders the listing does not enter (hidden, system,
     `$RECYCLE.BIN`, links, non-UTF-8 names) have none. With `false` the field is empty and the
     listing is as today. The names come from the same `read_dir` the listing already makes (one
     `entry.metadata()` per file, no second `read_dir`).
  2. **A profile's subfolders for one folder (`catalog_scan.rs`).** `pub fn
     read_pattern_subfolders(root_dir: &Path, dir: &Path, folder: &str, programs:
     &[ExternalProgram]) -> PatternSubfolders` with `names: BTreeMap<String, FolderNames>` (the
     stored path of each subfolder found, spelled as on disk) and `unreadable: Vec<String>`. For
     the watcher's check of one folder (`list_folder` does not go down). For each distinct
     subfolder of an active profile's two rules (`NamePattern::folders`), each level is looked
     up among the entries of the level above without regard to case, entered only where the
     listing would enter it (`enters_directory`), then its names are read with
     `read_folder_names`. A level that does not exist gives nothing (no names, not unreadable);
     a level that cannot be read is added to `unreadable` with its stored path.
  3. **The links (`editor_files.rs` and `catalog_scan.rs`).**
     - `editor_files.rs`: `pub fn profiles_active(programs: &[ExternalProgram]) -> bool`;
       `pub fn profile_signature(programs: &[ExternalProgram]) -> String`: one line per program
       with an active profile, in the list's order, `{index}\t{name}\t{edit rule}\t{export
       rule}` with the program's index in `programs` and each rule as `NamePattern::to_text()`
       (empty when absent), the lines joined by `\n`; `""` with no active profile. `pub fn
       image_links(image_name: &str, programs: &[ExternalProgram], files: &EditorFiles) ->
       Vec<EditorLink>`: the same matching as `image_matches` (through `find_file`: without
       regard to case, never the image itself, a program only with a match), each link with
       `position` the program's index in `programs` (`u16::try_from`; an index that does not
       fit is left out, which the list's limit of programs never reaches), `program` its name,
       the edit file and the export as paths relative to the image's folder, joined with `\` by
       hand (not through `PathBuf`, so they are the same on every system), the subfolders spelled
       as in the pattern (as `FoundFile.relative`) and the file name as on disk, and their mtimes in
       nanoseconds since 1970-01-01 UTC, converted as `catalog_scan.rs`'s `stamp` does (make
       that conversion a `pub(crate) fn time_ns(SystemTime) -> i64` in `catalog_scan.rs`, used
       by both). `position` and the signature count every program in the list, with or without
       a profile, so adding, removing or moving a program before a profile's program changes
       its position: every link is written again at the next check and the page Catalog says
       Update Catalog is needed. Accepted (at most five programs, changed seldom); say so in
       the comment over `profile_signature`.
     - `catalog_scan.rs` (with `PatternSubfolders::default()` for a listing of a whole catalog
       folder, whose subfolders are in `listing.names`): `pub fn listing_links(listing: &Listing, programs:
       &[ExternalProgram], subfolders: &PatternSubfolders) -> ListingLinks` with `links:
       BTreeMap<(String, String), Vec<EditorLink>>` (only images with at least one link) and
       `uncertain: HashSet<(String, String)>`. For each listed image, its `EditorFiles` are the
       names of its folder in `listing.names`, and for each profile subfolder the names of
       `{folder}\{subfolders}` (just `{subfolders}` when the folder is the volume's root `""`)
       found, without regard to case, in `listing.names` or `subfolders.names` (through a map
       from the lower-case path to the path as spelled). `listing_links` then writes the
       subfolder part of each `edit_file` and `export_file` that `image_links` gave as the
       found folder's path spells it on disk (below the image's folder), so T564's rows and
       K8b's joins match `folders.path`; the file name is already as on disk. An image is **uncertain** when its own
       folder is in `listing.unreadable_folders`, or one of its profile subfolders (without
       regard to case) is in `listing.unreadable_folders` or `subfolders.unreadable`: its links
       are not known, so its stored ones are kept. "In" means the path, or a folder it lies
       under (`lies_under`, as `plan` uses it), so a pattern `A\B` whose `A` could not be read
       counts too.
     - `pub fn link_changes(counted: &ListingLinks, listing: &Listing, stored: &[StoredLinks]) ->
       Vec<(String, String, Vec<EditorLink>)>`: for each listed image that is not uncertain,
       in the listing's order, the counted links (empty when absent) when they differ from the
       stored ones (empty when absent). An image not in the listing is left out (its row is
       Missing or gone).
     - `pub fn export_targets(counted: &ListingLinks, listing: &Listing) -> HashSet<(String,
       String)>`: the `(folder, file name)` of each linked export that is itself in
       `listing.images`. In the watcher's listing of one folder an export in a subfolder is not
       in `listing.images`, so it is read again at the next change check of the whole catalog
       folder, not at the folder's check.
     - A pattern subfolder that is hidden or a system folder is not entered by the listing, so
       an export there is not linked, while a folder tab (`read_editor_files`) finds it. This
       is the known limit of K-Q138 (an export outside the catalog folders); it goes to
       `known-limits.md` at Done.
  4. **The exports' preserved names (`plan` in `catalog_scan.rs`).** `plan` gets a last
     parameter `reread: &HashSet<(String, String)>`: a listed image in it is read, as a changed
     image is; if it was Missing, it is read, not only marked found. T564 passes the exports
     (`export_targets`) whose value was never read (T562's `unread_preserved`, which leaves out
     unreadable images): an export indexed before schema 6 is read once (K-Q134). Every other
     rule of `plan` is unchanged.
  5. A comment over `listing_links` names ADR 0029 §2.3.1's rules it follows and why an
     uncertain image keeps its stored links.
  6. **`catalog_index.rs`:** the two listing calls pass `false` and the `plan` call an empty
     set, so nothing changes in the index until T564.
  7. **Not yet called:** the modules are private, and the new items are called only by tests
     until T564. Each new item that is not yet used outside the tests gets
     `#[allow(dead_code)] // Used by the index from T564 (ADR 0030 K8a).`; T564 removes them.
     Nothing goes into `lib.rs`.
- **Tests to add:**
  - `catalog_scan.rs`: (a) with `names: true`, a folder with `a.ARW`, `a.ARW.dop`, `a.xmp`,
    `notes.txt` and a subfolder `DxO` with `a_DxO.jpg`: `names` holds all four files of the
    folder with their mtimes and the subfolder's file under `{folder}\DxO`; with `false` it is
    empty and `images` equal to the `true` listing's; a hidden subfolder (`attrib +h` on
    Windows, a dot name elsewhere, as `lists_only_images_in_catalog_path_order` does) has no
    entry; with the root `""` the subfolder's key is `DxO`.
    (b) `read_pattern_subfolders` with the pattern subfolder `exports` and a folder `Exports` on
    disk: found under the disk spelling; a pattern subfolder that does not exist: nothing; one
    that is hidden: nothing. (c) `listing_links` with the DxO PhotoLab profile and a second
    program with `Exports\{base}.jpg`: links, positions, relative paths spelled as on disk and
    mtimes; `IMG_1.ARW` and `IMG_1.JPG` of a RAW+JPEG pair both link `IMG_1_DxO.jpg` (P-Q22,
    settled later by the preserved name); a rule naming the image itself never links; an image
    in an unreadable folder, and one whose export subfolder is unreadable, are uncertain (with a
    `Listing` or `PatternSubfolders` built by hand, their fields being `pub`).
    (d) `link_changes`: unchanged links give nothing; a changed edit mtime, a new export, a lost
    export and a link to remove each give one change; an uncertain image and a stored image not
    listed give none. (e) `export_targets` finds an export in the folder and one in a
    subfolder, and not one that is not listed (a `.png` export, for example). (f) `plan` reads
    an unchanged listed image that is in `reread`, not one that is not, and reads (does not only
    mark found) a Missing one in `reread`; with an empty set its results are as before (the
    existing tests pass it).
  - `editor_files.rs`: `profile_signature` with no profile (`""`), with two profiles (its two
    lines), and changed by a renamed program, a changed rule and a changed order; `image_links`
    against `image_matches` on the same files gives the same files (the same pattern spelling,
    `\` joined) and mtimes in the same order.
- **Not in this task:** calling them from the index, the profiles in the index, the marks and
  the root's signature (T564); the page Catalog (T565).
- **Rules:** `AGENTS.md`; `README.md`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (waits for T562) |
| 2026-12-14 | Blocked | Cold read: the named files are enough. Written out: `allow(dead_code)` on the new items until T564 (point 7); `image_links` keeps the pattern's spelling and `listing_links` writes the disk spelling of the subfolders; `\` joined by hand; the root `""`; the lower-case lookup; which files get names and what an entry error does; `u16::try_from`; a subfolder export is read again at the whole folder's check, not the watcher's; a hidden subfolder is not linked (the K-Q138 limit); how the tests build a hidden folder and an unreadable one |
| 2026-12-14 | Open | T562 done |
| 2026-12-14 | Ready for review | Implemented optional listing names, editor link matching and comparison, export targets, and requested metadata rereads. Added eight tests. Ordinary check: 4402 passed, 144 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 5b3b97c8f5da05de74e3bc3ddad78512bc688860<br>Tested state: files 1d9fc7ed82eb57e8852e0b7bcbc54f6f3ec0318933fbeca24afae4a2860f7b3e<br>Tested state at end:<br>Tested state: HEAD 5b3b97c8f5da05de74e3bc3ddad78512bc688860<br>Tested state: files 1d9fc7ed82eb57e8852e0b7bcbc54f6f3ec0318933fbeca24afae4a2860f7b3e<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>commit message hooks: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK<br>cargo doc --workspace --no-deps: OK |
| 2026-12-14 | Open | Review: sent back; points 2–7 are followed and the reviewer's `check.ps1` is all OK (4,402 passed, 144 ignored, 0 failed; no clippy warnings). Left, both in `catalog_scan.rs`: (1) with `names: true`, `list_entries` stamps an image from `entry.metadata()`. On Windows that is the folder entry's copy, which NTFS can leave old: after a write through another hard link it still gave the old size and time 2 s later, until the file was opened by this name (shown by the reviewer). From T564 the check would then miss the change, or drop the record in K-Q37's comparison, which uses `stamp_file`. Stamp every image with `stamp_file(&path, folder)` whatever `names` is, as before this task; `entry.metadata()` (point 1's "one per file") is for `names` only; put `stamp_image` back into `stamp_file`, and say why in a short comment. Test (Windows): an image with a second hard link in a folder outside the listed one, written through that link: the listings with `true` and `false` both equal `stamp_file`'s stamp; list before anything opens the image by its own name, and check that the test fails with today's code. (2) A test for the new branch `pending.is_none() && !names`: `list_entries` with an entry error, `pending` `None` and `names` `true` returns `Ok`, marks the folder in `unreadable_folders` and keeps the names it found; with `false` it returns the error as before. Update the counts in `docs/test-inventory.md`. |
| 2026-12-14 | Ready for review | Addressed both review points. Both listing modes stamp images with `stamp_file`. The Windows hard-link regression failed before the fix with the previous size and mtime and passed after it. The entry-error regression covers both modes of nonrecursive listing. Ordinary check: 4404 passed, 144 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 5b3b97c8f5da05de74e3bc3ddad78512bc688860<br>Tested state: files d243d13a685885d5261e6a41e81b64f628b382abbb2d2df16acf36fd46d3abb9<br>Tested state at end:<br>Tested state: HEAD 5b3b97c8f5da05de74e3bc3ddad78512bc688860<br>Tested state: files d243d13a685885d5261e6a41e81b64f628b382abbb2d2df16acf36fd46d3abb9<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>commit message hooks: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK<br>cargo doc --workspace --no-deps: OK |
| 2026-12-14 | Done | Second review: (1) and (2) fixed; every image is stamped with `stamp_file` whatever `names` is, the hard-link test lists before the image is opened by its own name, and the entry-error test covers both modes. Reviewer's `check.ps1` all OK (4,404 passed, 144 ignored, 0 failed; no clippy warnings). Leftover: an export in a hidden or system subfolder, or outside the catalog folders, is not linked (`known-limits.md`, the catalog). Stays here as theoretical: an edit file's or export's own time comes from the folder entry, as in a folder tab, so one written through another hard link can show an old time; and `read_folder_names` skips an entry it cannot read, so a link can be missing until the next check. No change log line: nothing calls the functions yet. |
