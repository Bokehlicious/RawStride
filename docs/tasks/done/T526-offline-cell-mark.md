# T526. An offline image's cell: the Offline mark over the stored thumbnail — Done

- **Why:** ADR 0030 K-Q90 and K-Q109 (owner, 2026-12-09 and 2026-12-11). T525 lists the images of
  disks not connected and shows their stored thumbnail. This task, the third of chain 1, marks
  them: the contact sheet's cell and the filmstrip's cell draw "Offline" over the stored
  thumbnail, as a Missing image's cell draws "Missing", and the contact sheet names the image's
  folder from the catalog's own folder (the filmstrip shows no folder name, as today). The
  filmstrip is drawn only in the loupe, and the loupe on an offline image is T527's: between the
  two tasks the strip's cells can be seen but the loupe on such an image is not defined.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/catalog_tab.rs`, `crates/rawstride/src/tabs.rs`,
  `crates/rawstride/src/catalog_text.rs`, `crates/rawstride/src/lib.rs` (exports only),
  `docs/test-inventory.md`.
- **Model:** Opus — it changes the signature of the cell drawing that the grid and the filmstrip
  share.
- **Looks like:** the Missing mark of a cell: `paint_cell` (near 18484) and `cell_picture`
  (near 18463) draw an image marked Missing with the stored thumbnail and `missing_cell_text()` on
  a dark band; an offline cell is drawn the same way with `offline_cell_text()` in the same place
  and on the same band.
- **What:**
  1. **A mark kind.** `paint_cell` and `cell_picture` take, in place of the `missing: bool`, a
     small enum `#[derive(Clone, Copy, Debug, PartialEq, Eq)] enum CellMark { None, Missing,
     Offline }` in `main.rs` near `cell_picture` (`CellState` is in `thumbs.rs` and stays).
     `paint_cell` already has many arguments; the enum replaces one, it adds none.
     `cell_picture` returns `(Option<T>, CellMark)` in place of `(Option<T>, bool)`, and
     `paint_cell` picks the text by a `match`: `missing_cell_text()` for `Missing`,
     `offline_cell_text()` for `Offline`, nothing for `None`. For `Offline`, `cell_picture`
     ignores `state` and the file's texture: it returns the stored texture only; with no stored
     thumbnail (K-Q109) the cell shows the mark over the plain square. `offline_cell_text()` is in
     `catalog_text.rs` ("Offline"), exported in `lib.rs` and imported in `main.rs` (near 79).
  2. **Where the mark comes from.** The contact sheet (`draw_grid`, `missing` near 7809–7811) and
     the filmstrip (the `cells` tuple near 10897, its destructuring near 10947 and `missing` near
     10980) pass `Offline` when `search.is_offline(path)` (T525), `Missing` when
     `search.missing.contains(path)`, else `None`; the order is Offline, then Missing, so an
     image is never both. The filmstrip's tuple holds the mark in place of the bool (and `*missing`
     near 10982 follows). The filmstrip asks for stored thumbnails only while `thumbnail_gate`
     says Run; the report says what the gate gives for an offline current image (T527 settles
     it for the loupe).
  3. **The folder's name under the file name (`catalog_tab.rs`, `folder_labels`).**
     `folder_labels(paths: &[PathBuf])` cannot see `known`, and it is called (near `tabs.rs` 142)
     before `catalog.known` is set (near 149): it gets a second argument, the offline images'
     catalog folders (`&HashMap<PathBuf, String>`, built from `files.known` for the paths in `files.offline`), and the call, the export
     in `lib.rs` (near 111) and the test near `catalog_tab.rs` 269-285 follow. For an offline
     path the label is made from that folder (its last components, as `list_names` does for
     connected ones, so `Archive\2019` and `Backup\2019` are told apart), never from the made-up
     path. A disk's top has no label (a connected image there shows the drive name; an offline one
     has no letter to show). The same folder name on two disks not connected is not told apart:
     the catalog's `known` holds no disk name. That limit is noted in the log for
     `known-limits.md`.
  4. **No other change.** Selection, hover, rating stars, the label pill, the rejected dimming and
     the edit marks of a cell are drawn as for a connected image; an offline image has no edit
     marks (nothing is read for it). The hover buttons of a grid cell (rotate, metadata, preview)
     are drawn as today; the refusals of rotate and Metadata are T529's (Preview only switches to the loupe, T527's).
- **Existing tests whose expectations change** (rule 5 allows it here, only for these): the four
  `cell_picture` unit tests near `main.rs` 21329–21370 (`false`/`true` become `CellMark::None`
  and `CellMark::Missing`), the call near 28391–28398 (`search.missing.contains(&path)` becomes
  the mark), the `folder_labels` test near `catalog_tab.rs` 269–285 (the second argument).
  Each is named in the report.
