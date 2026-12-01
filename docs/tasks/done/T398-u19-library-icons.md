# T398. ADR 0017 U19 (d): icons for folders and drives in the library — Done

- **Why:** ADR 0017 §6.9, U19-Q8 and U19-Q9 (the owner, 2026-12-01, from the reviewer's sketch;
  U17-Q5). The library's rows have no icons since U17-Q3 waited for this decision. They get
  icons drawn by RawStride's own code: no file, no licence, sharp at every scale. The last of
  four tasks (T395 → T396 → T397 → T398); U19's hand check follows it.
- **What the reviewer checked (2026-12-01, line numbers at e872eb4):**
  - `crates/pw-loupe/src/library.rs`: `DriveKind { Removable, Fixed, Network, CdRom, RamDisk,
    Unknown }` (line 19) from `GetDriveTypeW`; `Drive { letter, kind, label, has_disk }`
    (line 50); `FolderNode { path, text, expandable, expanded, children, key }` (line 91), made
    by `FolderNode::drive(&Drive)` (line 105) and `FolderNode::folder(PathBuf)` (line 117). **A
    node does not keep its drive's kind today.**
  - `crates/pw-loupe/src/main.rs`: `draw_tree` (line 15708): the row height is
    `interact_size.y`, `tree_row_layout(depth, TREE_INDENT, triangle_width)` gives the
    triangle's and the name's x, the widest row widens the tree (`tree_row_width`); a row that
    cannot be expanded (a drive without a disk) and a failed read are drawn in `weak_text`; the
    selected row (the active tab's folder) has the name and triangle in `selection_text` on
    `selection`; a hovered row is filled with `hovered` (`paint_folder_row`). `draw_folder_list`
    (line 15849) draws Favorites and Recent: each row's name is a truncated label laid out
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
- **Model:** Opus — six source files, and the cold read found gaps (README's rule); the text is
  corrected.
- **What:**
  1. **The icon kinds** (`icons.rs`, new; `pub mod icons;` in `lib.rs`, imported in `main.rs` as
     `pw_loupe::icons::{…}`): `pub enum LibraryIcon { Folder, FixedDrive, RemovableDrive,
     NetworkDrive, OpticalDrive }` (`Clone, Copy, Debug, PartialEq, Eq`) and `pub fn
     icon_of_drive(kind: DriveKind) -> LibraryIcon`: `Fixed`, `RamDisk` and `Unknown` →
     `FixedDrive`, `Removable` → `RemovableDrive`, `Network` → `NetworkDrive`, `CdRom` →
     `OpticalDrive`.
  2. **The shapes** (`icons.rs`): `pub fn icon_shapes(icon: LibraryIcon, square: egui::Rect,
     colour: Color32) -> Vec<egui::Shape>`. The shapes are those of the sketch the owner approved
     (RawStride's own, `docs/clean-room.md`): **every icon, the folder too, is an outline** in the
     one colour; nothing is filled except the fixed drive's dot. With `u = square.width() / 16.0`
     and the stroke `(1.3 * u).max(1.0)`, the coordinates are in `u` from the square's top left:
     - `Folder`: `Shape::closed_line` through (1.5, 4.5) (5.5, 4.5) (7, 6) (14.5, 6) (14.5, 13.5)
       (1.5, 13.5);
     - `FixedDrive`: `Shape::rect_stroke` (1.5, 5)–(14.5, 11), corner radius `u`, and
       `Shape::circle_filled` at (12, 8), radius 1.45;
     - `RemovableDrive`: `Shape::closed_line` through (4, 1.5) (10, 1.5) (12.5, 4) (12.5, 14.5)
       (4, 14.5), and three `Shape::line` (6, 1.5)–(6, 4.5), (8, 1.5)–(8, 4.5), (10, 1.5)–(10, 4.5);
     - `NetworkDrive`: `Shape::rect_stroke` (1.5, 2.5)–(14.5, 8.5), corner radius `u`, and two
       `Shape::line` (8, 8.5)–(8, 13.5) and (3, 13.5)–(13, 13.5);
     - `OpticalDrive`: two `Shape::circle_stroke` at (8, 8), radius 6.5 and 1.6.

     The rectangles' strokes are `StrokeKind::Middle`, as the paths' are.
  3. **The colours** (U19-Q8): `Palette` gets `pub folder_icon: Color32` (with a doc comment)
     after `field_border`: `Color32::from_rgb(0xc9, 0xb2, 0x6a)` in the dark theme and
     `Color32::from_rgb(0x87, 0x72, 0x31)` in the light theme (approved by the owner,
     2026-12-01). `pub fn icon_colour(icon: LibraryIcon, dimmed: bool, selected: bool, colours:
     &Palette) -> Color32` (`icons.rs`):
     - `selected`: `selection_text`, every icon (approved by the owner, 2026-12-01: neither colour
       reaches 3:1 on the light theme's selection);
     - otherwise `folder_icon` for `Folder` and `weak_text` for a drive; `dimmed` (a drive without
       a disk, a favourite or recent folder that no longer exists) gives
       `colours.panel.lerp_to_gamma(that, 0.55)`: the sketch's 55 %, and opaque, since the shapes
       meet and a half transparent colour would be seen twice there (a dimmed row is never
       shaded, so its background is `panel`).
     `backgrounds_and_text_are_neutral_greys` does not get `folder_icon`; `Palette`'s own doc
     comment says that the folders' yellow is the exception to its sentence on the accent.
  4. **The drive's kind on its node** (`library.rs`): `FolderNode` gets `pub drive:
     Option<DriveKind>`, `Some(drive.kind)` from `FolderNode::drive` and `None` from
     `FolderNode::folder`.
  5. **The place of the icon** (`main.rs`): `const ICON_GAP: f32 = 8.0` (the sketch's) and `fn
     icon_and_name_x(left: f32, row: egui::Rect) -> (egui::Rect, f32)`: the square, of side
     `row.height() - 4.0` (16 points at today's `interact_size`), its left at `left` and
     vertically centred in `row`; and the name's x, the square's right plus `ICON_GAP`.
     `tree_row_layout`, `tree_row_width` and `TREE_INDENT` stay as they are.
     **The tree** (`draw_tree`): a folder row's icon has its left where the name starts today
     (`rect.left() + name_x`), the name is drawn at the name's x, and the row's width for
     `tree_row_width` includes both. The icon is `node.drive.map_or(LibraryIcon::Folder,
     icon_of_drive)`, on a row that is not `expandable` dimmed (that branch returns early and
     draws its icon too). A failed read's line has no icon, and its text and width start at
     `name_x` as today.
  6. **Favorites and Recent** (`draw_folder_list`): each row has the `Folder` icon, also an entry
     that is a drive's root (U17-Q3), with its left at `rect.left() + 4.0`, dimmed when the folder
     no longer exists; the name's child `Ui` gets a `max_rect` that is `rect` with its left moved
     to the name's x (28 points in, never past `rect.right()`), so the truncation fits the row.
     **In both:** the icon is painted after the row's fill (`paint_folder_row`) and before the
     focus outline. It is only painted: no `interact`, hover text or `widget_info` of its own; the
     rows' and triangles' click areas, outlines, accessible names and roles stay. The doc comments
     of `draw_tree` and `draw_folder_list` name the icons.
  7. **The contrast pairs** (`non_text_pairs`): `("folder icon on panel", p.folder_icon,
     p.panel)`, `("folder icon on a hovered row", p.folder_icon, p.hovered)`,
     `("drive icon on panel", p.weak_text, p.panel)`, `("drive icon on a hovered row",
     p.weak_text, p.hovered)`, `("icon on the selected row", p.selection_text, p.selection)`.
     The limit stays 3:1. The dimmed icons have no pair, as dimmed text has none.
  8. **The lab**: `values_text` writes `dark.folder_icon` and `light.folder_icon` after each
     theme's `field_border` (42 lines with T395's and T396's), and `draw_style_lab` lists
     `folder_icon` after `field_border`.
- **Tests to add:**
  - `every_icon_draws_inside_its_square_at_100_and_200_percent` (`icons.rs`): for every
    `LibraryIcon`, squares of side 16.0 and 32.0 (100 % and 200 %) at (0, 0) and (100.5, 37.25):
    the list is not empty and `square.expand(0.01)` contains every shape's
    `visual_bounding_rect()`;
  - `the_icons_have_the_sketchs_proportions` (`icons.rs`): at side 16.0 at (0, 0), the union of the
    shapes' `visual_bounding_rect()` is, within 0.01: `Folder` (0.85, 3.85)–(15.15, 14.15),
    `FixedDrive` (0.85, 4.35)–(15.15, 11.65), `RemovableDrive` (3.35, 0.85)–(13.15, 15.15),
    `NetworkDrive` (0.85, 1.85)–(15.15, 14.15), `OpticalDrive` (0.85, 0.85)–(15.15, 15.15); and
    the numbers of shapes are 1, 2, 4, 3 and 2;
  - `icon_colours_follow_the_row` (`icons.rs`): in both themes, `Folder` and `FixedDrive`: at rest,
    dimmed and selected as in point 3, and the dimmed colours are opaque;
  - `icon_and_name_x_follow_the_row` (`main.rs`): a row 20 points high, its top at 10: lefts 14, 26
    and 50 give a 16 × 16 square with its top at 12 and that left, and the names' x 38, 50 and 74;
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
  Then U19's hand check by the owner (the icons beside the sketch, the space to the
  name, a drive without a disk and a folder not found, the selected row), in both themes, at 100 % and, if the owner can set it,
  200 % Windows scaling (U19-Q9).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added after U19's questions (ADR 0017 §6.9). Waits for T397 and its cold read |
| 2026-12-01 | Blocked | The owner approved the light theme's folder yellow `#877231` and the selected row's icons in `selection_text` (point 3); written into ADR 0017 U19-Q8 |
| 2026-12-01 | Open | Cold read (at e872eb4): the files, claims and contrasts are right, two line numbers moved. Corrected: the shapes were not determined and said a filled folder and a light dot; the owner sent the approved sketch (every icon an outline, the card with contacts), whose coordinates, stroke, 8-point gap and 55 % dimming are now in the text (ADR 0017 U19-Q8); the dimmed colour is opaque (half transparent shapes that meet blend twice); `tree_row_layout` stays (an existing test holds it) and `icon_and_name_x` and `icon_colour` are added with tests; the failed line's and the lists' x, a drive's root in the lists, the drawing order, no interaction of the icon's own, the module's export, derives and doc comments stated. Not followed: skipping icons outside the view (a cost of a few shapes; the rows are not skipped either). Model Opus unchanged. T397 is Done and looked at. Status Open |
| 2026-12-01 | Ready for review | `icons.rs` (new): `LibraryIcon`, `icon_of_drive`, `icon_colour`, `icon_shapes`; `lib.rs`: `pub mod icons`. `library.rs`: `FolderNode::drive`. `shell.rs`: `Palette::folder_icon` in both themes, the palette's doc comment, the five pairs. `style_lab.rs`: `folder_icon` in `values_text`, its test as the task says (42 lines). `main.rs`: `ICON_GAP`, `icon_and_name_x`, the icons in `draw_tree` and `draw_folder_list` and their doc comments, `folder_icon` in `draw_style_lab`. The seven tests as written; `icon_colours_follow_the_row` holds the dimmed colours as numbers. `test-inventory.md`: counts and description. `check.ps1`: Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD c8b4ca4fd83742c6edbc31f03cd9532dc2a7963e; Tested state: files ba0bf74a42d2eaf35b65f323893d53607e18d2c8d6402c1551ed7060f2b9baf2; unchanged during the run. Summary: cargo fmt --all --check: OK; personal data: OK; cargo audit: OK; cargo test --workspace: OK; cargo clippy --workspace --all-targets: OK (3282 passed, 0 failed, 122 ignored). No ignored run (none added). The program was not started; the painting has no unit test. Left: U19's hand check |
| 2026-12-01 | Done | Reviewed: the diff against every point of What and the seven tests; no findings. Only the task's files are changed. A drive without a disk is never the selected row (`selected` needs `expandable`), so its dimmed icon is always on `panel`; a folder not found has no hover fill. `check.ps1` by the reviewer: Mode: ordinary; PW_TESTDATA: set; the same `HEAD` and `files` as above, unchanged during the run; all OK (3282 passed, 0 failed, 122 ignored); no code warnings (only the failed hard links). No ignored run (none added). CHANGELOG.md: one line. Left: U19's hand check by the owner (the plan's U19 row); that the painting has no unit test is in `test-inventory.md` |
