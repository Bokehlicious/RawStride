//! The Style Lab (ADR 0017 §6.8, U18, T378): colours, shapes and spacing tried while the program
//! runs, in a debug build only. Nothing is saved; the chosen values are copied as text.
//!
//! A release build has only the value types, [`apply_shapes`] (the shapes and spacing the program
//! ships, U19-Q4), [`palette_from`], [`image_area_from`] and a [`current`] that is always `None`.

use egui::{Vec2, vec2};

use crate::shell::image_area::ImageAreaColours;
use crate::shell::{Palette, Theme, palette_today};

#[cfg(debug_assertions)]
use egui::Color32;
#[cfg(debug_assertions)]
use std::sync::RwLock;

/// Every value the lab can change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabValues {
    pub dark: Palette,
    pub light: Palette,
    pub image: ImageAreaColours,
    /// The corner radius of buttons, lists and fields (egui's `inactive`, `hovered`, `active`
    /// and `open`).
    pub corner_radius: u8,
    /// The border width of those widgets and of the separators.
    pub border_width: f32,
    /// The frame width of a marked and of the current cell.
    pub marked_width: f32,
    pub item_spacing: Vec2,
    pub button_padding: Vec2,
}

impl Default for LabValues {
    /// Today's values, so the program looks the same until a control is moved.
    fn default() -> Self {
        Self {
            dark: palette_today(Theme::Dark),
            light: palette_today(Theme::Light),
            image: ImageAreaColours::today(),
            corner_radius: 4,
            border_width: 1.0,
            marked_width: 3.0,
            item_spacing: vec2(8.0, 6.0),
            button_padding: vec2(10.0, 5.0),
        }
    }
}

/// The palette of `theme`: the lab's when it holds values, otherwise today's.
pub fn palette_from(theme: Theme, lab: Option<&LabValues>) -> Palette {
    match (lab, theme) {
        (Some(lab), Theme::Dark) => lab.dark,
        (Some(lab), Theme::Light) => lab.light,
        (None, _) => palette_today(theme),
    }
}

/// The image area's colours: the lab's when it holds values, otherwise today's.
pub fn image_area_from(lab: Option<&LabValues>) -> ImageAreaColours {
    lab.map_or(ImageAreaColours::today(), |lab| lab.image)
}

/// The lab's corner radius, border width and spacing set in `style`. Only the four widget
/// states' radius and border, the separators' border width and the two spacings; the colours
/// come through [`palette_from`].
pub fn apply_shapes(style: &mut egui::Style, lab: &LabValues) {
    let widgets = &mut style.visuals.widgets;
    for state in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        state.corner_radius = egui::CornerRadius::same(lab.corner_radius);
        state.bg_stroke.width = lab.border_width;
    }
    widgets.noninteractive.bg_stroke.width = lab.border_width;
    style.spacing.item_spacing = lab.item_spacing;
    style.spacing.button_padding = lab.button_padding;
    // egui 0.38 can delay the hover highlight of resize lines and scroll bars (egui #8902);
    // without a delay it starts at once, as in 0.37.
    style.hover_highlight.delay = 0.0;
}

/// Every value on its own line as Rust, in the order of the struct, named by its path.
#[cfg(debug_assertions)]
pub fn values_text(lab: &LabValues) -> String {
    let mut lines = Vec::new();
    for (name, palette) in [("dark", &lab.dark), ("light", &lab.light)] {
        let fields = [
            ("panel", palette.panel),
            ("card", palette.card),
            ("extreme", palette.extreme),
            ("inactive", palette.inactive),
            ("hovered", palette.hovered),
            ("active", palette.active),
            ("text", palette.text),
            ("weak_text", palette.weak_text),
            ("border", palette.border),
            ("field_border", palette.field_border),
            ("folder_icon", palette.folder_icon),
            ("accent", palette.accent),
            ("selection", palette.selection),
            ("selection_text", palette.selection_text),
            ("warning", palette.warning),
            ("error", palette.error),
        ];
        for (field, colour) in fields {
            lines.push(format!("{name}.{field}: {}", colour_text(colour)));
        }
    }
    let image = &lab.image;
    for (field, colour) in [
        ("background", image.background),
        ("cell", image.cell),
        ("cell_hovered", image.cell_hovered),
        ("marked", image.marked),
        ("marked_fill", image.marked_fill),
    ] {
        lines.push(format!("image.{field}: {}", colour_text(colour)));
    }
    lines.push(format!("corner_radius: {}", lab.corner_radius));
    lines.push(format!("border_width: {:?}", lab.border_width));
    lines.push(format!("marked_width: {:?}", lab.marked_width));
    lines.push(format!("item_spacing: {}", vec2_text(lab.item_spacing)));
    lines.push(format!("button_padding: {}", vec2_text(lab.button_padding)));
    lines.join("\n")
}

/// `grey(0x..)` for an opaque grey, `Color32::from_rgb(…)` for another opaque colour, and
/// `Color32::from_rgba_premultiplied(…)` otherwise.
#[cfg(debug_assertions)]
fn colour_text(colour: Color32) -> String {
    let [r, g, b, a] = colour.to_array();
    if a == u8::MAX && r == g && g == b {
        format!("grey({r:#04x})")
    } else if a == u8::MAX {
        format!("Color32::from_rgb({r:#04x}, {g:#04x}, {b:#04x})")
    } else {
        format!("Color32::from_rgba_premultiplied({r:#04x}, {g:#04x}, {b:#04x}, {a:#04x})")
    }
}

