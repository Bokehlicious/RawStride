//! The icons of the library's rows (ADR 0017 §6.9, U19-Q8, T398): which icon a drive has, its
//! colour on a row and its shapes, drawn by RawStride's own code (no file, no font). Plain Rust,
//! tested without a window; `main.rs` places and paints them.

use egui::epaint::StrokeKind;
use egui::{Color32, Pos2, Rect, Shape, Stroke, pos2};

use crate::library::DriveKind;
use crate::shell::Palette;

/// The side of the grid the shapes' coordinates are given in.
const GRID: f32 = 16.0;
/// The outlines' width on the grid, and the least width in points.
const STROKE: f32 = 1.3;
const MIN_STROKE: f32 = 1.0;
/// How much of its colour a dimmed icon keeps against the panel.
const DIMMED: f32 = 0.55;

/// An icon of the library's rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryIcon {
    Folder,
    FixedDrive,
    RemovableDrive,
    NetworkDrive,
    OpticalDrive,
}

/// The icon of a drive of `kind`.
pub fn icon_of_drive(kind: DriveKind) -> LibraryIcon {
    match kind {
        DriveKind::Fixed | DriveKind::RamDisk | DriveKind::Unknown => LibraryIcon::FixedDrive,
        DriveKind::Removable => LibraryIcon::RemovableDrive,
        DriveKind::Network => LibraryIcon::NetworkDrive,
        DriveKind::CdRom => LibraryIcon::OpticalDrive,
    }
}

/// The colour of `icon` on a row: `selection_text` on the selected row, otherwise the folders'
/// yellow or the drives' `weak_text`. A `dimmed` row's (a drive without a disk, a folder that no
/// longer exists) is mixed with the panel, not transparent: the shapes meet, and a transparent
/// colour would be seen twice there.
pub fn icon_colour(icon: LibraryIcon, dimmed: bool, selected: bool, colours: &Palette) -> Color32 {
    if selected {
        return colours.selection_text;
    }
    let colour = match icon {
        LibraryIcon::Folder => colours.folder_icon,
        LibraryIcon::FixedDrive
        | LibraryIcon::RemovableDrive
        | LibraryIcon::NetworkDrive
        | LibraryIcon::OpticalDrive => colours.weak_text,
    };
    if dimmed {
        colours.panel.lerp_to_gamma(colour, DIMMED)
    } else {
        colour
    }
}

/// The shapes of `icon` in `square`: outlines in `colour`; only the fixed drive's dot is filled.
pub fn icon_shapes(icon: LibraryIcon, square: Rect, colour: Color32) -> Vec<Shape> {
    let u = square.width() / GRID;
    let stroke = Stroke::new((STROKE * u).max(MIN_STROKE), colour);
    let at = |x: f32, y: f32| pos2(square.left() + x * u, square.top() + y * u);
    let outline = |points: &[(f32, f32)]| {
        let points: Vec<Pos2> = points.iter().map(|&(x, y)| at(x, y)).collect();
        Shape::closed_line(points, stroke)
    };
    let line = |from: Pos2, to: Pos2| Shape::line(vec![from, to], stroke);
    let rounded = |min: Pos2, max: Pos2| {
        Shape::rect_stroke(Rect::from_min_max(min, max), u, stroke, StrokeKind::Middle)
    };
    match icon {
        LibraryIcon::Folder => vec![outline(&[
            (1.5, 4.5),
            (5.5, 4.5),
            (7.0, 6.0),
            (14.5, 6.0),
            (14.5, 13.5),
            (1.5, 13.5),
        ])],
        LibraryIcon::FixedDrive => vec![
            rounded(at(1.5, 5.0), at(14.5, 11.0)),
            Shape::circle_filled(at(12.0, 8.0), 1.45 * u, colour),
        ],
        LibraryIcon::RemovableDrive => vec![
            outline(&[
                (4.0, 1.5),
                (10.0, 1.5),
                (12.5, 4.0),
                (12.5, 14.5),
                (4.0, 14.5),
            ]),
            line(at(6.0, 1.5), at(6.0, 4.5)),
            line(at(8.0, 1.5), at(8.0, 4.5)),
            line(at(10.0, 1.5), at(10.0, 4.5)),
        ],
        LibraryIcon::NetworkDrive => vec![
            rounded(at(1.5, 2.5), at(14.5, 8.5)),
            line(at(8.0, 8.5), at(8.0, 13.5)),
            line(at(3.0, 13.5), at(13.0, 13.5)),
        ],
        LibraryIcon::OpticalDrive => vec![
            Shape::circle_stroke(at(8.0, 8.0), 6.5 * u, stroke),
            Shape::circle_stroke(at(8.0, 8.0), 1.6 * u, stroke),
        ],
    }
}

