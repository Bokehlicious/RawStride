# T462. Catalog: listing a catalog folder and the change plan (ADR 0030 K3c) — Done

- **Why:** ADR 0030 §3.4 and §5.3: the change check lists each catalog folder with every image's
  size and mtime, and its sidecar's (K-Q31); a file that is new or changed is read, a file gone is
  marked Missing, a Missing file found again unchanged is unmarked (K-Q36), an image that could not
  be read is read again only when it changes or at a full re-read (K-Q35), and FAT32's 2 s mtime is
  allowed for (§3.5). The first index is this check on an empty catalog (K-Q32). This task is the
  listing and the plan as plain Rust, without threads or reads; T463 runs them. Third of six
  tasks: T460 → T461 → T462 → T463 → T464 → T465.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/catalog_scan.rs` (new);
  - `crates/rawstride/src/lib.rs` (the module and its `pub use`);
  - `docs/test-inventory.md`.
- **Model:** Sonnet — one layer, three files, the functions and tests named, no design choice left.
- **What:**
  1. **The listing** (`catalog_scan.rs`):
     `pub fn list_root(root_dir: &Path, root: &str, stop: &AtomicBool) -> Result<Listing,
     io::Error>`. `root_dir` is the catalog folder on its drive (`catalog_volumes::folder_on_letter`),
     `root` its stored path (`RootRow::path`, from the volume's root, `\`-separated, empty for the
     volume's root). It walks `root_dir` and every subfolder:
     - a subfolder is skipped when it has the Windows attribute Hidden or System (elsewhere: its
       name starts with a dot), as the library's folder tree skips it (`library.rs`'s
       `hidden_or_system`; this covers `$RECYCLE.BIN` and `System Volume Information`; K-Q31);
       the rule is written again in `catalog_scan.rs` (the library's function is private and
       `library.rs` is not in this task);
     - every entry whose file type is a symbolic link (on Windows also a junction:
       `FileType::is_symlink`, as `library.rs` relies on) is skipped, a link to a file too, so no
       loop is followed;
     - an entry whose name is not valid UTF-8 is skipped (a stored name is a `String`); a skipped
       folder's name goes, lossily converted, into `invalid_name_folders` for the Tasks message;
     - a subfolder that cannot be read is skipped and its path (as stored, below) put in
       `Listing::unreadable_folders`; `root_dir` itself not readable is the function's error;
     - an error **in the middle of** a folder (an `Err` entry from the `read_dir` iterator, or
       `file_type()` failing; the usual sign of a disk being removed) puts that folder in
       `unreadable_folders` too, with what was listed of it kept, so nothing under it is marked
       Missing (point 2; K-Q36); such errors are never skipped silently (no `.flatten()`);
     - a file is kept when `rawstride::is_listed` (`lib.rs`) is true for it: the kinds a folder
       tab shows, never RawStride's own `.pwtmp-` and `.pwbak-` files (K-Q31);
     - a kept file is stamped by `stamp_file` (point 1a); when that fails, the file is left out and
       its folder and name are put in `Listing::unreadable_files` (only that image is then left
       unmarked, point 2);
     - `stop` is checked before each folder; when set, the function returns
       `Err(io::ErrorKind::Interrupted)`.
     It returns `pub struct Listing { pub images: Vec<ListedImage>, pub unreadable_folders:
     Vec<String>, pub invalid_name_folders: Vec<String>, pub unreadable_files: Vec<(String,
     String)> }` with `pub struct ListedImage {
     pub folder: String, pub file_name: String, pub size: i64, pub mtime_ns: i64, pub sidecar:
     Option<(i64, i64)> }` (`Debug, Clone, PartialEq, Eq`); `folder` is the stored form: `root`, and below it the subfolder names joined
     with `\` (`root\2024\05`, or `2024\05` when `root` is empty), with the names as `read_dir`
     gives them (the disk's spelling, T459). `images` is sorted by folder, then file name, with
     `str`'s ordering (K-Q32's path order; SQLite's `BINARY` gives the same). An mtime is
     nanoseconds since 1970-01-01 UTC, negative before it; a value that does not fit `i64` is
     clamped.
  1a. **One file's stamp** (`catalog_scan.rs`, also used by T465 for an import's files):
     `pub fn stamp_file(path: &Path, folder: &str) -> io::Result<ListedImage>`: `folder` is the
     stored form of the file's folder; the size and mtime from `fs::metadata`; for a kind that
     `rawstride_metadata::supports_sidecar`, the sidecar `rawstride_metadata::sidecar_path(path)`
     looked up with `fs::metadata` (Windows finds `a.XMP` too; a case-sensitive folder is not
     covered): absent (`NotFound`) gives `None`; present as a file gives its size and mtime; any
     other error from the sidecar's metadata is this function's error (the image is then left
     unmarked, not read with a wrong stamp). The file name is taken from `path` (not valid UTF-8:
     an `InvalidData` error).
  2. **The plan** (`catalog_scan.rs`):
     `pub fn plan(listing: &Listing, stored: &[rawstride_catalog::StoredStamp], fat: bool,
     full: bool) -> Plan` with `pub struct Plan { pub read: Vec<ListedImage>, pub missing:
     Vec<(String, String)>, pub found: Vec<(String, String)> }` (folder and file name). `stored`
     is the catalog folder's own images, as T460's `Reader::stamps(volume_key, root)` gives them
     (same volume, under `root`); the caller passes nothing else.
     - **read:** a listed image the catalog lacks; or whose size, mtime or sidecar (present or
       not, size, mtime) differs from the stored one; with `full`, every listed image. A stored
       `unreadable` image that has not changed is not read (K-Q35). An image is changed even if
       only its sidecar changed.
     - **missing:** a stored image that is not Missing and not listed, unless its folder is in
       `unreadable_folders` or lies under one (`catalog_volumes::lies_under`; nothing is known
       about it then; K-Q36), or it is itself in `unreadable_files` (only that image).
     - **found:** a stored Missing image that is listed and unchanged, and not in `read`. A
       Missing image that is listed and changed, or every listed image with `full`, goes to `read`
       only (the `Upsert` clears `missing`, T460).
     - **Changed sidecar:** `ListedImage::sidecar` against the stored `(sidecar_size,
       sidecar_mtime_ns)`: both `None` is the same; one `Some` and one `None`, or one of the
       stored two `None`, is a change; two pairs compare as below.
     - With `fat`, two mtimes are the same when they differ by at most 2 seconds (FAT32 keeps
       mtime to 2 s, ADR 0030 §3.5), for the image and the sidecar alike.
     `read` keeps the listing's order; `missing` and `found` are in folder and name order, with
     `str`'s ordering as the listing.
  3. `pub fn is_fat(volume_key: &str) -> bool`: true for a key whose file system part (before
     the `:`, K-Q20) is `FAT` or `FAT32`, ASCII case ignored; exFAT is not FAT here.
- **Tests to add** (in `catalog_scan.rs`'s test module; a temporary folder per test made and
  removed as `catalog_volumes.rs`'s tests do, mtimes set with `File::set_modified`):
  1. A tree with `a.ARW` and `a.xmp`, `b.jpg`, `c.dng` and `c.xmp`, `notes.txt`,
     `b.pwtmp-1a2b.jpg`, a subfolder `2024` with `d.NEF`, and a subfolder `$RECYCLE.BIN` with
     `e.jpg` (on Windows given the Hidden and System attributes with `attrib +h +s`; elsewhere
     named `.hidden`): the listing has `a.ARW` (with sidecar), `b.jpg`, `c.dng` (no sidecar),
     `2024\d.NEF` (no sidecar), in that order, and nothing else; the folders in stored form for a
     `root` of `Photos` and for an empty `root`.
  2. On Windows, a junction made with `cmd /C mklink /J` (as `rawstride-metadata`'s
     `recycle.rs` tests make one; no administrator rights needed), elsewhere a symbolic link made
     with `std::os::unix::fs::symlink`, pointing at the root from inside it, is not followed.
  2a. `stamp_file` of a RAW stand-in with and without its sidecar, and of a JPEG with a `.xmp`
     beside it (no sidecar stamped).
  3. `stop` set before the call gives `Interrupted`.
  4. The plan: new → read; unchanged → nothing; size changed, mtime changed, sidecar appeared,
     sidecar changed, sidecar gone → read; stored and not listed → missing; stored Missing and
     still absent → nothing; Missing and listed unchanged → found; Missing and listed changed →
     read only; unreadable unchanged → nothing; unreadable changed → read; `full` → every listed
     image read, the same missing list as without `full`, and an empty found list.
  5. With `fat`, an mtime 2 s off is unchanged and 3 s off changed, for the image and the
     sidecar; without `fat`, 1 ns off is changed.
  5a. (unit test of the walk's error rule, through a small inner function that takes the
     directory entries as `io::Result`s, so it needs no failing disk) an `Err` entry in the
     middle of a folder puts the folder in `unreadable_folders` and keeps the entries before it.
  6. A stored image in a folder listed in `unreadable_folders`, or in a folder under it, is not
     marked Missing; an image in `unreadable_files` is not marked Missing, while another image
     of the same folder that is gone is.
  7. `is_fat`: `FAT32:1234-ABCD` and `fat:…` true; `exFAT:…` and `NTFS:…` false.
- **Not in this task:** threads, reading images, writing to the catalog (T463); which catalog
  folders are listed, and when (T463, T464).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. `docs/tasks/README.md` rules 1–13. A test that seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-06 | Blocked | Added (ADR 0030 K3, K-Q29–K-Q42 decided by the owner 2026-12-06) |
| 2026-12-06 | Blocked | Cold read: doable with the named files. Changed: files kept by `is_listed` (RawStride's own temporary files left out); hidden or system folders skipped as the library's tree does; links to files skipped too; names not valid UTF-8 skipped; `stamp_file` for one file (used by T465), with the sidecar's lookup and errors said; a file that cannot be stamped leaves only that image unmarked (`unreadable_files`), not its subtree; `stored`'s scope, the sidecar comparison, `full` with Missing images and the sort order said; the junction made with `mklink /J` as `recycle.rs` does; the temporary folder as `catalog_volumes.rs`'s tests. Sonnet kept: the open choices are now settled in the text |
| 2026-12-06 | Open | T461 is Done. |
| 2026-12-06 | Blocked | Chain review: an error in the middle of a folder makes it unreadable (no image under it marked Missing), with test 5a |
| 2026-12-06 | Ready for review | Added catalog listing, file stamps, and incremental and full change plans with nine tests. Owner confirmed that full sends every listed image to read and leaves found empty (point 2). `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state: HEAD 70968f3ec071bd46a560c633ebc63801ce7b27ea`<br>`Tested state: files ba3049b075663fd5b29a80631e7de49c6de16a37ec11cae7e5eada2a2be812f9`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK` |
| 2026-12-06 | Open | Review: a lossy folder name is for display only. An invalid UTF-8 folder name rendered as Bad� collides with a real folder named Bad�. The planner then suppresses Missing for an absent image in the real folder. Keep the display-only names out of the path comparison while retaining them for the Tasks message, and add a regression test with both folders. Test 4 now states the confirmed full re-read behaviour, also recorded in ADR 0030. The reviewer's ordinary `check.ps1` passed with `PW_TESTDATA` set, outside the sandbox with `LC_ALL`, `LC_CTYPE` and `LANG` set to `C`. The tested state matched the row above and stayed unchanged during the run. |
| 2026-12-06 | Ready for review | Kept lossy folder names for reporting without treating them as stored paths. Added a regression test with both folders and verified that the absent image in the valid folder is marked Missing. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state: HEAD 70968f3ec071bd46a560c633ebc63801ce7b27ea`<br>`Tested state: files 94d6600fa04e4ffa27cbcd54b9e1d4fa2768a923aaf484c7568f9f30ad9e3b14`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK` |
| 2026-12-06 | Ready for review | The reviewer approved the correction. The Windows collision regression passed, and T463 now specifies how to report both kinds of folders. The ordinary check passed outside the sandbox with the process locale set to C and PW_TESTDATA set. The tested state matched the row above and stayed unchanged. Test inventory verified: 3,636 passed, 135 ignored, 0 failed and no clippy code warnings. The local Done commit awaits owner authorization to stage after the approval review blocked the index changes. |
| 2026-12-06 | Done | The owner authorized staging and the local commit. The tested state still matches the approved run. ADR 0030 records the full re-read decision, and T463 is Open with the follow-up for the folder notice. |
