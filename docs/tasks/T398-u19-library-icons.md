# T398. ADR 0017 U19 (d): icons for folders and drives in the library — Blocked

- **Why:** ADR 0017 §6.9, U19-Q8 and U19-Q9 (the owner, 2026-12-01, from the reviewer's sketch;
  U17-Q5). The library's rows have no icons since U17-Q3 waited for this decision. They get
  icons drawn by RawStride's own code: no file, no licence, sharp at every scale. The last of
  four tasks (T395 → T396 → T397 → T398); U19's hand check follows it.
- **What the reviewer checked (2026-12-01, a code read before T395; line numbers will move a
  little):**
  - `crates/pw-loupe/src/library.rs`: `DriveKind { Removable, Fixed, Network, CdRom, RamDisk,
    Unknown }` (line 19) from `GetDriveTypeW`; `Drive { letter, kind, label, has_disk }`
    (line 50); `FolderNode { path, text, expandable, expanded, children, key }` (line 91), made
    by `FolderNode::drive(&Drive)` (line 105) and `FolderNode::folder(PathBuf)` (line 117). **A
    node does not keep its drive's kind today.**
  - `crates/pw-loupe/src/main.rs`: `draw_tree` (about line 15571): the row height is
    `interact_size.y`, `tree_row_layout(depth, TREE_INDENT, triangle_width)` gives the
    triangle's and the name's x, the widest row widens the tree (`tree_row_width`); a row that
    cannot be expanded (a drive without a disk) and a failed read are drawn in `weak_text`; the
    selected row (the active tab's folder) has the name and triangle in `selection_text` on
    `selection`; a hovered row is filled with `hovered` (`paint_folder_row`). `draw_folder_list`
    (about line 15712) draws Favorites and Recent: each row's name is a truncated label laid out
    in a child `Ui` over the whole row, `weak_text` when the folder no longer exists; no row is
    ever selected there.
  - `crates/pw-loupe/src/shell.rs`: `Palette` (with T395's `field_border`), `palette_today`,
    `non_text_pairs`; `style_lab.rs`'s `values_text` and `main.rs`'s `draw_style_lab` list every
    palette field.
  - Contrast (the reviewer, 2026-12-01, with T395's palette): `#c9b26a` on `dark.panel` 8.3:1, on
    `dark.hovered` 5.8:1, on `dark.selection` 3.1:1; the proposed light yellow `#877231` on
    `light.panel` 4.2:1, on `light.hovered` 3.2:1, on `light.selection` 1.3:1; `weak_text` on
    `selection` 2.7:1 (dark) and 1.2:1 (light).
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/icons.rs` (new),
  `crates/pw-loupe/src/lib.rs`, `crates/pw-loupe/src/library.rs`, `crates/pw-loupe/src/shell.rs`,
  `crates/pw-loupe/src/style_lab.rs`, `crates/pw-loupe/src/main.rs`, `docs/test-inventory.md`
  (rule 12), and this task's own file (status and log).
- **Model:** Opus — a new drawing module of five shapes, six files, and the tree's row layout.
- **What:**
  1. **The icon kinds** (`icons.rs`, new): `pub enum LibraryIcon { Folder, FixedDrive,
     RemovableDrive, NetworkDrive, OpticalDrive }` and `pub fn icon_of_drive(kind: DriveKind) ->
     LibraryIcon`: `Fixed`, `RamDisk` and `Unknown` → `FixedDrive`, `Removable` →
     `RemovableDrive`, `Network` → `NetworkDrive`, `CdRom` → `OpticalDrive`.
  2. **The shapes** (`icons.rs`): `pub fn icon_shapes(icon: LibraryIcon, square: egui::Rect,
     colour: Color32) -> Vec<egui::Shape>`, plain egui shapes (rectangles, lines, circles, paths)
     sized from `square`'s side, with stroke widths of at least 1.0 and every shape inside
     `square`. As in the reviewer's sketch: a **folder** with a tab on its top left, filled; a
     **fixed drive** a wide flat box with a small light dot on its right; a **removable drive or
     card** a card with a cut corner; a **network drive** a flat box over a short line and a
     small bar (the network link); an **optical drive** a circle with a smaller circle in its
     centre. One colour each; the shapes are RawStride's own (`docs/clean-room.md`).
  3. **The colours** (U19-Q8): `Palette` gets `pub folder_icon: Color32` after `field_border`:
     `Color32::from_rgb(0xc9, 0xb2, 0x6a)` in the dark theme and
     `Color32::from_rgb(0x87, 0x72, 0x31)` in the light theme (approved by the owner,
     2026-12-01). Drives are drawn in `weak_text`, folders in `folder_icon`. On
     a dimmed row (a drive without a disk, a favourite or recent folder that no longer exists)
     the icon's colour is `gamma_multiply(0.5)` of it. On the selected row every icon is drawn
     in `selection_text`, like the name and the triangle (approved by the owner, 2026-12-01:
     neither colour reaches 3:1 on the light theme's selection).
  4. **The drive's kind on its node** (`library.rs`): `FolderNode` gets `pub drive:
     Option<DriveKind>`, `Some(drive.kind)` from `FolderNode::drive` and `None` from
     `FolderNode::folder`.
  5. **The tree** (`draw_tree`): each folder row gets its icon in a square of side
     `height - 4.0` (16 points at today's `interact_size`), placed where the name starts today
     (`name_x`, vertically centred), and the name moves right by the square's side plus 4.0;
     the row's width for `tree_row_width` includes it. A drive (depth 0, `drive` is `Some`)
     gets `icon_of_drive`, every other folder `Folder`. A failed read's line gets no icon.
  6. **Favorites and Recent** (`draw_folder_list`): each row gets the `Folder` icon in the same
     square at the row's left (plus 4.0), and the name's child `Ui` starts after it (the square
     plus 4.0), so the truncation still fits the row.
  7. **The contrast pairs** (`non_text_pairs`): `("folder icon on panel", p.folder_icon,
     p.panel)`, `("folder icon on a hovered row", p.folder_icon, p.hovered)`,
     `("drive icon on panel", p.weak_text, p.panel)`, `("drive icon on a hovered row",
     p.weak_text, p.hovered)`, `("icon on the selected row", p.selection_text, p.selection)`.
     The limit stays 3:1.
  8. **The lab**: `values_text` writes `dark.folder_icon` and `light.folder_icon` after each
     theme's `field_border` (42 lines with T395's and T396's), and `draw_style_lab` lists
     `folder_icon` after `field_border`.
- **Tests to add:**
  - `every_icon_draws_inside_its_square_at_100_and_200_percent` (`icons.rs`): for every
    `LibraryIcon`, squares of side 16.0 and 32.0 (100 % and 200 %) at two positions, every
    shape's `visual_bounding_rect()` lies inside the square (a tolerance of 0.01), and the list
    is not empty;
  - `icon_of_drive_maps_every_kind` (`icons.rs`): all six `DriveKind`s as in point 1;
  - `a_drive_node_keeps_its_kind_and_a_folder_has_none` (`library.rs`): a tree from two drives
    of different kinds, expanded with a test `read`, has `drive` `Some(kind)` on the roots and
    `None` on the folders under them;
  - `the_folder_icon_has_the_owners_yellow` (`shell.rs`): both values of point 3; the pairs of
    point 7 are in `non_text_pairs` of both themes (the existing contrast test holds them to
    3:1);
  - **an existing test this task changes, as written here and no further:**
    `values_text_writes_every_value_as_rust` expects 42 lines and
    `dark.folder_icon: Color32::from_rgb(0xc9, 0xb2, 0x6a)`. If an existing test of
    `FolderNode` compares whole nodes and fails only on the new field, stop and ask.
- **Not in this task:** This PC and the Desktop (U17-Q4, postponed with U17-Q6 and U17-Q7);
  icons in the command bar (it keeps text buttons, U19-Q8); any other row or list;
  `CHANGELOG.md`.
- **Rules:** `docs/tasks/README.md` rules 1–13. No new dependency, no file of icons and no font.
  No user-visible text is added.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  Then U19's hand check by the owner, in both themes, at 100 % and, if the owner can set it,
  200 % Windows scaling (U19-Q9).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added after U19's questions (ADR 0017 §6.9). Waits for T397 and its cold read |
| 2026-12-01 | Blocked | The owner approved the light theme's folder yellow `#877231` and the selected row's icons in `selection_text` (point 3); written into ADR 0017 U19-Q8 |