#[cfg(test)]
mod tests {
    use egui::Vec2;

    use super::*;
    use crate::shell::{Theme, palette_today};

    const ICONS: [LibraryIcon; 5] = [
        LibraryIcon::Folder,
        LibraryIcon::FixedDrive,
        LibraryIcon::RemovableDrive,
        LibraryIcon::NetworkDrive,
        LibraryIcon::OpticalDrive,
    ];

    #[test]
    fn every_icon_draws_inside_its_square_at_100_and_200_percent() {
        for icon in ICONS {
            for side in [16.0, 32.0] {
                for min in [pos2(0.0, 0.0), pos2(100.5, 37.25)] {
                    let square = Rect::from_min_size(min, Vec2::splat(side));
                    let shapes = icon_shapes(icon, square, Color32::WHITE);
                    assert!(!shapes.is_empty(), "{icon:?}");
                    for shape in &shapes {
                        let bounds = shape.visual_bounding_rect();
                        assert!(
                            square.expand(0.01).contains_rect(bounds),
                            "{icon:?}: {bounds:?} is outside {square:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_icons_have_the_sketchs_proportions() {
        let square = Rect::from_min_size(Pos2::ZERO, Vec2::splat(16.0));
        for (icon, min, max, count) in [
            (LibraryIcon::Folder, (0.85, 3.85), (15.15, 14.15), 1),
            (LibraryIcon::FixedDrive, (0.85, 4.35), (15.15, 11.65), 2),
            (LibraryIcon::RemovableDrive, (3.35, 0.85), (13.15, 15.15), 4),
            (LibraryIcon::NetworkDrive, (0.85, 1.85), (15.15, 14.15), 3),
            (LibraryIcon::OpticalDrive, (0.85, 0.85), (15.15, 15.15), 2),
        ] {
            let shapes = icon_shapes(icon, square, Color32::WHITE);
            assert_eq!(shapes.len(), count, "{icon:?}");
            let bounds = shapes.iter().fold(Rect::NOTHING, |bounds, shape| {
                bounds.union(shape.visual_bounding_rect())
            });
            for (got, expected) in [
                (bounds.min.x, min.0),
                (bounds.min.y, min.1),
                (bounds.max.x, max.0),
                (bounds.max.y, max.1),
            ] {
                let difference: f32 = got - expected;
                assert!(difference.abs() <= 0.01, "{icon:?}: {bounds:?}");
            }
        }
    }

    #[test]
    fn icon_colours_follow_the_row() {
        for (theme, folder, dimmed_folder, dimmed_drive) in [
            (
                Theme::Dark,
                Color32::from_rgb(0xc9, 0xb2, 0x6a),
                Color32::from_rgb(123, 110, 70),
                Color32::from_gray(105),
            ),
            (
                Theme::Light,
                Color32::from_rgb(0x87, 0x72, 0x31),
                Color32::from_rgb(183, 172, 136),
                Color32::from_gray(158),
            ),
        ] {
            let p = palette_today(theme);
            for (icon, at_rest, dimmed) in [
                (LibraryIcon::Folder, folder, dimmed_folder),
                (LibraryIcon::FixedDrive, p.weak_text, dimmed_drive),
            ] {
                assert_eq!(icon_colour(icon, false, false, &p), at_rest);
                assert_eq!(icon_colour(icon, true, false, &p), dimmed);
                assert!(icon_colour(icon, true, false, &p).is_opaque());
                assert_eq!(icon_colour(icon, false, true, &p), p.selection_text);
                assert_eq!(icon_colour(icon, true, true, &p), p.selection_text);
            }
        }
    }

    #[test]
    fn icon_of_drive_maps_every_kind() {
        for (kind, icon) in [
            (DriveKind::Fixed, LibraryIcon::FixedDrive),
            (DriveKind::RamDisk, LibraryIcon::FixedDrive),
            (DriveKind::Unknown, LibraryIcon::FixedDrive),
            (DriveKind::Removable, LibraryIcon::RemovableDrive),
            (DriveKind::Network, LibraryIcon::NetworkDrive),
            (DriveKind::CdRom, LibraryIcon::OpticalDrive),
        ] {
            assert_eq!(icon_of_drive(kind), icon, "{kind:?}");
        }
    }
}