#[cfg(debug_assertions)]
fn vec2_text(value: Vec2) -> String {
    format!("vec2({:?}, {:?})", value.x, value.y)
}

#[cfg(debug_assertions)]
static LAB: RwLock<Option<LabValues>> = RwLock::new(None);

/// The lab's values while the lab has changed something; `None` otherwise (a poisoned lock too).
#[cfg(debug_assertions)]
pub fn current() -> Option<LabValues> {
    LAB.read().ok().and_then(|lab| *lab)
}

/// A release build has no lab.
#[cfg(not(debug_assertions))]
pub fn current() -> Option<LabValues> {
    None
}

/// The lab's values made current (`Some`) or dropped (`None`, today's look again).
#[cfg(debug_assertions)]
pub fn set(values: Option<LabValues>) {
    let mut lab = LAB
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *lab = values;
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    #[test]
    fn default_is_todays_look() {
        let lab = LabValues::default();
        assert_eq!(lab.dark, palette_today(Theme::Dark));
        assert_eq!(lab.light, palette_today(Theme::Light));
        assert_eq!(lab.image, ImageAreaColours::today());
    }

    #[test]
    fn palette_from_reads_the_lab_of_the_theme() {
        for theme in [Theme::Dark, Theme::Light] {
            assert_eq!(palette_from(theme, None), palette_today(theme));
        }
        let mut lab = LabValues::default();
        lab.dark.panel = Color32::from_rgb(0x12, 0x34, 0x56);
        lab.light.panel = Color32::from_rgb(0x65, 0x43, 0x21);
        assert_eq!(
            palette_from(Theme::Dark, Some(&lab)).panel,
            Color32::from_rgb(0x12, 0x34, 0x56)
        );
        assert_eq!(palette_from(Theme::Light, Some(&lab)), lab.light);
    }

    #[test]
    fn apply_shapes_sets_the_widget_states_and_spacing() {
        let mut style = egui::Style::default();
        let noninteractive_radius = style.visuals.widgets.noninteractive.corner_radius;
        let lab = LabValues {
            corner_radius: 9,
            border_width: 0.0,
            item_spacing: vec2(12.0, 6.0),
            ..LabValues::default()
        };
        apply_shapes(&mut style, &lab);
        let widgets = &style.visuals.widgets;
        for state in [
            &widgets.inactive,
            &widgets.hovered,
            &widgets.active,
            &widgets.open,
        ] {
            assert_eq!(state.corner_radius, egui::CornerRadius::same(9));
            assert_eq!(state.bg_stroke.width, 0.0);
        }
        assert_eq!(widgets.noninteractive.bg_stroke.width, 0.0);
        assert_eq!(widgets.noninteractive.corner_radius, noninteractive_radius);
        assert_eq!(style.spacing.item_spacing, vec2(12.0, 6.0));
        assert_eq!(style.spacing.button_padding, vec2(10.0, 5.0));
    }

    #[test]
    fn apply_shapes_leaves_no_hover_highlight_delay() {
        let mut style = egui::Style::default();
        style.hover_highlight.delay = 0.5;
        apply_shapes(&mut style, &LabValues::default());
        assert_eq!(style.hover_highlight.delay, 0.0);
    }

    /// The shapes and spacing the program ships, in a release build too (U19-Q4, T395).
    #[test]
    fn apply_shapes_with_the_default_gives_the_new_look() {
        let mut style = egui::Style::default();
        apply_shapes(&mut style, &LabValues::default());
        let widgets = &style.visuals.widgets;
        for state in [
            &widgets.inactive,
            &widgets.hovered,
            &widgets.active,
            &widgets.open,
        ] {
            assert_eq!(state.corner_radius, egui::CornerRadius::same(4));
            assert_eq!(state.bg_stroke.width, 1.0);
        }
        assert_eq!(style.spacing.item_spacing, vec2(8.0, 6.0));
        assert_eq!(style.spacing.button_padding, vec2(10.0, 5.0));
    }

    #[test]
    #[cfg(debug_assertions)]
    fn values_text_writes_every_value_as_rust() {
        let text = values_text(&LabValues::default());
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 42);
        assert!(lines.contains(&"dark.panel: grey(0x1b)"));
        assert!(lines.contains(&"dark.field_border: grey(0x70)"));
        assert!(lines.contains(&"light.field_border: grey(0x8a)"));
        assert!(lines.contains(&"dark.folder_icon: Color32::from_rgb(0xc9, 0xb2, 0x6a)"));
        assert!(lines.contains(&"image.background: grey(0x14)"));
        assert!(lines.contains(&"light.accent: Color32::from_rgb(0x1f, 0x5f, 0xc8)"));
        assert!(lines.contains(&"image.cell: grey(0x26)"));
        assert!(lines.contains(&"image.cell_hovered: grey(0x32)"));
        assert!(lines.contains(
            &"image.marked_fill: Color32::from_rgba_premultiplied(0x0f, 0x1c, 0x33, 0x33)"
        ));
        assert!(lines.contains(&"corner_radius: 4"));
        assert!(lines.contains(&"item_spacing: vec2(8.0, 6.0)"));
        assert_eq!(lines.first(), Some(&"dark.panel: grey(0x1b)"));
        assert_eq!(lines.last(), Some(&"button_padding: vec2(10.0, 5.0)"));
    }
}
