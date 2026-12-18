# T603. ADR 0030 K9: `TabFiles`, a tab's image list stored compactly — Open

- **Why:** ADR 0030 §5.8 (owner, 2026-12-18): a catalog tab identifies its images by path, stored
  compactly: each folder's path once, and per image its folder and file name, so 500,000 hits stay
  within K-Q126's 100 MB (estimated 25–40 MB, measured in T608). This task makes the type only, with
  its tests; T604 and T605 put it into `Tab`. Chain: T602 → T603 (this task) → T604 → … → T613.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/tab_files.rs` (new),
  `crates/rawstride/src/lib.rs` (the module and its export), `docs/test-inventory.md`.
- **Model:** Sonnet — one new module with its API and tests given, no other code changed.
- **What:**
  1. `pub struct TabFiles` (`Clone`, `Debug`, `Default`) in a new module `tab_files.rs`: a folder
     table (each distinct parent folder once, as a `PathBuf`, with a `HashMap` from folder to its
     index for interning), and per image, in list order, its folder's index (`u32`) and its file
     name (`Box<OsStr>`). An image whose path has no parent has the empty folder; a path without a
     file name (`C:\`, `..`) is stored whole as the name with the empty folder, and `path(i)` gives
     it back unchanged. Equality of two paths is `Path`'s (component-wise), as `Vec<PathBuf>`'s is
     today; `to_vec` may give a folder in the spelling first seen. **`PartialEq` is written by
     hand:** equal `len()` and each `path(i)` equal under `Path` equality; the folder table is not
     compared.
  2. `pub struct TooManyFiles` (unit; `Clone`, `Copy`, `Debug`, `PartialEq`, `Eq`, `Display`,
     `std::error::Error`), exported from `lib.rs` with `TabFiles`: more than `u32::MAX` images or
     folders, refused without changing anything. Building and reading, every one without a panic
     path (`AGENTS.md` §3):
     - `from_paths(Vec<PathBuf>) -> Result<Self, TooManyFiles>`, and `TabFiles::new()`;
     - `len()`, `is_empty()`;
     - `path(i) -> Option<PathBuf>` (the folder joined with the name);
     - `file_name(i) -> Option<&OsStr>` and `folder(i) -> Option<&Path>`, without building a path;
     - `iter()` yielding owned `PathBuf`s in order, and `iter_parts()` yielding `(&Path, &OsStr)`;
     - `position(&Path) -> Option<usize>` and `contains(&Path) -> bool`, **not a scan of the whole
       list**: the folder is looked up, then only that folder's images are searched (keep per
       folder the indexes of its images as `u32`, rebuilt after a change that moves indexes); the
       search within one folder is linear, which is accepted. A path that occurs twice gives the
       smallest index, as `Vec::iter().position` does;
     - `to_vec() -> Vec<PathBuf>`;
     - `heap_bytes() -> usize`: the capacities of its vectors, strings and maps, for T608's
       measurement; its doc comment says it leaves out the allocator's overhead per allocation, so
       it is a lower bound (T608 also measures the working set).
  3. Changing, each keeping `position` right afterwards and none with a panic path:
     - `push(PathBuf)` and `extend(impl IntoIterator<Item = PathBuf>)` (inherent, not the `Extend`
       trait) return `Result<(), TooManyFiles>`; `insert(i, PathBuf)` returns
       `Result<bool, TooManyFiles>`, `Ok(false)` with nothing changed when `i > len`;
     - `remove(i) -> Option<PathBuf>`, `retain(|&Path| -> bool)`, `reverse()`, `clear()`;
     - `set(i, PathBuf) -> Result<bool, TooManyFiles>` (an image renamed or moved in place),
       `Ok(false)` for `i >= len`;
     - `set_folder(folder index, PathBuf) -> bool` (every image of one folder gets a new folder
       path, for a disk with another letter, T606), `false` for an unknown index. If the new path
       is already another folder of the table, that folder's images and the moved ones share the
       existing index (merged), and `position` stays right;
     - `folder_index(i) -> Option<u32>` reads an image's folder index.
     A folder no image uses any more may stay in the table.
  4. T604's `FileList` covers today's `files.get(i)`, `first()` and `last()` with `path(i)`,
     `path(0)` and `path(len - 1)`; nothing here returns `&PathBuf`.
- **Tests to add:** in `tab_files.rs`:
  - `from_paths` then `to_vec` gives the same paths in the same order under `Path` equality,
    folders shared (two images of one folder: one folder in the table);
  - `path`, `file_name`, `folder`, `position` and `contains` for present and absent paths; forward
    and back slashes for ordinary paths only (inside `\\?\` a `/` is not a separator); a path
    without a parent; a path without a file name; an offline path of the form
    `\\?\RawStrideOffline\…` (`offline_image_path` in `catalog_tab.rs`); a path listed twice gives
    the smaller index;
  - after `insert`, `remove`, `retain`, `reverse`, `set` and `set_folder` (also onto an existing
    folder), `position` of every image (all distinct) equals its index in `to_vec()`; the
    out-of-range calls return `false`/`None` and change nothing;
  - two `TabFiles` with the same paths built in different ways are equal;
  - 500,000 made-up paths in 5,000 folders, names like `DSC01234.ARW`: `heap_bytes()` is below
    40 MB and `position` of the last image answers (no timing asserted).
- **Not in this task:** any use of `TabFiles` outside its module (T604, T605); the catalog part of
  each image (T606).
- **Rules:** `docs/tasks/README.md`, `AGENTS.md` §3. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, §5.8's paths stored compactly); waits for T602 |
| 2026-12-18 | Blocked | Cold read: `TooManyFiles` defined; every changing method's result and out-of-range answer given; `PartialEq` by hand; `set_folder` onto an existing folder merges; a path without a file name; duplicates give the smallest index; slashes only outside `\\?\`; `heap_bytes` a lower bound; Sonnet kept now that no design choice is left |
| 2026-12-18 | Open | T602 Done; the chain review is in T602's log |
