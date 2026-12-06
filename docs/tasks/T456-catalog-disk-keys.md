# T456. Catalog: a disk's key and a catalog folder's place (ADR 0030 K2b) — Open

- **Why:** ADR 0030 §3.5 and §5.2: a disk is recognised by its file system's serial number and type
  (K-Q20); a network drive or a disk without a serial cannot hold a catalog folder, and two
  connected disks with one key are a conflict (K-Q21); a catalog folder inside another is refused
  and one above others replaces them (K-Q23). This task gives the shell (T457, T458) plain functions
  for these, tested without a window. Second of four tasks: T455 → T456 → T457 → T458.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/catalog_volumes.rs` (new);
  - `crates/rawstride/src/library.rs` (only `Drive` and `read_drives`, point 1);
  - `crates/rawstride/src/lib.rs` (the module and its `pub use`);
  - `docs/test-inventory.md`.
- **Model:** Opus — FFI (`windows-sys` calls with buffers and `unsafe`).
- **What:**
  1. **A drive's key** (`library.rs`): `Drive` gets `pub volume_key: Option<String>`. `Drive::new`
     keeps its three arguments and sets it to `None` (no code builds a `Drive` with a struct
     literal; every test uses `Drive::new`); `read_drives` sets it for every drive that is
     not `Network`, from the same `GetVolumeInformationW` call it makes today, now also asking for
     the serial number (`lpVolumeSerialNumber`) and the file system's name (a second buffer of
     `MAX_PATH + 1` characters), through point 2's `volume_key`. A network drive is still not read
     (the comment on `read_drives` says why). No other change in `library.rs`; every existing test
     keeps passing.
  2. **The key** (`catalog_volumes.rs`): `pub fn volume_key(file_system: &str, serial: u32) ->
     Option<String>`: `None` when `serial` is 0 or `file_system` is empty after `trim`; otherwise
     the file system's name trimmed and in ASCII upper case (`to_ascii_uppercase`), `:`, and the serial as two groups of four upper-case hex
     digits, high word first: `volume_key("NTFS", 0x1234ABCD)` is `"NTFS:1234-ABCD"`,
     `volume_key("exFAT", 0xBEEF)` is `"EXFAT:0000-BEEF"`.
  3. **A folder's place** (`catalog_volumes.rs`): `pub struct CatalogPlace { pub volume_key:
     String, pub label: Option<String>, pub letter: char, pub path: String }` (`Debug, Clone,
     PartialEq, Eq`) and `pub fn catalog_place(folder: &Path) -> Result<CatalogPlace,
     PlaceRefusal>`, with `pub enum PlaceRefusal { Network, NoKey, NoLetter, Unreadable(String) }`
     (`Debug, Clone, PartialEq, Eq`). On Windows: a path that starts with `\\` (a UNC path) is
     `Network`; otherwise `GetVolumePathNameW` gives the volume's root (its failure:
     `Unreadable` with the OS error's text; its buffer sized as `recycle.rs` does); a root that is not `X:\` (a volume mounted in a
     folder) is `NoLetter`; `GetDriveTypeW` of the root is `Network` when
     `DriveKind::from_drive_type` (`library.rs`) gives `DriveKind::Network` (not the constant
     `DRIVE_REMOTE`, which needs a `windows-sys` feature `rawstride` lacks); then
     `GetVolumeInformationW` of the root gives the serial, file system and label (its failure, for
     example a disk removed meanwhile: `Unreadable`); point 2's `None` is `NoKey`. The path is
     point 4's `relative_path` of the root and the folder (its `None`: `Unreadable`). The label is
     `None` when empty, as `Drive::new` makes it. A path that is not valid UTF-8, or is relative, is
     `Unreadable`. A verbatim path (`\\?\C:\…`) starts with `\\` and is refused as `Network`; the
     folder dialog never gives one (a known limit, said in a comment). Outside
     Windows every folder is `Unreadable("not supported")`. The `unsafe` calls follow `library.rs`'s
     and `rawstride-metadata`'s `recycle.rs` (NUL-terminated wide strings, buffer sizes given, a
     `SAFETY` comment on each).
  4. **Plain path rules** (`catalog_volumes.rs`, no Windows calls, all tested):
     - `pub fn relative_path(volume_root: &str, folder: &str) -> Option<String>`: `folder` with
       `/` turned into `\`, and the root's prefix removed when `folder` starts with it, compared
       with ASCII case ignored (`E:\` and `e:\`); leading and trailing `\` removed; `""` for the
       root itself; `None` when `folder` does not start with the root, or one of its components (split on
       `\`) is `..` or `.`. The rest keeps its case as given.
     - `pub fn lies_under(path: &str, root: &str) -> bool`: the same rule as T455 point 1 (`root`
       is `""`, or equal, or `path` starts with `root` and `\`), byte for byte.
     - `pub enum Nesting { Same, Inside(String), Above(Vec<String>), Separate }` and `pub fn
       nesting(existing: &[(String, String)], new: &(String, String)) -> Nesting` over `(volume
       key, path)` pairs: `Same` when the pair is in `existing`; `Inside(root)` when `new` lies
       under an existing path of the same key (the first such, in `existing`'s order); `Above(paths)`
       when existing paths of the same key lie under `new` (all of them, in `existing`'s order);
       else `Separate`. A path of another key never counts.
     - `pub fn folder_on_letter(letter: char, path: &str) -> PathBuf`: `X:\` joined with `path`
       (`X:\` for `""`).
  5. **Which catalog folders are reachable** (`catalog_volumes.rs`): `pub enum RootState {
     Connected(char), NotConnected, Conflict(Vec<char>), NotFound(char) }` (`Debug, Clone,
     PartialEq, Eq`) and `pub fn root_state(volume_key: &str, path: &str, drives: &[Drive],
     exists: impl Fn(&Path) -> bool) -> RootState`: the drives whose `volume_key` equals the key;
     none: `NotConnected`; two or more: `Conflict` with their letters in order (K-Q21: none is
     used); one, letter `X`: `Connected(X)` if `exists(&folder_on_letter(X, path))`, else
     `NotFound(X)`. `exists` is a parameter so the tests need no disk; the shell passes
     `Path::is_dir`.
  6. **`lib.rs`:** `mod catalog_volumes;` and `pub use` of its public items, as the other modules.
- **Tests to add** (in `catalog_volumes.rs`'s `#[cfg(test)] mod tests`, and in `library.rs`'s only
  where a literal needs the new field):
  1. `volume_key`: the two examples of point 2 (and `" ntfs "` gives `NTFS:…`); serial 0 and an empty file system give `None`.
  2. `relative_path`: `("E:\", "E:\Foto\2024")` gives `Foto\2024`; `("E:\", "e:/Foto/")` gives
     `Foto`; `("E:\", "E:\")` gives `""`; `("E:\", "F:\Foto")` and `("E:\", "E:\Foto\..\x")` give
     `None`.
  3. `lies_under` and `nesting`: `Foto\2024` under `Foto`; `Foto2` not under `Foto`; everything
     under `""`; `nesting` gives each of its four answers, and a same path on another key is
     `Separate`.
  4. `root_state` with made-up `Drive`s (`Drive::new` and `volume_key` set): no drive with the key,
     one (with `exists` true and false), and two drives with one key (`Conflict` with both letters).
  5. `catalog_place` of the system drive's folder `C:\Windows` (read through `std::env::var
     ("SystemRoot")`, skipped when unset) gives a key that `volume_key` could make, the letter
     `SystemRoot` starts with, and path `Windows` (the rest of `SystemRoot` after `X:\`,
     compared with ASCII case ignored); of a missing folder on a drive letter no
     drive has (the first free letter from `read_drives`, skipped if none) gives `Unreadable`.
     Windows only (`#[cfg(windows)]`).
- **Not in this task:** the catalog in the shell (T457); the Settings page and every text the user
  sees (T458); a notice when a disk is connected (K3); disks without a drive letter (refused,
  `NoLetter`; a known limit, K6's questions take it up with This Volume Moved).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests;
  each `unsafe` block has a `SAFETY` comment. No new dependency; the `windows-sys` features
  `rawstride` has (`Win32_Storage_FileSystem`, `Win32_Foundation`) cover the calls; if one more
  is needed, stop and ask. `docs/tasks/README.md` rules 1–12.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-06 | Blocked | Added (ADR 0030 K2, K-Q20–K-Q28 decided by the owner 2026-12-06) |
| 2026-12-06 | Blocked | Cold read: doable with the named files. Changed: the network check through `DriveKind::from_drive_type` (`DRIVE_REMOTE` needs a `windows-sys` feature `rawstride` lacks); no `Drive` struct literals exist; an empty label is `None`; the key's file system trimmed and ASCII upper case; non-UTF-8, relative and verbatim (`\\?\`) paths; `.`/`..` per component; test 5 reads the letter from `SystemRoot` instead of assuming `C` |
| 2026-12-06 | Open | T455 done. |