- **Tests to add:**
  - `cell_picture` unit tests: `Ready` + `Offline` + a file texture + a stored one gives
    `(stored, Offline)`; with no stored one `(None, Offline)`; `Missing` and `None` as before;
  - `offline_cell_text()` is "Offline" (beside the test of `missing_cell_text`);
  - the shapes of an offline cell in the contact sheet and in the filmstrip, with a stored
    thumbnail put into `stored_textures` by the test (or from a catalog fixture on a
    disconnected disk): its rectangle as in a Missing cell, the offline text on the dark band, no
    file texture even when one is in the cache; with no stored thumbnail: the square and the text;
  - a path in both `offline` and `missing` is drawn Offline (the order), a Missing cell still
    draws "Missing" and a connected cell neither;
  - `folder_labels`: an offline `Archive\2019` is "2019", a disk's top has none, and offline
    `Archive\2019` and `Backup\2019` are told apart; connected labels are unchanged;
  - a selected, hovered and rated offline cell draws the frame, hover fill and stars as a
    connected one (compare the shapes);
  - a mixed tab (connected and offline) keeps its order: the cells' paths in the order of
    `tab.files`.
- **Not in this task:** the loupe, the inspector and the compare view (T527, T528), refusing commands
  (T529).
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–14 (no egui default widget; the text is made by a
  function in `catalog_text.rs`; English).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Blocked | Added (K-Q90, K-Q109); waits for T525, its cold read and the chain review |
| 2026-12-11 | Blocked | Cold read (fresh agent): doable once fixed. Fixed in the text: `CellState` is in `thumbs.rs` (CellMark goes beside `cell_picture`); `cell_picture`'s return type and the derives; `folder_labels` gets a second argument (it runs before `known` is set) and its disk-top and two-disk behaviour is settled; the existing `cell_picture` tests and the `folder_labels` test are named as changed; the filmstrip shows no folder name (the Why says so); the hover buttons are T529's; tests added for `cell_picture` with `Offline`, `offline_cell_text`, the Offline-before-Missing order. **Leftover for `known-limits.md` when the chain is done:** the same folder name on two disks not connected is not told apart in the contact sheet's folder label |
| 2026-12-11 | Blocked | Chain review (fresh agent): the refusals of rotate and Metadata are T529's, Preview is T527's; the new argument of `folder_labels` is built from `files.known` for the paths in `offline`; the tests use `run_query_with(.., true)` (T525's switch is off for the program until T529)
| 2026-12-12 | Open | T525 is Done; the cold read and the chain review are noted above. Set Open |
| 2026-12-12 | Ready for review | The contact sheet and filmstrip draw Offline with the stored thumbnail or the plain cell, with Offline taking precedence over Missing. Contact-sheet folder labels use catalog folders for offline images. **Leftover for `known-limits.md`:** the same folder on disconnected disks has the same label. The current offline image gives the filmstrip gate Pause while preparing and Run after the preview decode returns Error. Ordinary `check.ps1` passed. Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 4ee267f7385ea51593746f6e96bd0e31624a9d87<br>Tested state: files 32bdbfde906a33c3ddc42cb2b626f83de1c41e74e597239681d5364b8d95a5ca<br>Tested state at end:<br>Tested state: HEAD 4ee267f7385ea51593746f6e96bd0e31624a9d87<br>Tested state: files 32bdbfde906a33c3ddc42cb2b626f83de1c41e74e597239681d5364b8d95a5ca<br>Tested state: unchanged during the run |
| 2026-12-12 | Done | Review (reviewer): the diff follows points 1–4 and only the named files changed; the existing tests changed are the ones the task names. `CellMark::for_path` is the one place that decides the mark, for the contact sheet and the filmstrip, Offline before Missing. The mark is drawn by the same `cell_text` call as Missing, so band, place and text size are the same (Looks like). `.\tools\check.ps1` run again by the reviewer: all seven steps OK, 4088 passed, 0 failed, 139 ignored, no clippy warnings, `Tested state: unchanged during the run` (HEAD 4ee267f, files 32bdbfde…, the same code as the agent's run). No extra code review (one crate, five code files). **Found in the review, accepted as a limit:** `list_names` leaves a folder without a parent out of the comparison, so an offline `2019` at a disk's top and an offline `Backup\2019` are both "2019"; an offline and a connected folder of the same name are not compared either (the task keeps connected labels unchanged). Both, and the same folder on two disks, → `known-limits.md`, "Searching and filtering in a catalog tab". The filmstrip gate for an offline current image is T527's. Switched off for the user until T529, so no `CHANGELOG.md` line and no hand check. T527 set Open |
