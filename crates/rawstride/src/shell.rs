//! The shell of RawStride's main window (ADR 0017 §2.1, §2.5, U1, T109): the menu table, the
//! two themes with their contrast check (WCAG AA), the side columns' widths and the window the
//! program starts with. Plain Rust, tested without a window; `main.rs` draws it. Every text is in
//! `shell_text.rs` (rule 13).

use std::sync::Arc;

use egui::{Color32, Key};
use rawstride_viewcore::Channel;

use crate::keymap::{KeyAction, KeyMap, KeyRefusal};
use crate::settings::{ShellSettings, WindowRect};
use crate::sort::SortKey;
use crate::tabs::LibraryMode;

/// The program's version, from `[workspace.package]` in `Cargo.toml`, shown in the window "About
/// RawStride" (ADR 0031 RL-Q9, T225).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The first 12 characters of the commit the program was built from, or `UNKNOWN_COMMIT` when the
/// build had no Git repository; set by `build.rs` (ADR 0031 RL-Q9, T225).
pub const COMMIT: &str = env!("RAWSTRIDE_COMMIT");

/// The text `build.rs` sets as `COMMIT` when there is no commit (ADR 0031 RL-Q9, T225). It must be
/// the same text as the literal in `build.rs`.
pub const UNKNOWN_COMMIT: &str = "unknown";

/// The authors from `[workspace.package]`, separated by `:` as Cargo gives them (ADR 0031 RL-Q9,
/// T225).
pub const AUTHORS: &str = env!("CARGO_PKG_AUTHORS");

/// The source repository from `[workspace.package]` (ADR 0031 RL-Q9, T225).
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// The theme of the menus, bars, columns and dialogs (ADR 0017 §2.5, U-Q3). The contact sheet and
/// the image area keep the same neutral dark grey in both (U1-Q4), so an image is always judged
/// against the same surround.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

/// The themes in the order of the menu and the settings window.
pub const THEMES: [Theme; 2] = [Theme::Dark, Theme::Light];

/// A page of the Settings window (ADR 0017 U16-Q3, T360), chosen from its menu on the left. The
/// chosen page is kept while the window is open, not saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsPage {
    /// The IIM check box, the encoding and the theme.
    General,
    /// The list of external programs (ADR 0019 E-Q2).
    ExternalPrograms,
    /// The sections and items of the metadata window and their order (step U10b).
    MetadataWindow,
    /// The key map: each action's two keys, changed and cleared (ADR 0017 U8-Q7, T281).
    KeyboardShortcuts,
    /// The preview's display settings: sharpening, shadows and exposure.
    Preview,
    /// The preview's clipping and focus marks, and the histogram scale.
    MarksAndHistogram,
    /// The catalog switch and its folders (ADR 0030 K2).
    Catalog,
    /// The maps' background and the disk space of the kept map tiles (ADR 0028 L9, T589).
    Map,
}

impl SettingsPage {
    /// The pages in the order of the menu.
    pub const ALL: [SettingsPage; 8] = [
        SettingsPage::General,
        SettingsPage::ExternalPrograms,
        SettingsPage::MetadataWindow,
        SettingsPage::KeyboardShortcuts,
        SettingsPage::Preview,
        SettingsPage::MarksAndHistogram,
        SettingsPage::Catalog,
        SettingsPage::Map,
    ];
}

/// A key slot of the page Keyboard Shortcuts (ADR 0017 U8-Q7, T281): an action and its first (0)
/// or second (1) key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeySlot {
    pub action: KeyAction,
    pub slot: usize,
}

/// What a key event did to a waiting Change of the page Keyboard Shortcuts (T281).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPress {
    /// Not a first press of a usable key (a release, a repeat, a modifier key itself): the Change
    /// still waits.
    Skipped,
    /// Escape: the Change ends, the map unchanged.
    Cancelled,
    /// The chord became the slot's key; the Change ends.
    Taken,
    /// The chord was refused; the map is unchanged and the Change still waits for another key.
    Refused(KeyRefusal),
}

/// Takes a key event for the waiting Change `wait` on `map`, the Settings window's copy of the key
/// map (ADR 0017 U8-Q4, U8-Q5, U8-Q7, T281). Only the first press of a key that is not a modifier
/// itself counts; its chord is built as the key loop builds it (`ctrl` is Ctrl or Command).
/// Escape, with any modifiers, cancels; any other chord is set with [`KeyMap::set`] or refused.
pub fn take_key_press(map: &mut KeyMap, wait: KeySlot, event: &egui::Event) -> KeyPress {
    let egui::Event::Key {
        key,
        pressed: true,
        repeat: false,
        modifiers,
        ..
    } = event
    else {
        return KeyPress::Skipped;
    };
    if crate::keymap::is_modifier_key(*key) {
        return KeyPress::Skipped;
    }
    if *key == Key::Escape {
        return KeyPress::Cancelled;
    }
    let chord = KeyChord {
        key: *key,
        ctrl: modifiers.ctrl || modifiers.command,
        shift: modifiers.shift,
        alt: modifiers.alt,
    };
    match map.set(wait.action, wait.slot, chord) {
        Ok(()) => KeyPress::Taken,
        Err(refusal) => KeyPress::Refused(refusal),
    }
}

/// The text of the field Companion File Suffixes when the Settings window opens (ADR 0017 U8-Q10,
/// T281): the suffixes joined by `, `, as `settings.txt` writes them. Save reads the field back
/// with [`crate::settings::parse_companion_suffixes`].
pub fn companion_suffixes_field(suffixes: &[String]) -> String {
    suffixes.join(", ")
}

/// Whether a side column is shown in full or as a thin strip with its open button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColumnState {
    #[default]
    Open,
    Collapsed,
}

impl ColumnState {
    /// The other state (the button in the column's header).
    pub fn toggled(self) -> Self {
        match self {
            Self::Open => Self::Collapsed,
            Self::Collapsed => Self::Open,
        }
    }
}

/// The narrowest a side column can be dragged, in points.
pub const MIN_COLUMN_WIDTH: f32 = 160.0;
/// The widest a side column can be dragged, as a share of the window's width.
pub const MAX_COLUMN_SHARE: f32 = 0.4;
/// The left column's width before the user has changed it.
pub const DEFAULT_LEFT_WIDTH: u32 = 240;
/// The right column's width before the user has changed it.
pub const DEFAULT_RIGHT_WIDTH: u32 = 300;
/// The width of a collapsed column (only its open button).
pub const COLLAPSED_WIDTH: f32 = 28.0;

/// The widths a side column may have in a window `window_width` points wide: at least
/// `MIN_COLUMN_WIDTH`, at most `MAX_COLUMN_SHARE` of the window, but never a range below the
/// minimum (a window narrower than two minimum columns keeps the minimum).
pub fn column_width_range(window_width: f32) -> (f32, f32) {
    let max = if window_width.is_finite() {
        (window_width * MAX_COLUMN_SHARE).max(MIN_COLUMN_WIDTH)
    } else {
        MIN_COLUMN_WIDTH
    };
    (MIN_COLUMN_WIDTH, max)
}

/// `width` inside [`column_width_range`].
pub fn clamp_column_width(width: f32, window_width: f32) -> f32 {
    let (min, max) = column_width_range(window_width);
    if width.is_finite() {
        width.clamp(min, max)
    } else {
        min
    }
}

/// The Action column's width on the page Keyboard Shortcuts before the user has dragged it, in
/// points (ADR 0017 U8-Q15, T286).
pub const KEY_ACTION_WIDTH_DEFAULT: f32 = 220.0;
/// The narrowest the Action column on the page Keyboard Shortcuts can be dragged, in points
/// (U8-Q15, T286).
pub const KEY_ACTION_WIDTH_MIN: f32 = 120.0;

/// The Action column's width on the page Keyboard Shortcuts (ADR 0017 U8-Q15, T286): `width`
/// clamped between `KEY_ACTION_WIDTH_MIN` and the room the two key columns leave on a page
/// `page_width` points wide (`page_width − keys_width`). The minimum wins when the page is too
/// narrow (the page then scrolls sideways); a `width` that is not finite gives
/// `KEY_ACTION_WIDTH_DEFAULT` before clamping.
pub fn key_action_width(width: f32, page_width: f32, keys_width: f32) -> f32 {
    let width = if width.is_finite() {
        width
    } else {
        KEY_ACTION_WIDTH_DEFAULT
    };
    let room = page_width - keys_width;
    let max = if room.is_finite() {
        room.max(KEY_ACTION_WIDTH_MIN)
    } else {
        KEY_ACTION_WIDTH_MIN
    };
    width.clamp(KEY_ACTION_WIDTH_MIN, max)
}

/// The narrowest column, in points, that shows a label and its value on one row (ADR 0017 U19-Q7,
/// T397).
pub const LABEL_VALUE_MIN_WIDTH: f32 = 240.0;

/// The width of the labels beside their values in a column `column_width` points wide (ADR 0017
/// U19-Q7, T397): the widest label, at most 40 % of the column; `None` when the column is narrower
/// than `LABEL_VALUE_MIN_WIDTH`, where each label stands above its value.
pub fn label_column_width(column_width: f32, widest_label: f32) -> Option<f32> {
    if column_width < LABEL_VALUE_MIN_WIDTH {
        None
    } else {
        Some(widest_label.min(column_width * 0.4))
    }
}

/// The Settings window's smallest size in points, title bar included (ADR 0017 U8-Q14, T283).
pub const SETTINGS_WINDOW_MIN: egui::Vec2 = egui::vec2(600.0, 360.0);
/// The size in points the Settings window opens with in a large program window (U8-Q14, T283).
pub const SETTINGS_WINDOW_DEFAULT: egui::Vec2 = egui::vec2(740.0, 560.0);
/// The room in points kept free on each side of the Settings window when it opens (T283).
pub const SETTINGS_WINDOW_MARGIN: f32 = 24.0;

/// The size the Settings window opens with in a program window `screen` points large (ADR 0017
/// U8-Q14, T283): the program window less `SETTINGS_WINDOW_MARGIN` on each side, between
/// [`SETTINGS_WINDOW_MIN`] and `SETTINGS_WINDOW_DEFAULT`, each side apart; never larger than the
/// program window itself, so fitting wins over the minimum.
pub fn settings_window_size(screen: egui::Vec2) -> egui::Vec2 {
    (screen - egui::Vec2::splat(2.0 * SETTINGS_WINDOW_MARGIN))
        .clamp(SETTINGS_WINDOW_MIN, SETTINGS_WINDOW_DEFAULT)
        .min(screen)
}

/// The width of the longest Settings page name plus the button padding on each side.
pub fn settings_menu_width(name_widths: &[f32], padding: f32) -> f32 {
    name_widths.iter().copied().fold(0.0, f32::max) + 2.0 * padding
}

/// Restores the settings on the Preview page.
pub fn restore_preview_defaults(shell: &mut ShellSettings) {
    let defaults = ShellSettings::default();
    shell.sharpening = defaults.sharpening;
    shell.shadows_amount = defaults.shadows_amount;
    shell.auto_exposure_at_start = defaults.auto_exposure_at_start;
}

/// Restores the settings on the Marks and Histogram page.
pub fn restore_marks_defaults(shell: &mut ShellSettings) {
    let defaults = ShellSettings::default();
    shell.levels = defaults.levels;
    shell.focus_threshold = defaults.focus_threshold;
    shell.mark_colours = defaults.mark_colours;
    shell.histogram_scale = defaults.histogram_scale;
}

/// The template window's smallest column width in points (ADR 0017 U13-Q13, T293): two columns
/// when the window's inner width is at least twice this, otherwise one.
pub const TEMPLATE_COLUMN_MIN_WIDTH: f32 = 380.0;
/// The template window's smallest size in points (T293): one column, a few rows and its buttons.
pub const TEMPLATE_WINDOW_MIN: egui::Vec2 = egui::vec2(420.0, 360.0);
/// The size in points the template window opens with in a large program window (T293): room for
/// two columns, with the scroll bar and the spacing between the columns.
pub const TEMPLATE_WINDOW_DEFAULT: egui::Vec2 =
    egui::vec2(2.0 * TEMPLATE_COLUMN_MIN_WIDTH + 80.0, 760.0);
/// The room in points kept free on each side of the template window when it opens (T293).
pub const TEMPLATE_WINDOW_MARGIN: f32 = 24.0;

/// The size the template window opens with in a program window `screen` points large (ADR 0017
/// U13-Q13, T293): the program window less `TEMPLATE_WINDOW_MARGIN` on each side, between
/// [`TEMPLATE_WINDOW_MIN`] and `TEMPLATE_WINDOW_DEFAULT`, each side apart; never larger than the
/// program window itself. The default is wide enough for two columns.
pub fn template_window_size(screen: egui::Vec2) -> egui::Vec2 {
    (screen - egui::Vec2::splat(2.0 * TEMPLATE_WINDOW_MARGIN))
        .clamp(TEMPLATE_WINDOW_MIN, TEMPLATE_WINDOW_DEFAULT)
        .min(screen)
}

/// The size in points the metadata window opens with in a large program window (ADR 0017
/// U10b-Q10, T304): room for two columns of [`TEMPLATE_COLUMN_MIN_WIDTH`], with the scroll bar
/// and the spacing between the columns, as `TEMPLATE_WINDOW_DEFAULT`; 640 high, as before.
pub const METADATA_WINDOW_DEFAULT: egui::Vec2 =
    egui::vec2(2.0 * TEMPLATE_COLUMN_MIN_WIDTH + 80.0, 640.0);

/// The size the metadata window opens with in a program window `screen` points large (ADR 0017
/// U10b-Q10, T304): the program window less `TEMPLATE_WINDOW_MARGIN` on each side, between
/// [`TEMPLATE_WINDOW_MIN`] and [`METADATA_WINDOW_DEFAULT`], each side apart; never larger than the
/// program window itself. The default is wide enough for two columns.
pub fn metadata_window_size(screen: egui::Vec2) -> egui::Vec2 {
    (screen - egui::Vec2::splat(2.0 * TEMPLATE_WINDOW_MARGIN))
        .clamp(TEMPLATE_WINDOW_MIN, METADATA_WINDOW_DEFAULT)
        .min(screen)
}

/// The smallest saved window that is used at start, in points; a smaller one gives a maximized
/// window.
pub const MIN_START_SIZE: [u32; 2] = [400, 300];

/// How the window opens at start (§2.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StartWindow {
    Maximized,
    /// The saved outer position and inner size, in points.
    At {
        position: [f32; 2],
        size: [f32; 2],
    },
}

/// The window at start: maximized when nothing is saved, when it was maximized, when it is
/// smaller than `MIN_START_SIZE`, or when `on_screen` says that its rectangle in pixels
/// (`[left, top, right, bottom]`, from the saved scale) lies on no screen; otherwise the saved
/// position and size. Full screen is applied on top of this by the caller.
pub fn start_window(shell: &ShellSettings, on_screen: impl Fn([i32; 4]) -> bool) -> StartWindow {
    let Some(rect) = shell.window else {
        return StartWindow::Maximized;
    };
    if shell.window_maximized || rect.width < MIN_START_SIZE[0] || rect.height < MIN_START_SIZE[1] {
        return StartWindow::Maximized;
    }
    if !on_screen(pixel_rect(&rect)) {
        return StartWindow::Maximized;
    }
    StartWindow::At {
        position: [rect.x as f32, rect.y as f32],
        size: [rect.width as f32, rect.height as f32],
    }
}

/// The saved rectangle in pixels, `[left, top, right, bottom]`.
fn pixel_rect(rect: &WindowRect) -> [i32; 4] {
    let scale = if rect.scale.is_finite() && rect.scale > 0.0 {
        rect.scale
    } else {
        1.0
    };
    let px = |points: f32| (points * scale).round() as i32;
    let (x, y) = (rect.x as f32, rect.y as f32);
    [
        px(x),
        px(y),
        px(x + rect.width as f32),
        px(y + rect.height as f32),
    ]
}

/// Whether the rectangle in pixels lies at least partly on a screen (Windows:
/// `MonitorFromRect` with `MONITOR_DEFAULTTONULL`).
#[cfg(windows)]
pub fn rect_on_a_screen(rect: [i32; 4]) -> bool {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromRect};
    let rect = RECT {
        left: rect[0],
        top: rect[1],
        right: rect[2],
        bottom: rect[3],
    };
    // SAFETY: `rect` is a valid RECT on the stack for the duration of the call; the function only
    // reads it and returns a handle (null when no monitor intersects it).
    let monitor = unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONULL) };
    !monitor.is_null()
}

/// Off Windows the screens are not looked up: a saved rectangle is used as it is.
#[cfg(not(windows))]
pub fn rect_on_a_screen(_rect: [i32; 4]) -> bool {
    true
}

/// The colours of a theme. Backgrounds and text are colour-neutral greys (R = G = B); the accent is
/// the one colour for selection and active controls (§2.5). The exception is the folders' yellow
/// in the library (`folder_icon`, U19-Q8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Panels, bars, columns and windows.
    pub panel: Color32,
    /// Settings section cards.
    pub card: Color32,
    /// Text fields and the inside of lists.
    pub extreme: Color32,
    /// A button or list at rest, when hovered, and when pressed or open.
    pub inactive: Color32,
    pub hovered: Color32,
    pub active: Color32,
    pub text: Color32,
    pub weak_text: Color32,
    /// The soft borders of buttons, drop-downs, lists, separators, windows and cards (U19-Q3).
    pub border: Color32,
    /// The frame of text fields, check boxes and radio buttons (U19-Q3, T395).
    pub field_border: Color32,
    /// The folders' icons in the library (U19-Q8, T398).
    pub folder_icon: Color32,
    /// Frames of marked and active controls, the focus outline and links. (The contact sheet's
    /// marked cells use [`image_area::MARKED`], the same in both themes.)
    pub accent: Color32,
    /// The background behind selected text (a selected tab, a chosen list entry).
    pub selection: Color32,
    pub selection_text: Color32,
    pub warning: Color32,
    pub error: Color32,
}

const fn grey(value: u8) -> Color32 {
    Color32::from_rgb(value, value, value)
}

/// The palette of `theme`: the Style Lab's while it holds values (a debug build only, ADR 0017
/// §6.8, T378), otherwise `palette_today`.
pub fn palette(theme: Theme) -> Palette {
    crate::style_lab::palette_from(theme, crate::style_lab::current().as_ref())
}

/// The palette of `theme` as the program ships it.
pub(crate) fn palette_today(theme: Theme) -> Palette {
    match theme {
        Theme::Dark => Palette {
            panel: grey(0x1b),
            card: grey(0x23),
            extreme: grey(0x12),
            inactive: grey(0x2c),
            hovered: grey(0x36),
            active: grey(0x40),
            text: grey(0xe6),
            weak_text: grey(0xa8),
            border: grey(0x3c),
            field_border: grey(0x70),
            folder_icon: Color32::from_rgb(0xc9, 0xb2, 0x6a),
            accent: Color32::from_rgb(0x4c, 0x8d, 0xff),
            selection: Color32::from_rgb(0x2a, 0x5d, 0xb0),
            selection_text: grey(0xff),
            warning: Color32::from_rgb(0xff, 0xc2, 0x4d),
            error: Color32::from_rgb(0xff, 0x7a, 0x70),
        },
        Theme::Light => Palette {
            panel: grey(0xf2),
            card: grey(0xfa),
            extreme: grey(0xff),
            inactive: grey(0xe0),
            hovered: grey(0xd4),
            active: grey(0xc8),
            text: grey(0x1e),
            weak_text: grey(0x5a),
            border: grey(0xd8),
            field_border: grey(0x8a),
            folder_icon: Color32::from_rgb(0x87, 0x72, 0x31),
            accent: Color32::from_rgb(0x1f, 0x5f, 0xc8),
            selection: Color32::from_rgb(0x1f, 0x5f, 0xc8),
            selection_text: grey(0xff),
            warning: Color32::from_rgb(0x8a, 0x5a, 0x00),
            error: Color32::from_rgb(0xb3, 0x26, 0x1e),
        },
    }
}

/// The frame shared by the Settings section cards in the applied theme.
pub fn settings_card(palette: &Palette) -> egui::Frame {
    egui::Frame::NONE
        .fill(palette.card)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(4)
        .inner_margin(10)
}

/// The contact sheet's and the image area's colours, the same in both themes (U1-Q4).
pub mod image_area {
    use egui::Color32;

    /// The background of the contact sheet and the loupe.
    pub const BACKGROUND: Color32 = Color32::from_gray(0x14);
    /// The square behind a thumbnail.
    pub const CELL: Color32 = Color32::from_gray(0x26);
    /// The square behind the thumbnail of the cell under the pointer (ADR 0017 U19-Q9).
    pub const CELL_HOVERED: Color32 = Color32::from_gray(0x32);
    /// Text drawn on the background or a cell (file names, "ingen förhandsvisning", the loupe's
    /// centre texts).
    pub const TEXT: Color32 = Color32::from_gray(0xbe);
    /// Edit marks on a label bar without a label colour (T415).
    pub const EDIT_MARK: Color32 = TEXT;
    /// An export older than its edit, also indicated by "!" (ADR 0029 P-Q20, T415).
    pub const EDIT_MARK_OLD: Color32 = Color32::from_rgb(0xf0, 0xa0, 0x30);
    /// A dimmed text on the dark plate of the preview's row of adjustment marks (a paused
    /// adjustment; ADR 0027 W2-Q5, T314). The theme's `weak_text` is too dark on the black plate
    /// in the Light theme.
    pub const WEAK_TEXT: Color32 = Color32::from_gray(0x80);
    /// The frame of a marked cell (ADR 0014 §5.1: the label blue, the dark theme's accent).
    pub const MARKED: Color32 = Color32::from_rgb(0x4c, 0x8d, 0xff);
    /// The faint fill of a marked cell.
    pub const MARKED_FILL: Color32 = Color32::from_rgba_premultiplied(0x0f, 0x1c, 0x33, 0x33);

    /// The image area's colours the Style Lab can change (ADR 0017 §6.8, T378).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct ImageAreaColours {
        pub background: Color32,
        pub cell: Color32,
        pub cell_hovered: Color32,
        pub marked: Color32,
        pub marked_fill: Color32,
    }

    impl ImageAreaColours {
        /// The colours as the program ships them: [`BACKGROUND`], [`CELL`], [`CELL_HOVERED`],
        /// [`MARKED`] and [`MARKED_FILL`].
        pub const fn today() -> Self {
            Self {
                background: BACKGROUND,
                cell: CELL,
                cell_hovered: CELL_HOVERED,
                marked: MARKED,
                marked_fill: MARKED_FILL,
            }
        }
    }

    /// The disc of a button on a thumbnail (ADR 0017 §2.8, U15-Q6, T245): black at about 55 %
    /// opacity, so the image shows through and the disc stands out on a light image.
    pub const THUMB_BUTTON_DISC: Color32 = Color32::from_black_alpha(0x8c);
    /// The disc of the button under the pointer: a lighter grey, nearly opaque.
    pub const THUMB_BUTTON_DISC_HOVERED: Color32 =
        Color32::from_rgba_unmultiplied_const(0x70, 0x70, 0x70, 0xe0);
    /// The symbol on a button's disc.
    pub const THUMB_BUTTON_SYMBOL: Color32 = Color32::from_gray(0xf0);
}

/// `colour` (premultiplied, as `Color32` holds it) drawn over the opaque `background`:
/// `premultiplied + background × (1 − alpha)` per channel, opaque.
fn over(colour: Color32, background: Color32) -> Color32 {
    let rest = 255 - u16::from(colour.a());
    let channel = |top: u8, bottom: u8| {
        let mixed = u16::from(top) + (u16::from(bottom) * rest + 127) / 255;
        u8::try_from(mixed).unwrap_or(u8::MAX)
    };
    Color32::from_rgb(
        channel(colour.r(), background.r()),
        channel(colour.g(), background.g()),
        channel(colour.b(), background.b()),
    )
}

/// The text sizes in points (U1-Q4): body text, small text and headings; the status bar uses the
/// proportional font at [`STATUS_TEXT_SIZE`].
pub const BODY_TEXT_SIZE: f32 = 14.0;
pub const SMALL_TEXT_SIZE: f32 = 11.0;
pub const HEADING_TEXT_SIZE: f32 = 16.0;
pub const STATUS_TEXT_SIZE: f32 = 13.0;

/// The text sizes of `BODY_TEXT_SIZE` and its siblings set in `style` (the spacing is
/// [`crate::style_lab::apply_shapes`]'s).
pub fn apply_text_sizes(style: &mut egui::Style) {
    use egui::{FontFamily, FontId, TextStyle};
    let sizes = [
        (TextStyle::Body, BODY_TEXT_SIZE, FontFamily::Proportional),
        (TextStyle::Button, BODY_TEXT_SIZE, FontFamily::Proportional),
        (TextStyle::Small, SMALL_TEXT_SIZE, FontFamily::Proportional),
        (
            TextStyle::Heading,
            HEADING_TEXT_SIZE,
            FontFamily::Proportional,
        ),
        (TextStyle::Monospace, BODY_TEXT_SIZE, FontFamily::Monospace),
    ];
    for (style_name, size, family) in sizes {
        style
            .text_styles
            .insert(style_name, FontId::new(size, family));
    }
}

/// The font and the family of the band titles ([`band_title_font`]).
const BAND_TITLE_FONT: &str = "Inter-SemiBold";

/// Use Inter for normal text (ADR 0017 U16-Q6, T362).
///
/// Inter takes Ubuntu-Light's place in each family. Ubuntu-Light stays in the font data.
/// Proportional uses Inter, egui-icons and Hack in that order. Monospace uses Hack, Inter
/// and egui-icons. Any missing family is left absent. `Hack` stays last in normal text for the
/// characters the others lack, such as the arrows `↔ → ↑ ↓` before Inter (owner, 2026-11-16,
/// T155). The band titles' family ([`band_title_font`], U19-Q5, T395) is Inter SemiBold with the
/// proportional family's fallbacks after Inter.
pub fn font_definitions() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        BAND_TITLE_FONT.to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-SemiBold.ttf"
        ))),
    );
    for name in fonts.families.values_mut().flatten() {
        if name == "Ubuntu-Light" {
            *name = "Inter".to_owned();
        }
    }
    if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        list.push("Hack".to_owned());
        let fallbacks = list.iter().filter(|name| *name != "Inter").cloned();
        let titles = std::iter::once(BAND_TITLE_FONT.to_owned())
            .chain(fallbacks)
            .collect();
        fonts
            .families
            .insert(egui::FontFamily::Name(BAND_TITLE_FONT.into()), titles);
    }
    fonts
}

/// The font of a band's title (ADR 0017 U19-Q5, T395): Inter SemiBold at `size` points.
pub fn band_title_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(BAND_TITLE_FONT.into()))
}

/// The egui visuals of `theme`, built from its [`palette`].
pub fn visuals(theme: Theme) -> egui::Visuals {
    let p = palette(theme);
    let mut v = match theme {
        Theme::Dark => egui::Visuals::dark(),
        Theme::Light => egui::Visuals::light(),
    };
    v.override_text_color = None;
    v.weak_text_color = Some(p.weak_text);
    v.hyperlink_color = p.accent;
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.window_stroke = egui::Stroke::new(1.0, p.border);
    v.faint_bg_color = p.extreme;
    v.extreme_bg_color = p.extreme;
    v.text_edit_bg_color = Some(p.extreme);
    v.code.bg_color = p.extreme;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.error;
    v.selection.bg_fill = p.selection;
    v.selection.stroke = egui::Stroke::new(1.0, p.selection_text);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = egui::Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = egui::Stroke::new(1.0, p.text);
    for (state, fill) in [
        (&mut w.inactive, p.inactive),
        (&mut w.hovered, p.hovered),
        (&mut w.active, p.active),
        (&mut w.open, p.active),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = egui::Stroke::new(1.0, p.border);
        state.fg_stroke = egui::Stroke::new(1.0, p.text);
    }
    w.hovered.bg_stroke = egui::Stroke::new(1.0, p.accent);
    w.active.bg_stroke = egui::Stroke::new(1.0, p.accent);
    v.text_cursor.stroke = egui::Stroke::new(2.0, p.accent);
    v
}

/// The contrast ratio of two colours (WCAG 2.x: relative luminance with the sRGB curve, alpha
/// ignored), from 1 to 21.
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (light, dark) = if la >= lb { (la, lb) } else { (lb, la) };
    (light + 0.05) / (dark + 0.05)
}

fn luminance(colour: Color32) -> f32 {
    let channel = |value: u8| {
        let c = f32::from(value) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(colour.r()) + 0.7152 * channel(colour.g()) + 0.0722 * channel(colour.b())
}

/// WCAG AA for normal text.
pub const TEXT_CONTRAST: f32 = 4.5;
/// WCAG AA for borders, focus outlines and other parts of controls (1.4.11).
pub const NON_TEXT_CONTRAST: f32 = 3.0;

/// Every text colour of `theme` on every background it is drawn on: `(what, text, background)`.
/// Each must reach [`TEXT_CONTRAST`]. Text over an image (the rating badge) is not here.
pub fn text_pairs(theme: Theme) -> Vec<(&'static str, Color32, Color32)> {
    let p = palette(theme);
    let mut pairs = vec![
        ("text on panel", p.text, p.panel),
        ("text on a card", p.text, p.card),
        ("text in a field", p.text, p.extreme),
        ("text on a button", p.text, p.inactive),
        ("text on a hovered button", p.text, p.hovered),
        ("text on a pressed button", p.text, p.active),
        ("weak text on panel", p.weak_text, p.panel),
        ("weak text on a card", p.weak_text, p.card),
        ("weak text in a field", p.weak_text, p.extreme),
        ("warning on panel", p.warning, p.panel),
        ("warning in a field", p.warning, p.extreme),
        ("error on panel", p.error, p.panel),
        ("error in a field", p.error, p.extreme),
        ("link on panel", p.accent, p.panel),
        ("selected text", p.selection_text, p.selection),
    ];
    pairs.extend([
        (
            "text on the image area",
            image_area::TEXT,
            image_area::BACKGROUND,
        ),
        (
            "text on a thumbnail cell",
            image_area::TEXT,
            image_area::CELL,
        ),
        (
            "text on a thumbnail cell under the pointer",
            image_area::TEXT,
            image_area::CELL_HOVERED,
        ),
        // The dimmed mark on the plate of the preview's row of adjustment marks (T314): the plate
        // is black at about two thirds over the image, so the text is held against black.
        (
            "weak text of a mark on its plate",
            image_area::WEAK_TEXT,
            Color32::BLACK,
        ),
    ]);
    pairs
}

/// Every non-text part of `theme` against its background: `(what, colour, background)`. Each must
/// reach [`NON_TEXT_CONTRAST`].
pub fn non_text_pairs(theme: Theme) -> Vec<(&'static str, Color32, Color32)> {
    let p = palette(theme);
    let symbol = image_area::THUMB_BUTTON_SYMBOL;
    let disc = image_area::THUMB_BUTTON_DISC;
    let hovered = image_area::THUMB_BUTTON_DISC_HOVERED;
    let (white, black, cell) = (Color32::WHITE, Color32::BLACK, image_area::CELL);
    let cell_hovered = image_area::CELL_HOVERED;
    let background = image_area::BACKGROUND;
    let marked_background = over(image_area::MARKED_FILL, background);
    vec![
        ("accent on panel", p.accent, p.panel),
        ("accent on a card", p.accent, p.card),
        ("accent in a field", p.accent, p.extreme),
        ("accent on a button", p.accent, p.inactive),
        ("field border on panel", p.field_border, p.panel),
        ("field border on a card", p.field_border, p.card),
        ("field border around a field", p.field_border, p.extreme),
        // The library's icons (ADR 0017 U19-Q8, T398).
        ("folder icon on panel", p.folder_icon, p.panel),
        ("folder icon on a hovered row", p.folder_icon, p.hovered),
        ("drive icon on panel", p.weak_text, p.panel),
        ("drive icon on a hovered row", p.weak_text, p.hovered),
        ("icon on the selected row", p.selection_text, p.selection),
        (
            "marked cell frame on the contact sheet",
            image_area::MARKED,
            image_area::BACKGROUND,
        ),
        // The current cell's inner frame crosses the square behind the thumbnail (T396).
        (
            "current cell frame on a thumbnail cell",
            image_area::MARKED,
            cell,
        ),
        (
            "current cell frame on a thumbnail cell under the pointer",
            image_area::MARKED,
            cell_hovered,
        ),
        (
            "edit mark on the background",
            image_area::EDIT_MARK,
            background,
        ),
        (
            "edit mark on a marked cell",
            image_area::EDIT_MARK,
            marked_background,
        ),
        (
            "old export mark on the background",
            image_area::EDIT_MARK_OLD,
            background,
        ),
        (
            "old export mark on a marked cell",
            image_area::EDIT_MARK_OLD,
            marked_background,
        ),
        // The buttons on a thumbnail (ADR 0017 §2.8, U15-Q6, T245): the symbol on its disc over
        // a white image, a black image, the empty cell and the empty cell under the pointer, and
        // the disc itself on a white image. On a black image the dark disc cannot stand out (1:1); the light symbol does.
        (
            "thumbnail button symbol on its disc over a white image",
            symbol,
            over(disc, white),
        ),
        (
            "thumbnail button symbol on its disc over a black image",
            symbol,
            over(disc, black),
        ),
        (
            "thumbnail button symbol on its disc over the empty cell",
            symbol,
            over(disc, cell),
        ),
        (
            "thumbnail button symbol on its disc over the empty cell under the pointer",
            symbol,
            over(disc, cell_hovered),
        ),
        (
            "thumbnail button symbol on its hovered disc over a white image",
            symbol,
            over(hovered, white),
        ),
        (
            "thumbnail button symbol on its hovered disc over a black image",
            symbol,
            over(hovered, black),
        ),
        (
            "thumbnail button symbol on its hovered disc over the empty cell",
            symbol,
            over(hovered, cell),
        ),
        (
            "thumbnail button symbol on its hovered disc over the empty cell under the pointer",
            symbol,
            over(hovered, cell_hovered),
        ),
        (
            "thumbnail button disc on a white image",
            over(disc, white),
            white,
        ),
    ]
}

/// A key with its modifiers, as a menu item shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyChord {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

const fn plain(key: Key) -> Option<KeyChord> {
    Some(KeyChord {
        key,
        ctrl: false,
        shift: false,
        alt: false,
    })
}

const fn ctrl(key: Key) -> Option<KeyChord> {
    Some(KeyChord {
        key,
        ctrl: true,
        shift: false,
        alt: false,
    })
}

const fn shift(key: Key) -> Option<KeyChord> {
    Some(KeyChord {
        key,
        ctrl: false,
        shift: true,
        alt: false,
    })
}

/// The key that hides and shows both side columns (U1-Q2: `H`; not Tab, which egui uses to move
/// the keyboard focus and which changes tab with Ctrl).
pub const HIDE_KEY: Key = Key::H;

/// Ctrl+E: the targets opened in the first external program, or the Settings window when the
/// list is empty (ADR 0019 §2.2, E-Q1, E-Q3, T202). The first program's item (or "Open in
/// Another Program…") shows it on its right; it is not in `menu_items()`, since
/// `MenuEntry::ExternalPrograms` is drawn from the settings.
pub const OPEN_IN_KEY: KeyChord = KeyChord {
    key: Key::E,
    ctrl: true,
    shift: false,
    alt: false,
};

/// A command of the menu bar (§2.1). Each does what its key does, through the same function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    OpenFolder,
    /// Opens the current catalog image's folder with the image selected (ADR 0030 K-Q64).
    ShowInFolders,
    ShowInCatalog,
    ShowFolderInCatalog,
    RemoveFromCatalog,
    /// The active tab's folder listed again and every image's rating and metadata read again
    /// (File ▸ Reload Folder, F5 elsewhere than over the left column; ADR 0026 §3.1, F-Q1, T241).
    ReloadFolder,
    Import,
    /// The template window opened (File ▸ Metadata Template…, no key; ADR 0017 U13, part U13c,
    /// T293).
    MetadataTemplate,
    CloseTab,
    RenameFolder,
    MoveFolderTo,
    DeleteFolder,
    Settings,
    Quit,
    SelectAll,
    ClearSelection,
    Metadata,
    Search,
    /// Opens the active tab's metadata conditions in the filter window (ADR 0022 S4).
    FilterWindow,
    /// 0–5 stars (0 clears the stars).
    Stars(u8),
    Reject,
    /// The target images moved to `_picked` in their own folder, with no rating change (Image ▸
    /// Move to Picked, P; ADR 0017 §2.6, U9-Q6, T174). Greyed while the setting is off.
    MovePicked,
    /// The setting "Move Rejected and Picked Images to Subfolders", on ↔ off (Image menu, a check
    /// box; U9-Q5, T174). Saved at once.
    MoveToSubfolders,
    /// The last batch of moves moved back, with the ratings before an X restored (Edit ▸ Undo
    /// Move, Ctrl+Z; U9-Q8, T174).
    UndoMove,
    /// A label by its XMP name ("Red", …).
    Label(&'static str),
    ClearLabel,
    /// The target images turned 90° anticlockwise (Image ▸ Rotate Left, Ctrl+←; ADR 0024 §2.1,
    /// O-Q1, T237).
    RotateLeft,
    /// The target images turned 90° clockwise (Image ▸ Rotate Right, Ctrl+→; ADR 0024 §2.1, O-Q1,
    /// T237).
    RotateRight,
    /// The capture time of the target images corrected in a window (Image ▸ Adjust Capture Time…;
    /// ADR 0020 C5-Q1, T388).
    AdjustCaptureTime,
    /// The window that matches the marked or all shown images with GPX tracks (Edit ▸ Match GPX
    /// Track…, no key; ADR 0028 L7, T679).
    MatchGpxTrack,
    ToggleMode,
    /// The target images and their companion files sent to the Recycle Bin after a confirmation
    /// (Image ▸ Delete to Recycle Bin, Delete; ADR 0018 §2.1, B4, T189).
    DeleteToRecycleBin,
    /// Every image of the active tab's folder whose rating is reject sent to the Recycle Bin after
    /// the same confirmation as Delete, no key (Image ▸ Delete Rejected Images; ADR 0018 §2.1,
    /// B-Q9, B5, T190). Greyed while the active tab has no folder.
    DeleteRejected,
    /// The target images opened in the external program at this index of
    /// `Settings::external_programs`, 0 the first and default (Image ▸ Open in {name}, Ctrl+E for
    /// the first; ADR 0019 §2.2–§2.6, E-Q1, T202).
    OpenIn(u8),
    /// The Settings window opened at its section "External Programs" (Image ▸ Open in Another
    /// Program…, shown while the list is empty, then with Ctrl+E; ADR 0019 E-Q3, T202).
    OpenInAnother,
    /// The current image's folder opened in File Explorer with the file selected, no key (Image ▸
    /// Show in File Explorer; ADR 0019 §2.8, E-Q11, T203). Greyed while the active tab shows no
    /// current image.
    ShowInExplorer,
    /// The preview open ↔ closed (Visa ▸ Förhandsvisning, G; ADR 0017 §2.2, T111).
    ToggleView,
    ToggleMap,
    ShowOnMap,
    /// The added position removed from the target images after a question (the Location
    /// section's button and the map strip's right-click item, no key; ADR 0028 L5-Q6, L5-Q13,
    /// T594).
    RemovePosition,
    /// The current image's position set by a click on the Map view (the Location section's
    /// button only, in no menu and with no key; ADR 0028 L5-Q5, L5-Q13, T595).
    SetOnMap,
    Fit,
    ToggleZoom,
    ZoomIn,
    ZoomOut,
    ToggleAnchor,
    /// The preview's overlay that marks the clipped highlights on the image, on ↔ off (View ▸
    /// Show Clipped Highlights, J; ADR 0017 §2.6, U7b-Q5, T148).
    ClipHighlights,
    /// The preview's overlay that marks the deepest shadows on the image, on ↔ off (View ▸ Show
    /// Deep Shadows, Shift+J; U7b-Q5, T148).
    ClipShadows,
    /// The preview's focus marking, the edges of high local contrast marked in green on the
    /// image, on ↔ off (View ▸ Show Focus Marking, E; ADR 0017 §2.6, U9-Q1, T168).
    FocusMarking,
    /// The camera's focus point drawn on the image, on ↔ off (ADR 0027 §3.9, W9-Q8, T367).
    FocusPoint,
    ShowCrop,
    /// Fine details on ↔ off: below 50 %, the RAW view is made from the full-resolution
    /// rendering (View ▸ Show Fine Details, D; ADR 0027 §3.1, W2-Q4, T314). Not a setting: it
    /// lasts for the session.
    FineDetails,
    /// Sharpening on ↔ off: an unsharp mask on the view, with the values of the page Preview
    /// (View ▸ Show Sharpening, U; ADR 0027 §3.3, W3-Q5, T318). Not a setting: it lasts for the
    /// session.
    Sharpening,
    /// The shadows on ↔ off: the dark tones of the RAW view lifted by the amount of the page
    /// Preview (View ▸ Show Shadows, O; ADR 0027 §3.4, W5-Q6, T335). Not a setting.
    Shadows,
    /// One manual exposure step of ⅓ EV brighter (View ▸ Exposure ▸ Brighter, Ctrl+↑; W5-Q2).
    ExposureBrighter,
    /// One manual exposure step of ⅓ EV darker (View ▸ Exposure ▸ Darker, Ctrl+↓; W5-Q2).
    ExposureDarker,
    /// The manual exposure steps back to 0 (View ▸ Exposure ▸ Reset Exposure, Shift+Backspace).
    ResetExposure,
    /// Auto exposure on ↔ off (View ▸ Exposure ▸ Auto Exposure, B; W5-Q4). Not a setting.
    AutoExposure,
    /// The camera's brightness on ↔ off (View ▸ Exposure ▸ Camera Brightness, Shift+B; W5-Q5).
    /// Not a setting.
    CameraBrightness,
    /// Step forward through the channel views (View ▸ Channel ▸ Next Channel, N; ADR 0027 W4).
    NextChannel,
    /// Step backward through the channel views (View ▸ Channel ▸ Previous Channel, Shift+N).
    PreviousChannel,
    /// Select As Shot (View ▸ White Balance).
    WhiteBalanceShot,
    /// Toggle auto white balance (View ▸ White Balance, W).
    AutoWhiteBalance,
    /// Use LibRaw's daylight multipliers (View ▸ White Balance).
    WhiteBalanceDaylight,
    /// Measure white balance from a neutral gray area (Shift+W).
    PickGray,
    /// Select the file's white balance preset at this position.
    WhiteBalancePreset(u8),
    /// Select a channel view for the session (View ▸ Channel; ADR 0027 W4).
    Channel(Channel),
    /// Every adjustment of the preview turned off (View ▸ Reset Adjustments, Backspace; ADR 0027
    /// A-Q3, W3-Q8, T318). It changes no setting.
    ResetAdjustments,
    /// The compare open ↔ closed: two images in the preview, the held image beside or above the
    /// current one (View ▸ Compare, C; ADR 0017 §2.2, U6-Q4, U6-Q11, T153).
    Compare,
    /// The current image becomes the held image of the compare (View ▸ Hold Current Image, K;
    /// U6-Q6, T153).
    HoldImage,
    /// The held and the current image of the compare change places (View ▸ Swap Images, Shift+K;
    /// U6-Q6, T153).
    SwapImages,
    /// The compare's two images above and below each other ↔ side by side (View ▸ Above and
    /// Below, V; U6-Q7, T153).
    AboveBelow,
    /// The held image of the compare at the current image's zoom and position ↔ free (View ▸
    /// Lock Zoom and Position, L; U6-Q8, T154).
    LockZoom,
    /// Show the image's export in the preview (ADR 0029 §2.3.2, P-Q30, T419).
    ShowExport,
    /// The inspector (the right column) open ↔ collapsed, as `I` (ADR 0017 §2.4, U2-Q3, T110).
    ToggleInfo,
    NextTab,
    PreviousTab,
    ToggleColumns,
    LeftColumn,
    Fullscreen,
    /// "Buttons on Thumbnails" on ↔ off: the four buttons on a thumbnail in the contact sheet
    /// (View menu, a check item, no key; ADR 0017 §2.8, U15-Q7, T245).
    ThumbnailButtons,
    /// Show or hide edit marks in the contact sheet and filmstrip (ADR 0029 P-Q25, T415).
    EditMarks,
    /// Show exports as own images (ADR 0029 §2.3.2, P-Q28, T419).
    ExportsAsImages,
    /// Show exports on thumbnails (ADR 0030 §5.9, K-Q141, T571).
    ExportsOnThumbnails,
    Theme(Theme),
    /// Sort every tab by a key (View ▸ Sort By and the command bar's drop-down; ADR 0017 U14,
    /// T138).
    Sort(SortKey),
    /// Descending ↔ ascending (View ▸ Sort By ▸ Descending and the command bar's ↑/↓ button).
    SortDescending,
    LibraryMode(LibraryMode),
    SearchCatalog,
    /// Opens the window of a new smart collection filled in from the active tab (Catalog menu and
    /// View ▸ Filter, no key; ADR 0030 K-Q183, K-Q212, T705).
    SaveAsCollection,
    UpdateCatalog,
    ReadCatalogAgain,
    /// Opens "Check for Updates…" from Help, without a key (ADR 0031 UC-Q2, T432).
    CheckForUpdates,
    /// The window "About RawStride" opened: the version, the commit and the licence notice (Help ▸
    /// About RawStride…, no key; ADR 0031 RL-Q9, T225).
    About,
    /// The template file at this index of the list kept for the open right-click menu written to
    /// the target images after one question (the right-click menu's Apply Template, no key; ADR
    /// 0017 U13-Q8, U13-Q26, U13-Q27, T303).
    ApplyTemplate(u16),
    /// A template file chosen in an open dialog written to the target images after one question
    /// (Apply Template ▸ Choose File…, no key; U13-Q27, T303).
    ApplyTemplateFile,
}

/// The view a command acts in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    /// The contact sheet and the loupe.
    Both,
    Grid,
    Loupe,
}

impl Command {
    /// Where the command does something; elsewhere its menu item is disabled (not hidden).
    pub fn acts_in(self) -> Where {
        match self {
            Self::SelectAll
            | Self::ClearSelection
            | Self::SearchCatalog
            | Self::ToggleMap
            | Self::MatchGpxTrack => Where::Grid,
            Self::ToggleMode
            | Self::Fit
            | Self::ToggleZoom
            | Self::ZoomIn
            | Self::ZoomOut
            | Self::ToggleAnchor
            | Self::ClipHighlights
            | Self::ClipShadows
            | Self::FocusMarking
            | Self::FocusPoint
            | Self::ShowCrop
            | Self::FineDetails
            | Self::Sharpening
            | Self::Shadows
            | Self::ExposureBrighter
            | Self::ExposureDarker
            | Self::ResetExposure
            | Self::AutoExposure
            | Self::CameraBrightness
            | Self::NextChannel
            | Self::PreviousChannel
            | Self::WhiteBalanceShot
            | Self::AutoWhiteBalance
            | Self::WhiteBalanceDaylight
            | Self::PickGray
            | Self::WhiteBalancePreset(_)
            | Self::Channel(_)
            | Self::ResetAdjustments
            | Self::Compare
            | Self::HoldImage
            | Self::SwapImages
            | Self::AboveBelow
            | Self::LockZoom
            | Self::ShowExport => Where::Loupe,
            _ => Where::Both,
        }
    }
}

/// One item of a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub command: Command,
    /// The key the item shows on its right (the main key where a command has several).
    pub key: Option<KeyChord>,
}

const fn item(command: Command, key: Option<KeyChord>) -> MenuEntry {
    MenuEntry::Item(MenuItem { command, key })
}

/// The menus of the menu bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKind {
    File,
    Edit,
    Image,
    View,
    Catalog,
    /// The last menu, with "Check for Updates…" and "About RawStride…" (ADR 0031).
    Help,
}

/// The submenus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmenuKind {
    Rating,
    Label,
    Theme,
    Exposure,
    WhiteBalance,
    Channel,
    View,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEntry {
    Item(MenuItem),
    Separator,
    Submenu(SubmenuKind, &'static [MenuItem]),
    /// Visa ▸ Filter: the command bar's three lists as radio items and "Visa alla", drawn from the
    /// filter's own choices (ADR 0014).
    Filter,
    /// View ▸ Sort By: the sort keys as radio items and "Descending" as a check item (ADR 0017
    /// U14-Q7, T138), drawn from `SORT_KEYS`. No key (U8 may add one).
    Sort,
    /// Image ▸ the external programs: "Open in {name}" per program of the settings' list, the
    /// first with `OPEN_IN_KEY`, or "Open in Another Program…" while the list is empty (ADR 0019
    /// §2.2, T202), drawn from `Settings::external_programs`.
    ExternalPrograms,
    /// The right-click menu's submenu Apply Template: the templates folder's files by name, a
    /// separator and Choose File…, or only Choose File… (ADR 0017 U13-Q8, U13-Q26, T303), drawn
    /// from the folder as it is when the menu opens. Not in the menu bar.
    Templates,
    /// The submenu View of the preview's right-click menu, drawn from `PREVIEW_VIEW_MENU`.
    PreviewView,
}

impl MenuEntry {
    /// The entries drawn for [`Self::PreviewView`].
    pub const PREVIEW_VIEW_MENU: &'static [Self] = PREVIEW_VIEW_MENU;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Menu {
    pub kind: MenuKind,
    pub entries: &'static [MenuEntry],
}

const RATING_ITEMS: &[MenuItem] = &[
    MenuItem {
        command: Command::Stars(0),
        key: plain(Key::Num0),
    },
    MenuItem {
        command: Command::Stars(1),
        key: plain(Key::Num1),
    },
    MenuItem {
        command: Command::Stars(2),
        key: plain(Key::Num2),
    },
    MenuItem {
        command: Command::Stars(3),
        key: plain(Key::Num3),
    },
    MenuItem {
        command: Command::Stars(4),
        key: plain(Key::Num4),
    },
    MenuItem {
        command: Command::Stars(5),
        key: plain(Key::Num5),
    },
];

const LABEL_ITEMS: &[MenuItem] = &[
    MenuItem {
        command: Command::Label("Red"),
        key: plain(Key::Num6),
    },
    MenuItem {
        command: Command::Label("Yellow"),
        key: plain(Key::Num7),
    },
    MenuItem {
        command: Command::Label("Green"),
        key: plain(Key::Num8),
    },
    MenuItem {
        command: Command::Label("Blue"),
        key: plain(Key::Num9),
    },
    MenuItem {
        command: Command::Label("Purple"),
        key: ctrl(Key::Num5),
    },
    MenuItem {
        command: Command::ClearLabel,
        key: ctrl(Key::Num0),
    },
];

const EXPOSURE_ITEMS: &[MenuItem] = &[
    MenuItem {
        command: Command::ExposureBrighter,
        key: ctrl(Key::ArrowUp),
    },
    MenuItem {
        command: Command::ExposureDarker,
        key: ctrl(Key::ArrowDown),
    },
    MenuItem {
        command: Command::ResetExposure,
        key: shift(Key::Backspace),
    },
    MenuItem {
        command: Command::AutoExposure,
        key: plain(Key::B),
    },
    MenuItem {
        command: Command::CameraBrightness,
        key: shift(Key::B),
    },
];

const WHITE_BALANCE_ITEMS: &[MenuItem] = &[
    MenuItem {
        command: Command::WhiteBalanceShot,
        key: None,
    },
    MenuItem {
        command: Command::AutoWhiteBalance,
        key: plain(Key::W),
    },
    MenuItem {
        command: Command::WhiteBalanceDaylight,
        key: None,
    },
    MenuItem {
        command: Command::PickGray,
        key: shift(Key::W),
    },
];

const CHANNEL_ITEMS: &[MenuItem] = &[
    MenuItem {
        command: Command::NextChannel,
        key: plain(Key::N),
    },
    MenuItem {
        command: Command::PreviousChannel,
        key: shift(Key::N),
    },
    MenuItem {
        command: Command::Channel(Channel::Color),
        key: None,
    },
    MenuItem {
        command: Command::Channel(Channel::Red),
        key: None,
    },
    MenuItem {
        command: Command::Channel(Channel::Green),
        key: None,
    },
    MenuItem {
        command: Command::Channel(Channel::Blue),
        key: None,
    },
    MenuItem {
        command: Command::Channel(Channel::Luminance),
        key: None,
    },
];

const THEME_ITEMS: &[MenuItem] = &[
    MenuItem {
        command: Command::Theme(Theme::Dark),
        key: None,
    },
    MenuItem {
        command: Command::Theme(Theme::Light),
        key: None,
    },
];

/// The menu bar (U1-Q1, K-Q39): File, Edit, Image, View, Catalog, and Help. Help holds
/// "Check for Updates…" and "About RawStride…" (ADR 0031 UC-Q2 and RL-Q9).
pub const MENUS: &[Menu] = &[
    Menu {
        kind: MenuKind::File,
        entries: &[
            item(Command::OpenFolder, ctrl(Key::O)),
            item(Command::ReloadFolder, plain(Key::F5)),
            item(Command::Import, ctrl(Key::I)),
            item(Command::MetadataTemplate, None),
            item(Command::CloseTab, ctrl(Key::W)),
            item(Command::RenameFolder, None),
            item(Command::MoveFolderTo, None),
            item(Command::DeleteFolder, None),
            MenuEntry::Separator,
            item(Command::Settings, None),
            MenuEntry::Separator,
            item(
                Command::Quit,
                Some(KeyChord {
                    key: Key::F4,
                    ctrl: false,
                    shift: false,
                    alt: true,
                }),
            ),
        ],
    },
    Menu {
        kind: MenuKind::Edit,
        entries: &[
            item(Command::UndoMove, ctrl(Key::Z)),
            MenuEntry::Separator,
            item(Command::SelectAll, ctrl(Key::A)),
            item(Command::ClearSelection, plain(Key::Escape)),
            MenuEntry::Separator,
            item(Command::Metadata, plain(Key::M)),
            item(Command::MatchGpxTrack, None),
        ],
    },
    Menu {
        kind: MenuKind::Image,
        entries: &[
            MenuEntry::Submenu(SubmenuKind::Rating, RATING_ITEMS),
            MenuEntry::Submenu(SubmenuKind::Label, LABEL_ITEMS),
            item(Command::Reject, plain(Key::X)),
            item(Command::MovePicked, plain(Key::P)),
            item(Command::MoveToSubfolders, None),
            MenuEntry::Separator,
            item(Command::RotateLeft, ctrl(Key::ArrowLeft)),
            item(Command::RotateRight, ctrl(Key::ArrowRight)),
            item(Command::AdjustCaptureTime, None),
            MenuEntry::Separator,
            MenuEntry::ExternalPrograms,
            item(Command::ShowInExplorer, None),
            MenuEntry::Separator,
            item(Command::DeleteToRecycleBin, plain(Key::Delete)),
            item(Command::DeleteRejected, None),
        ],
    },
    Menu {
        kind: MenuKind::View,
        entries: &[
            item(Command::ToggleView, plain(Key::G)),
            item(Command::ToggleMap, plain(Key::T)),
            MenuEntry::Separator,
            MenuEntry::Filter,
            MenuEntry::Sort,
            MenuEntry::Separator,
            item(Command::NextTab, ctrl(Key::Tab)),
            item(
                Command::PreviousTab,
                Some(KeyChord {
                    key: Key::Tab,
                    ctrl: true,
                    shift: true,
                    alt: false,
                }),
            ),
            MenuEntry::Separator,
            item(Command::LibraryMode(LibraryMode::Folders), None),
            item(Command::LibraryMode(LibraryMode::Catalog), None),
            item(Command::ToggleColumns, plain(HIDE_KEY)),
            item(Command::LeftColumn, None),
            item(Command::ToggleInfo, plain(Key::I)),
            item(Command::Fullscreen, plain(Key::F11)),
            item(Command::ThumbnailButtons, None),
            item(Command::EditMarks, None),
            item(Command::ExportsAsImages, None),
            item(Command::ExportsOnThumbnails, None),
            MenuEntry::Separator,
            MenuEntry::Submenu(SubmenuKind::Theme, THEME_ITEMS),
        ],
    },
    Menu {
        kind: MenuKind::Catalog,
        entries: &[
            item(
                Command::SearchCatalog,
                Some(KeyChord {
                    key: Key::K,
                    ctrl: true,
                    shift: true,
                    alt: false,
                }),
            ),
            item(Command::SaveAsCollection, None),
            MenuEntry::Separator,
            item(Command::UpdateCatalog, None),
            item(Command::ReadCatalogAgain, None),
            MenuEntry::Separator,
            item(Command::RemoveFromCatalog, None),
        ],
    },
    Menu {
        kind: MenuKind::Help,
        entries: &[
            item(Command::CheckForUpdates, None),
            MenuEntry::Separator,
            item(Command::About, None),
        ],
    },
];

/// The right-click menu on an image in the contact sheet or the preview (the compare included):
/// the commands that act on images, in the order of ADR 0019 §2.9 and E-Q17. Every item has the
/// same key as its item in `MENUS` (E-Q18). Move to Subfolders, Delete Rejected Images,
/// Reload Folder (ADR 0026 §3.1, T241) and Buttons on Thumbnails (ADR 0017 §2.8, T245) act on
/// the folder or the view. Apply Template follows Metadata… (ADR 0017 U13-Q8, T303). The
/// preview's View submenu comes before Delete to Recycle Bin (ADR 0027 §4.6, T445).
pub const IMAGE_CONTEXT_MENU: &[MenuEntry] = &[
    MenuEntry::ExternalPrograms,
    item(Command::ShowInExplorer, None),
    MenuEntry::Separator,
    MenuEntry::Submenu(SubmenuKind::Rating, RATING_ITEMS),
    MenuEntry::Submenu(SubmenuKind::Label, LABEL_ITEMS),
    item(Command::Reject, plain(Key::X)),
    item(Command::MovePicked, plain(Key::P)),
    MenuEntry::Separator,
    item(Command::Metadata, plain(Key::M)),
    MenuEntry::Templates,
    MenuEntry::Separator,
    MenuEntry::PreviewView,
    item(Command::DeleteToRecycleBin, plain(Key::Delete)),
];

const SHOW_CROP_ITEM: MenuItem = MenuItem {
    command: Command::ShowCrop,
    key: shift(Key::C),
};

/// The preview commands in the image right-click menu's View submenu (ADR 0027 §4.6).
pub const PREVIEW_VIEW_MENU: &[MenuEntry] = &[
    item(Command::Fit, plain(Key::F)),
    item(Command::ToggleZoom, plain(Key::Z)),
    item(Command::ZoomIn, plain(Key::Plus)),
    item(Command::ZoomOut, plain(Key::Minus)),
    item(Command::ToggleAnchor, plain(Key::A)),
    MenuEntry::Separator,
    item(Command::ClipHighlights, plain(Key::J)),
    item(Command::ClipShadows, shift(Key::J)),
    item(Command::FocusMarking, plain(Key::E)),
    item(Command::FocusPoint, shift(Key::E)),
    MenuEntry::Item(SHOW_CROP_ITEM),
    MenuEntry::Separator,
    item(Command::FineDetails, plain(Key::D)),
    item(Command::Sharpening, plain(Key::U)),
    item(Command::Shadows, plain(Key::O)),
    MenuEntry::Submenu(SubmenuKind::Exposure, EXPOSURE_ITEMS),
    MenuEntry::Submenu(SubmenuKind::WhiteBalance, WHITE_BALANCE_ITEMS),
    MenuEntry::Submenu(SubmenuKind::Channel, CHANNEL_ITEMS),
    item(Command::ResetAdjustments, plain(Key::Backspace)),
    MenuEntry::Separator,
    item(Command::Compare, plain(Key::C)),
    item(Command::HoldImage, plain(Key::K)),
    item(Command::SwapImages, shift(Key::K)),
    item(Command::AboveBelow, plain(Key::V)),
    item(Command::LockZoom, plain(Key::L)),
    MenuEntry::Separator,
    item(Command::ShowExport, shift(Key::R)),
    item(Command::ToggleMode, plain(Key::R)),
];

/// The right-click menu entries for the contact sheet or the preview (ADR 0019 E-Q17).
pub fn image_context_entries(in_preview: bool, in_catalog: bool) -> Vec<MenuEntry> {
    image_context_entries_for_tab(in_preview, in_catalog, in_catalog, false, false, false)
}

/// Includes the command to show the image in the other library mode when the catalog is on,
/// Remove from Catalog in a Missing tab, and Remove Position on the map strip (ADR 0028 L5, T594).
pub fn image_context_entries_for_tab(
    in_preview: bool,
    in_catalog: bool,
    catalog_on: bool,
    in_missing: bool,
    on_map_strip: bool,
    outside_own_folder: bool,
) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    for &entry in IMAGE_CONTEXT_MENU {
        if entry == MenuEntry::PreviewView {
            if in_preview {
                entries.extend([entry, MenuEntry::Separator]);
            }
        } else {
            entries.push(entry);
            if catalog_on && entry == item(Command::ShowInExplorer, None) {
                let command = if in_catalog {
                    Command::ShowInFolders
                } else {
                    Command::ShowInCatalog
                };
                entries.push(item(command, None));
                if in_catalog && outside_own_folder {
                    entries.push(item(Command::ShowFolderInCatalog, None));
                }
            }
        }
    }
    if in_missing {
        entries.push(item(Command::RemoveFromCatalog, None));
    }
    if on_map_strip {
        entries.push(item(Command::RemovePosition, None));
    }
    entries
}

/// The menu bar's items in menu order, then the preview's right-click View items,
/// including the items of each submenu.
pub fn menu_items() -> Vec<MenuItem> {
    items_in(
        MENUS
            .iter()
            .flat_map(|menu| menu.entries)
            .chain(PREVIEW_VIEW_MENU),
    )
    .collect()
}

fn items_in<'a>(entries: impl Iterator<Item = &'a MenuEntry>) -> impl Iterator<Item = MenuItem> {
    entries.flat_map(|entry| {
        let items: &[MenuItem] = match entry {
            MenuEntry::Item(item) => std::slice::from_ref(item),
            MenuEntry::Submenu(_, items) => items,
            MenuEntry::Separator
            | MenuEntry::Filter
            | MenuEntry::Sort
            | MenuEntry::ExternalPrograms
            | MenuEntry::Templates
            | MenuEntry::PreviewView => &[],
        };
        items.iter().copied()
    })
}

/// The key a menu item, a right-click item or a thumbnail button's hover text shows (ADR 0017
/// U8-Q8, T280): the key map's first key of the item's action (`OpenIn(0)` and `OpenInAnother`
/// through [`KeyAction::of_command`]), `None` while the action has no key; else the item's own
/// fixed key (Escape, Ctrl+Tab, Ctrl+Shift+Tab, Alt+F4) or none.
pub fn menu_key(item: MenuItem, map: &KeyMap) -> Option<KeyChord> {
    match KeyAction::of_command(item.command) {
        Some(action) => map.first_key(action),
        None => item.key,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn search_acts_in_both_views() {
        assert_eq!(super::Command::Search.acts_in(), super::Where::Both);
    }

    #[test]
    fn filter_window_acts_in_both_views() {
        assert_eq!(Command::FilterWindow.acts_in(), Where::Both);
    }

    use super::*;
    use crate::settings::ShellSettings;

    /// With the default map every item shows the key it showed before the map (T280), the
    /// right-click menu's items and "Open in Another Program…" included.
    #[test]
    fn the_default_map_gives_every_menu_item_its_old_key() {
        let map = KeyMap::default();
        let context_items = image_context_entries_for_tab(true, true, true, true, true, true)
            .into_iter()
            .flat_map(|entry| match entry {
                MenuEntry::Item(item) => vec![item],
                MenuEntry::Submenu(_, sub) => sub.to_vec(),
                _ => Vec::new(),
            });
        for item in menu_items().into_iter().chain(context_items) {
            assert_eq!(menu_key(item, &map), item.key, "{:?}", item.command);
        }
        let open_in_another = MenuItem {
            command: Command::OpenInAnother,
            key: None,
        };
        assert_eq!(menu_key(open_in_another, &map), Some(OPEN_IN_KEY));
    }

    /// A moved, a cleared and a fixed item, and both "Open in" items (T280).
    #[test]
    fn menu_key_follows_the_map() {
        let find = |command| {
            menu_items()
                .into_iter()
                .find(|item| item.command == command)
                .unwrap()
        };
        let q = KeyChord {
            key: Key::Q,
            ctrl: false,
            shift: false,
            alt: false,
        };
        let ctrl_shift_e = KeyChord {
            key: Key::E,
            ctrl: true,
            shift: true,
            alt: false,
        };
        let mut map = KeyMap::default();
        map.clear(KeyAction::Fit, 0);
        map.set(KeyAction::Fit, 0, q).unwrap();
        map.clear(KeyAction::Reject, 0);
        map.clear(KeyAction::OpenIn, 0);
        map.set(KeyAction::OpenIn, 0, ctrl_shift_e).unwrap();
        assert_eq!(menu_key(find(Command::Fit), &map), Some(q));
        assert_eq!(menu_key(find(Command::Reject), &map), None);
        // A fixed key no map changes.
        assert_eq!(
            menu_key(find(Command::ClearSelection), &map),
            plain(Key::Escape)
        );
        assert_eq!(menu_key(find(Command::NextTab), &map), ctrl(Key::Tab));
        for command in [Command::OpenInAnother, Command::OpenIn(0)] {
            let item = MenuItem { command, key: None };
            assert_eq!(menu_key(item, &map), Some(ctrl_shift_e), "{command:?}");
        }
        // The second program's item has no key.
        let second = MenuItem {
            command: Command::OpenIn(1),
            key: None,
        };
        assert_eq!(menu_key(second, &map), None);
    }

    fn rect(x: i32, y: i32, width: u32, height: u32, scale: f32) -> WindowRect {
        WindowRect {
            x,
            y,
            width,
            height,
            scale,
        }
    }

    #[test]
    fn contrast_ratio_of_known_colours() {
        let black = Color32::BLACK;
        let white = Color32::WHITE;
        assert!((contrast_ratio(black, white) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(white, black) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(white, white) - 1.0).abs() < 0.001);
        // The classic limit case: #777777 on white is just under 4.5:1.
        let ratio = contrast_ratio(Color32::from_gray(0x77), white);
        assert!((ratio - 4.48).abs() < 0.01, "{ratio}");
        assert!(ratio < TEXT_CONTRAST);
    }

    #[test]
    fn every_text_pair_of_both_themes_reaches_4_5() {
        for theme in THEMES {
            for (what, text, background) in text_pairs(theme) {
                let ratio = contrast_ratio(text, background);
                assert!(
                    ratio >= TEXT_CONTRAST,
                    "{theme:?}: {what} is {ratio:.2}:1, below 4.5:1"
                );
            }
        }
    }

    #[test]
    fn every_non_text_pair_of_both_themes_reaches_3() {
        for theme in THEMES {
            for (what, colour, background) in non_text_pairs(theme) {
                let ratio = contrast_ratio(colour, background);
                assert!(
                    ratio >= NON_TEXT_CONTRAST,
                    "{theme:?}: {what} is {ratio:.2}:1, below 3:1"
                );
            }
        }
    }

    #[test]
    fn backgrounds_and_text_are_neutral_greys() {
        for theme in THEMES {
            let p = palette(theme);
            for colour in [
                p.panel,
                p.card,
                p.extreme,
                p.inactive,
                p.hovered,
                p.active,
                p.text,
                p.weak_text,
                p.border,
                p.field_border,
                image_area::BACKGROUND,
                image_area::CELL,
                image_area::CELL_HOVERED,
                image_area::TEXT,
            ] {
                assert!(
                    colour.r() == colour.g() && colour.g() == colour.b(),
                    "{theme:?}: {colour:?} is not neutral"
                );
            }
        }
    }

    #[test]
    fn settings_card_uses_the_theme_and_section_frame_dimensions() {
        for (theme, fill) in [(Theme::Dark, grey(0x23)), (Theme::Light, grey(0xfa))] {
            let palette = palette(theme);
            let frame = settings_card(&palette);
            assert_eq!(palette.card, fill);
            assert_eq!(frame.fill, palette.card);
            assert_eq!(frame.stroke, egui::Stroke::new(1.0, palette.border));
            assert_eq!(frame.corner_radius, egui::CornerRadius::same(4));
            assert_eq!(frame.inner_margin, egui::Margin::same(10));
        }
    }

    #[test]
    fn settings_card_colours_are_in_the_contrast_pairs_of_both_themes() {
        for theme in THEMES {
            let p = palette(theme);
            let text = text_pairs(theme);
            assert!(text.contains(&("text on a card", p.text, p.card)));
            assert!(text.contains(&("weak text on a card", p.weak_text, p.card)));
            let non_text = non_text_pairs(theme);
            assert!(non_text.contains(&("accent on a card", p.accent, p.card)));
            assert!(non_text.contains(&("field border on a card", p.field_border, p.card)));
        }
    }

    /// The owner's values from the Style Lab (ADR 0017 U19-Q1–U19-Q3, T395).
    #[test]
    fn the_dark_palette_has_the_owners_lab_values() {
        let dark = palette_today(Theme::Dark);
        assert_eq!(dark.panel, grey(0x1b));
        assert_eq!(dark.card, grey(0x23));
        assert_eq!(dark.extreme, grey(0x12));
        assert_eq!(dark.inactive, grey(0x2c));
        assert_eq!(dark.hovered, grey(0x36));
        assert_eq!(dark.active, grey(0x40));
        assert_eq!(dark.border, grey(0x3c));
        assert_eq!(dark.field_border, grey(0x70));
        let light = palette_today(Theme::Light);
        assert_eq!(light.border, grey(0xd8));
        assert_eq!(light.field_border, grey(0x8a));
        assert_eq!(image_area::BACKGROUND, Color32::from_gray(0x14));
    }

    /// The softer square, the cell under the pointer and the wider frames (ADR 0017 U19-Q6 and
    /// U19-Q9, T396).
    #[test]
    fn the_cell_and_the_cell_under_the_pointer_have_the_owners_values() {
        assert_eq!(image_area::CELL, Color32::from_gray(0x26));
        assert_eq!(image_area::CELL_HOVERED, Color32::from_gray(0x32));
        assert_eq!(
            image_area::ImageAreaColours::today().cell_hovered,
            image_area::CELL_HOVERED
        );
        assert_eq!(crate::style_lab::LabValues::default().marked_width, 3.0);
    }

    #[test]
    fn the_cell_pairs_are_in_the_contrast_pairs_of_both_themes() {
        let (text, marked) = (image_area::TEXT, image_area::MARKED);
        let (cell, cell_hovered) = (image_area::CELL, image_area::CELL_HOVERED);
        let symbol = image_area::THUMB_BUTTON_SYMBOL;
        let disc = image_area::THUMB_BUTTON_DISC;
        let hovered = image_area::THUMB_BUTTON_DISC_HOVERED;
        for theme in THEMES {
            assert!(text_pairs(theme).contains(&(
                "text on a thumbnail cell under the pointer",
                text,
                cell_hovered
            )));
            let non_text = non_text_pairs(theme);
            for pair in [
                (
                    "thumbnail button symbol on its disc over the empty cell under the pointer",
                    symbol,
                    over(disc, cell_hovered),
                ),
                (
                    "thumbnail button symbol on its hovered disc over the empty cell under the pointer",
                    symbol,
                    over(hovered, cell_hovered),
                ),
                ("current cell frame on a thumbnail cell", marked, cell),
                (
                    "current cell frame on a thumbnail cell under the pointer",
                    marked,
                    cell_hovered,
                ),
            ] {
                assert!(non_text.contains(&pair), "{theme:?}: {} is missing", pair.0);
            }
        }
    }

    #[test]
    fn field_border_reaches_3_to_1_on_panel_card_and_field_in_both_themes() {
        for theme in THEMES {
            let p = palette(theme);
            let pairs = non_text_pairs(theme);
            for pair in [
                ("field border on panel", p.field_border, p.panel),
                ("field border on a card", p.field_border, p.card),
                ("field border around a field", p.field_border, p.extreme),
            ] {
                assert!(pairs.contains(&pair), "{theme:?}: {} is missing", pair.0);
                assert!(contrast_ratio(pair.1, pair.2) >= NON_TEXT_CONTRAST);
            }
            assert!(pairs.iter().all(|(_, colour, _)| *colour != p.border));
        }
    }

    /// The folders' yellow in the library and the icons' pairs (ADR 0017 U19-Q8, T398).
    #[test]
    fn the_folder_icon_has_the_owners_yellow() {
        assert_eq!(
            palette_today(Theme::Dark).folder_icon,
            Color32::from_rgb(0xc9, 0xb2, 0x6a)
        );
        assert_eq!(
            palette_today(Theme::Light).folder_icon,
            Color32::from_rgb(0x87, 0x72, 0x31)
        );
        for theme in THEMES {
            let p = palette(theme);
            let pairs = non_text_pairs(theme);
            for pair in [
                ("folder icon on panel", p.folder_icon, p.panel),
                ("folder icon on a hovered row", p.folder_icon, p.hovered),
                ("drive icon on panel", p.weak_text, p.panel),
                ("drive icon on a hovered row", p.weak_text, p.hovered),
                ("icon on the selected row", p.selection_text, p.selection),
            ] {
                assert!(pairs.contains(&pair), "{theme:?}: {} is missing", pair.0);
            }
        }
    }

    #[test]
    fn visuals_use_the_palette() {
        for theme in THEMES {
            let p = palette(theme);
            let v = visuals(theme);
            assert_eq!(v.dark_mode, theme == Theme::Dark);
            assert_eq!(v.panel_fill, p.panel);
            assert_eq!(v.widgets.noninteractive.fg_stroke.color, p.text);
            assert_eq!(v.widgets.inactive.fg_stroke.color, p.text);
            assert_eq!(v.weak_text_color, Some(p.weak_text));
            assert_eq!(v.selection.bg_fill, p.selection);
            assert_eq!(v.warn_fg_color, p.warning);
            assert_eq!(v.error_fg_color, p.error);
        }
    }

    #[test]
    fn visuals_have_no_striped_grids() {
        for theme in [Theme::Dark, Theme::Light] {
            assert!(!visuals(theme).grid.striped);
        }
    }

    #[test]
    fn text_sizes_are_set() {
        let mut style = egui::Style::default();
        apply_text_sizes(&mut style);
        let size = |name| style.text_styles.get(&name).map(|font| font.size);
        assert_eq!(size(egui::TextStyle::Body), Some(14.0));
        assert_eq!(size(egui::TextStyle::Button), Some(14.0));
        assert_eq!(size(egui::TextStyle::Small), Some(11.0));
        assert_eq!(size(egui::TextStyle::Heading), Some(16.0));
    }

    #[test]
    fn column_widths_are_clamped_to_the_minimum_and_40_percent() {
        assert_eq!(column_width_range(1000.0), (160.0, 400.0));
        assert_eq!(clamp_column_width(100.0, 1000.0), 160.0);
        assert_eq!(clamp_column_width(250.0, 1000.0), 250.0);
        assert_eq!(clamp_column_width(600.0, 1000.0), 400.0);
        // A window narrower than two minimum columns keeps the minimum.
        assert_eq!(column_width_range(300.0), (160.0, 160.0));
        assert_eq!(clamp_column_width(250.0, 300.0), 160.0);
        assert_eq!(clamp_column_width(f32::NAN, 1000.0), 160.0);
        assert_eq!(column_width_range(f32::INFINITY), (160.0, 160.0));
    }

    /// The Action column's width on the page Keyboard Shortcuts (ADR 0017 U8-Q15, T286).
    #[test]
    fn the_key_action_width_is_clamped_to_the_minimum_and_the_room_left_by_the_keys() {
        // Inside the range: kept.
        assert_eq!(key_action_width(250.0, 800.0, 400.0), 250.0);
        // Below the minimum: the minimum.
        assert_eq!(key_action_width(50.0, 800.0, 400.0), KEY_ACTION_WIDTH_MIN);
        // Above `page_width − keys_width`: that.
        assert_eq!(key_action_width(500.0, 800.0, 400.0), 400.0);
        // A page too narrow for the minimum: the minimum.
        assert_eq!(key_action_width(250.0, 300.0, 400.0), KEY_ACTION_WIDTH_MIN);
        // Not finite: the default, then clamped.
        assert_eq!(
            key_action_width(f32::NAN, 800.0, 400.0),
            KEY_ACTION_WIDTH_DEFAULT
        );
        assert_eq!(
            key_action_width(f32::INFINITY, 800.0, 400.0),
            KEY_ACTION_WIDTH_DEFAULT
        );
        assert_eq!(
            key_action_width(f32::NEG_INFINITY, 800.0, 400.0),
            KEY_ACTION_WIDTH_DEFAULT
        );
        assert_eq!(
            key_action_width(f32::NAN, 500.0, 400.0),
            KEY_ACTION_WIDTH_MIN
        );
        assert_eq!(key_action_width(f32::NAN, 600.0, 400.0), 200.0);
    }

    #[test]
    fn settings_menu_lists_pages_in_order() {
        assert_eq!(
            SettingsPage::ALL,
            [
                SettingsPage::General,
                SettingsPage::ExternalPrograms,
                SettingsPage::MetadataWindow,
                SettingsPage::KeyboardShortcuts,
                SettingsPage::Preview,
                SettingsPage::MarksAndHistogram,
                SettingsPage::Catalog,
                SettingsPage::Map,
            ]
        );
    }

    #[test]
    fn settings_menu_width_adds_padding_to_the_widest_name() {
        assert_eq!(settings_menu_width(&[70.0, 120.0, 92.0], 5.0), 130.0);
        assert_eq!(settings_menu_width(&[32.5], 6.0), 44.5);
        assert_eq!(settings_menu_width(&[], 3.0), 6.0);
    }

    fn nondefault_preview_and_marks() -> ShellSettings {
        use crate::clipping::{MarkColour, MarkColours};
        use crate::histogram::HistogramScale;
        use rawstride_viewcore::{Levels, Sharpening};

        ShellSettings {
            theme: Theme::Light,
            sharpening: Sharpening {
                amount: 95,
                radius_tenths: 12,
                threshold: 5,
            },
            shadows_amount: 60,
            auto_exposure_at_start: false,
            levels: Levels {
                clip_percent: 95,
                shadow_ev: 10,
            },
            focus_threshold: 280,
            mark_colours: MarkColours {
                highlights: MarkColour::Yellow,
                shadows: MarkColour::Cyan,
                focus: MarkColour::Magenta,
                focus_point: MarkColour::Yellow,
            },
            histogram_scale: HistogramScale::Ev,
            ..ShellSettings::default()
        }
    }

    #[test]
    fn restore_preview_defaults_changes_only_preview_settings() {
        let mut settings = nondefault_preview_and_marks();
        let defaults = ShellSettings::default();
        let expected = ShellSettings {
            sharpening: defaults.sharpening,
            shadows_amount: defaults.shadows_amount,
            auto_exposure_at_start: defaults.auto_exposure_at_start,
            ..settings.clone()
        };

        restore_preview_defaults(&mut settings);

        assert_eq!(settings, expected);
    }

    #[test]
    fn restore_marks_defaults_changes_only_marks_and_histogram_settings() {
        let mut settings = nondefault_preview_and_marks();
        let defaults = ShellSettings::default();
        let expected = ShellSettings {
            levels: defaults.levels,
            focus_threshold: defaults.focus_threshold,
            mark_colours: defaults.mark_colours,
            histogram_scale: defaults.histogram_scale,
            ..settings.clone()
        };

        restore_marks_defaults(&mut settings);

        assert_eq!(settings, expected);
    }

    #[test]
    fn settings_window_fits_large_small_and_tiny_program_windows() {
        assert_eq!(
            settings_window_size(egui::vec2(1024.0, 768.0)),
            SETTINGS_WINDOW_DEFAULT
        );
        assert_eq!(
            settings_window_size(egui::vec2(630.0, 390.0)),
            SETTINGS_WINDOW_MIN
        );
        let narrow = egui::vec2(300.0, 768.0);
        assert_eq!(
            settings_window_size(narrow),
            egui::vec2(narrow.x, SETTINGS_WINDOW_DEFAULT.y)
        );
        let tiny = egui::vec2(240.0, 160.0);
        assert_eq!(settings_window_size(tiny), tiny);
    }

    /// A large program window gives the default size (ADR 0017 U8-Q14, U16-Q3).
    #[test]
    fn the_settings_window_has_its_default_size_in_a_large_program_window() {
        let size = settings_window_size(egui::vec2(1920.0, 1080.0));
        assert_eq!(size, egui::vec2(740.0, 560.0));
        // Exactly the default plus the margins.
        assert_eq!(settings_window_size(egui::vec2(788.0, 608.0)), size);
    }

    /// A mid-sized program window gives each side 2 × 24 points less (T283).
    #[test]
    fn the_settings_window_leaves_a_margin_in_a_mid_sized_program_window() {
        let size = settings_window_size(egui::vec2(700.0, 500.0));
        assert_eq!(size, egui::vec2(652.0, 452.0));
        // Each side apart: a wide but low window keeps the default width.
        let size = settings_window_size(egui::vec2(1920.0, 500.0));
        assert_eq!(size, egui::vec2(740.0, 452.0));
    }

    /// A program window that leaves exactly the minimum gives the minimum (T283).
    #[test]
    fn the_settings_window_has_its_minimum_when_the_margins_leave_exactly_it() {
        let size = settings_window_size(egui::vec2(648.0, 408.0));
        assert_eq!(size, egui::vec2(600.0, 360.0));
    }

    /// A program window between the minimum and the minimum plus the margins gives the minimum
    /// (T283).
    #[test]
    fn the_settings_window_keeps_its_minimum_in_a_program_window_just_above_it() {
        let size = settings_window_size(egui::vec2(620.0, 380.0));
        assert_eq!(size, egui::vec2(600.0, 360.0));
        let size = settings_window_size(egui::vec2(600.0, 360.0));
        assert_eq!(size, egui::vec2(600.0, 360.0));
    }

    /// In a program window smaller than the minimum, fitting wins: the program window's own size
    /// (T283).
    #[test]
    fn the_settings_window_fits_a_program_window_smaller_than_its_minimum() {
        let size = settings_window_size(egui::vec2(500.0, 340.0));
        assert_eq!(size, egui::vec2(500.0, 340.0));
        // Each side apart: only the low side shrinks below the minimum.
        let size = settings_window_size(egui::vec2(900.0, 340.0));
        assert_eq!(size, egui::vec2(740.0, 340.0));
    }

    #[test]
    fn column_state_toggles() {
        assert_eq!(ColumnState::Open.toggled(), ColumnState::Collapsed);
        assert_eq!(ColumnState::Collapsed.toggled(), ColumnState::Open);
    }

    #[test]
    fn start_window_without_a_saved_window_is_maximized() {
        let shell = ShellSettings::default();
        assert_eq!(start_window(&shell, |_| true), StartWindow::Maximized);
    }

    #[test]
    fn start_window_when_it_was_maximized_is_maximized() {
        let shell = ShellSettings {
            window: Some(rect(100, 80, 1200, 800, 1.0)),
            window_maximized: true,
            ..ShellSettings::default()
        };
        assert_eq!(start_window(&shell, |_| true), StartWindow::Maximized);
    }

    #[test]
    fn start_window_on_a_screen_uses_the_saved_rectangle() {
        let shell = ShellSettings {
            window: Some(rect(100, 80, 1200, 800, 1.5)),
            ..ShellSettings::default()
        };
        let seen = std::cell::Cell::new(None);
        let start = start_window(&shell, |pixels| {
            seen.set(Some(pixels));
            true
        });
        assert_eq!(
            start,
            StartWindow::At {
                position: [100.0, 80.0],
                size: [1200.0, 800.0],
            }
        );
        // Checked in pixels from the saved scale.
        assert_eq!(seen.get(), Some([150, 120, 1950, 1320]));
    }

    #[test]
    fn start_window_off_every_screen_is_maximized() {
        let shell = ShellSettings {
            window: Some(rect(-5000, -5000, 1200, 800, 1.0)),
            ..ShellSettings::default()
        };
        assert_eq!(start_window(&shell, |_| false), StartWindow::Maximized);
    }

    #[test]
    fn start_window_smaller_than_400_by_300_is_maximized() {
        for (width, height) in [(399, 800), (1200, 299), (0, 0)] {
            let shell = ShellSettings {
                window: Some(rect(100, 80, width, height, 1.0)),
                ..ShellSettings::default()
            };
            assert_eq!(
                start_window(&shell, |_| true),
                StartWindow::Maximized,
                "{width} × {height}"
            );
        }
        let shell = ShellSettings {
            window: Some(rect(100, 80, 400, 300, 1.0)),
            ..ShellSettings::default()
        };
        assert!(matches!(
            start_window(&shell, |_| true),
            StartWindow::At { .. }
        ));
    }

    #[test]
    fn a_bad_saved_scale_counts_as_one() {
        let shell = ShellSettings {
            window: Some(rect(10, 20, 500, 400, 0.0)),
            ..ShellSettings::default()
        };
        let seen = std::cell::Cell::new(None);
        let _ = start_window(&shell, |pixels| {
            seen.set(Some(pixels));
            true
        });
        assert_eq!(seen.get(), Some([10, 20, 510, 420]));
    }

    #[test]
    fn the_six_menus_are_in_order_and_every_command_is_listed_once() {
        let kinds: Vec<MenuKind> = MENUS.iter().map(|menu| menu.kind).collect();
        assert_eq!(
            kinds,
            vec![
                MenuKind::File,
                MenuKind::Edit,
                MenuKind::Image,
                MenuKind::View,
                MenuKind::Catalog,
                MenuKind::Help
            ]
        );
        assert_eq!(
            MENUS[4].entries,
            &[
                item(
                    Command::SearchCatalog,
                    Some(KeyChord {
                        key: Key::K,
                        ctrl: true,
                        shift: true,
                        alt: false,
                    }),
                ),
                item(Command::SaveAsCollection, None),
                MenuEntry::Separator,
                item(Command::UpdateCatalog, None),
                item(Command::ReadCatalogAgain, None),
                MenuEntry::Separator,
                item(Command::RemoveFromCatalog, None),
            ]
        );
        let items = menu_items();
        for (index, item) in items.iter().enumerate() {
            assert!(
                !items[index + 1..]
                    .iter()
                    .any(|other| other.command == item.command),
                "{:?} is listed twice",
                item.command
            );
        }
        // Every key is shown on at most one item.
        for (index, item) in items.iter().enumerate() {
            if let Some(key) = item.key {
                assert!(
                    !items[index + 1..]
                        .iter()
                        .any(|other| other.key == Some(key)),
                    "{key:?} is shown twice"
                );
            }
        }
        assert!(
            MENUS
                .iter()
                .any(|menu| menu.entries.contains(&MenuEntry::Filter))
        );
    }

    /// Help is last and contains the two unkeyed items with a separator (ADR 0031, T432).
    #[test]
    fn the_help_menu_is_last_and_holds_check_for_updates_and_about() {
        let Some(last) = MENUS.last() else {
            panic!("the menu bar has no menus");
        };
        assert_eq!(last.kind, MenuKind::Help);
        assert_eq!(
            last.entries,
            &[
                MenuEntry::Item(MenuItem {
                    command: Command::CheckForUpdates,
                    key: None,
                }),
                MenuEntry::Separator,
                MenuEntry::Item(MenuItem {
                    command: Command::About,
                    key: None,
                }),
            ]
        );
    }

    /// The build facts the window "About RawStride" shows (ADR 0031 RL-Q9, T225): the commit is
    /// `UNKNOWN_COMMIT` or 12 hex digits, and the version, repository and authors come from
    /// `Cargo.toml`.
    #[test]
    fn the_build_facts_are_well_formed() {
        assert!(
            COMMIT == UNKNOWN_COMMIT
                || (COMMIT.len() == 12
                    && COMMIT.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))),
            "{COMMIT:?}"
        );
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
        assert!(!VERSION.is_empty());
        assert!(REPOSITORY.starts_with("https://"), "{REPOSITORY:?}");
        assert!(!AUTHORS.is_empty());
    }

    #[test]
    fn commands_act_in_the_right_view() {
        assert_eq!(Command::SelectAll.acts_in(), Where::Grid);
        assert_eq!(Command::ClearSelection.acts_in(), Where::Grid);
        assert_eq!(Command::ToggleMap.acts_in(), Where::Grid);
        assert_eq!(Command::Fit.acts_in(), Where::Loupe);
        assert_eq!(Command::ZoomIn.acts_in(), Where::Loupe);
        assert_eq!(Command::ToggleMode.acts_in(), Where::Loupe);
        assert_eq!(Command::Stars(3).acts_in(), Where::Both);
        assert_eq!(Command::Metadata.acts_in(), Where::Both);
        assert_eq!(Command::ToggleInfo.acts_in(), Where::Both);
        assert_eq!(Command::OpenFolder.acts_in(), Where::Both);
        assert_eq!(Command::MovePicked.acts_in(), Where::Both);
        assert_eq!(Command::MoveToSubfolders.acts_in(), Where::Both);
        assert_eq!(Command::UndoMove.acts_in(), Where::Both);
        assert_eq!(Command::DeleteToRecycleBin.acts_in(), Where::Both);
    }

    /// "Reload Folder" is in the File menu right after "Open Folder…" with F5, acts in both views,
    /// and is not in the right-click menu on images (ADR 0026 §3.1, F-Q1, T241).
    #[test]
    fn reload_folder_follows_open_folder_with_f5_and_is_not_in_the_image_context_menu() {
        let Some(file) = MENUS.iter().find(|menu| menu.kind == MenuKind::File) else {
            panic!("there is a File menu");
        };
        assert_eq!(
            file.entries.get(..2),
            Some(
                &[
                    item(Command::OpenFolder, ctrl(Key::O)),
                    item(Command::ReloadFolder, plain(Key::F5)),
                ][..]
            )
        );
        assert_eq!(Command::ReloadFolder.acts_in(), Where::Both);
        for entry in IMAGE_CONTEXT_MENU {
            if let MenuEntry::Item(menu_item) = entry {
                assert_ne!(menu_item.command, Command::ReloadFolder);
            }
        }
    }

    /// "Metadata Template…" is in the File menu right after "Import…", with no key (ADR 0017 U13,
    /// part U13c, T293).
    #[test]
    fn metadata_template_follows_import_in_the_file_menu_without_a_key() {
        let Some(file) = MENUS.iter().find(|menu| menu.kind == MenuKind::File) else {
            panic!("there is a File menu");
        };
        let Some(import) = file
            .entries
            .iter()
            .position(|entry| *entry == item(Command::Import, ctrl(Key::I)))
        else {
            panic!("there is Import… in the File menu");
        };
        assert_eq!(
            file.entries.get(import + 1),
            Some(&item(Command::MetadataTemplate, None))
        );
        assert_eq!(KeyAction::of_command(Command::MetadataTemplate), None);
        assert_eq!(
            menu_key(
                MenuItem {
                    command: Command::MetadataTemplate,
                    key: None,
                },
                &KeyMap::default()
            ),
            None
        );
    }

    /// A large program window gives the template window its default size, wide enough for two
    /// columns (ADR 0017 U13-Q13, T293).
    #[test]
    fn the_template_window_opens_wide_enough_for_two_columns() {
        let size = template_window_size(egui::vec2(1920.0, 1080.0));
        assert_eq!(size, TEMPLATE_WINDOW_DEFAULT);
        assert!(size.x >= 2.0 * TEMPLATE_COLUMN_MIN_WIDTH);
        // Wider than the Settings window, whose cap gives one column.
        const { assert!(SETTINGS_WINDOW_DEFAULT.x < 2.0 * TEMPLATE_COLUMN_MIN_WIDTH) };
        // Exactly the default plus the margins.
        assert_eq!(
            template_window_size(TEMPLATE_WINDOW_DEFAULT + egui::Vec2::splat(48.0)),
            size
        );
    }

    /// A smaller program window gives the template window each side 2 × 24 points less, then its
    /// minimum, and never more than the program window itself (T293).
    #[test]
    fn the_template_window_is_clamped_to_a_small_program_window() {
        assert_eq!(
            template_window_size(egui::vec2(700.0, 600.0)),
            egui::vec2(652.0, 552.0)
        );
        assert_eq!(
            template_window_size(egui::vec2(450.0, 380.0)),
            TEMPLATE_WINDOW_MIN
        );
        assert_eq!(
            template_window_size(egui::vec2(400.0, 300.0)),
            egui::vec2(400.0, 300.0)
        );
        // Each side apart: a wide but low window keeps the default width.
        assert_eq!(
            template_window_size(egui::vec2(1920.0, 500.0)),
            egui::vec2(TEMPLATE_WINDOW_DEFAULT.x, 452.0)
        );
    }

    /// A large program window gives the metadata window its default size, wide enough for two
    /// columns less the margins, 640 high (ADR 0017 U10b-Q10, T304).
    #[test]
    fn the_metadata_window_opens_wide_enough_for_two_columns() {
        let size = metadata_window_size(egui::vec2(1920.0, 1080.0));
        assert_eq!(size, METADATA_WINDOW_DEFAULT);
        assert!(size.x - 2.0 * TEMPLATE_WINDOW_MARGIN >= 2.0 * TEMPLATE_COLUMN_MIN_WIDTH);
        assert_eq!(METADATA_WINDOW_DEFAULT.y, 640.0);
        // Exactly the default plus the margins.
        assert_eq!(
            metadata_window_size(METADATA_WINDOW_DEFAULT + egui::Vec2::splat(48.0)),
            METADATA_WINDOW_DEFAULT
        );
    }

    /// A small program window gives the metadata window a size no larger than itself (T304).
    #[test]
    fn the_metadata_window_fits_a_small_program_window() {
        let screen = egui::vec2(600.0, 400.0);
        let size = metadata_window_size(screen);
        assert!(size.x <= screen.x && size.y <= screen.y);
        assert_eq!(size, egui::vec2(552.0, 360.0));
        let tiny = egui::vec2(400.0, 300.0);
        assert_eq!(metadata_window_size(tiny), tiny);
    }

    /// Buttons on Thumbnails is a check item of the View menu right after Full Screen, with no
    /// key; it acts in both views and is not in the right-click menu (ADR 0017 §2.8, U15-Q7,
    /// T245).
    #[test]
    fn buttons_on_thumbnails_follows_full_screen_in_the_view_menu() {
        let Some(view) = MENUS.iter().find(|menu| menu.kind == MenuKind::View) else {
            panic!("there is a View menu");
        };
        let Some(at) = view
            .entries
            .iter()
            .position(|entry| *entry == item(Command::Fullscreen, plain(Key::F11)))
        else {
            panic!("Full Screen is in the View menu");
        };
        assert_eq!(
            view.entries.get(at + 1),
            Some(&item(Command::ThumbnailButtons, None))
        );
        assert_eq!(Command::ThumbnailButtons.acts_in(), Where::Both);
        for entry in IMAGE_CONTEXT_MENU {
            if let MenuEntry::Item(menu_item) = entry {
                assert_ne!(menu_item.command, Command::ThumbnailButtons);
            }
        }
    }

    #[test]
    fn edit_marks_follow_thumbnail_buttons_in_the_view_menu() {
        let view = MENUS
            .iter()
            .find(|menu| menu.kind == MenuKind::View)
            .unwrap();
        assert!(view.entries.windows(2).any(|entries| {
            entries
                == [
                    item(Command::ThumbnailButtons, None),
                    item(Command::EditMarks, None),
                ]
        }));
        assert_eq!(Command::EditMarks.acts_in(), Where::Both);
        assert!(!IMAGE_CONTEXT_MENU.iter().any(|entry| {
            matches!(entry, MenuEntry::Item(menu_item) if menu_item.command == Command::EditMarks)
        }));
    }

    #[test]
    fn only_the_preview_view_menu_contains_preview_only_commands() {
        for item in items_in(MENUS.iter().flat_map(|menu| menu.entries)) {
            assert_ne!(item.command.acts_in(), Where::Loupe, "{item:?}");
        }
        for item in items_in(PREVIEW_VIEW_MENU.iter()) {
            assert_eq!(item.command.acts_in(), Where::Loupe, "{item:?}");
        }
    }

    #[test]
    fn the_preview_view_menu_has_five_command_groups_in_order() {
        assert_eq!(
            PREVIEW_VIEW_MENU,
            &[
                item(Command::Fit, plain(Key::F)),
                item(Command::ToggleZoom, plain(Key::Z)),
                item(Command::ZoomIn, plain(Key::Plus)),
                item(Command::ZoomOut, plain(Key::Minus)),
                item(Command::ToggleAnchor, plain(Key::A)),
                MenuEntry::Separator,
                item(Command::ClipHighlights, plain(Key::J)),
                item(Command::ClipShadows, shift(Key::J)),
                item(Command::FocusMarking, plain(Key::E)),
                item(Command::FocusPoint, shift(Key::E)),
                item(Command::ShowCrop, shift(Key::C)),
                MenuEntry::Separator,
                item(Command::FineDetails, plain(Key::D)),
                item(Command::Sharpening, plain(Key::U)),
                item(Command::Shadows, plain(Key::O)),
                MenuEntry::Submenu(SubmenuKind::Exposure, EXPOSURE_ITEMS),
                MenuEntry::Submenu(SubmenuKind::WhiteBalance, WHITE_BALANCE_ITEMS),
                MenuEntry::Submenu(SubmenuKind::Channel, CHANNEL_ITEMS),
                item(Command::ResetAdjustments, plain(Key::Backspace)),
                MenuEntry::Separator,
                item(Command::Compare, plain(Key::C)),
                item(Command::HoldImage, plain(Key::K)),
                item(Command::SwapImages, shift(Key::K)),
                item(Command::AboveBelow, plain(Key::V)),
                item(Command::LockZoom, plain(Key::L)),
                MenuEntry::Separator,
                item(Command::ShowExport, shift(Key::R)),
                item(Command::ToggleMode, plain(Key::R)),
            ]
        );
    }

    #[test]
    fn show_export_follows_lock_zoom_and_has_the_only_shift_r_menu_key() {
        let shift_r = shift(Key::R);
        assert!(PREVIEW_VIEW_MENU.windows(3).any(|entries| {
            entries
                == [
                    item(Command::LockZoom, plain(Key::L)),
                    MenuEntry::Separator,
                    item(Command::ShowExport, shift_r),
                ]
        }));
        assert_eq!(Command::ShowExport.acts_in(), Where::Loupe);
        let on_shift_r: Vec<_> = menu_items()
            .into_iter()
            .filter(|item| item.key == shift_r)
            .map(|item| item.command)
            .collect();
        assert_eq!(on_shift_r, vec![Command::ShowExport]);
    }

    #[test]
    fn exports_on_thumbnails_follows_exports_as_images_in_the_view_menu_only() {
        let view = MENUS
            .iter()
            .find(|menu| menu.kind == MenuKind::View)
            .unwrap();
        assert!(view.entries.windows(2).any(|entries| {
            entries
                == [
                    item(Command::ExportsAsImages, None),
                    item(Command::ExportsOnThumbnails, None),
                ]
        }));
        assert_eq!(Command::ExportsOnThumbnails.acts_in(), Where::Both);
        assert!(!IMAGE_CONTEXT_MENU.iter().any(|entry| {
            matches!(entry, MenuEntry::Item(menu_item) if menu_item.command == Command::ExportsOnThumbnails)
        }));
    }

    #[test]
    fn exports_as_images_follows_edit_marks_in_the_view_menu_only() {
        let view = MENUS
            .iter()
            .find(|menu| menu.kind == MenuKind::View)
            .unwrap();
        assert!(view.entries.windows(2).any(|entries| {
            entries
                == [
                    item(Command::EditMarks, None),
                    item(Command::ExportsAsImages, None),
                ]
        }));
        assert_eq!(Command::ExportsAsImages.acts_in(), Where::Both);
        assert!(!IMAGE_CONTEXT_MENU.iter().any(|entry| {
            matches!(entry, MenuEntry::Item(menu_item) if menu_item.command == Command::ExportsAsImages)
        }));
    }

    #[test]
    fn edit_marks_have_contrast_pairs_for_both_themes() {
        let background = image_area::BACKGROUND;
        let marked = over(image_area::MARKED_FILL, background);
        for theme in THEMES {
            let pairs = non_text_pairs(theme);
            for pair in [
                (
                    "edit mark on the background",
                    image_area::EDIT_MARK,
                    background,
                ),
                ("edit mark on a marked cell", image_area::EDIT_MARK, marked),
                (
                    "old export mark on the background",
                    image_area::EDIT_MARK_OLD,
                    background,
                ),
                (
                    "old export mark on a marked cell",
                    image_area::EDIT_MARK_OLD,
                    marked,
                ),
            ] {
                assert!(pairs.contains(&pair), "{theme:?}: {pair:?}");
            }
        }
    }

    /// A colour with alpha drawn over an opaque background: premultiplied + background × (1 −
    /// alpha), opaque (T245's contrast pairs).
    #[test]
    fn a_transparent_colour_over_a_background() {
        assert_eq!(
            over(Color32::from_black_alpha(0x8c), Color32::WHITE),
            Color32::from_gray(0x73)
        );
        assert_eq!(
            over(Color32::from_black_alpha(0x8c), Color32::BLACK),
            Color32::BLACK
        );
        assert_eq!(
            over(Color32::from_gray(0x40), Color32::WHITE),
            Color32::from_gray(0x40)
        );
        assert_eq!(
            over(Color32::TRANSPARENT, Color32::from_gray(0x40)),
            Color32::from_gray(0x40)
        );
        assert_eq!(
            over(
                Color32::from_rgba_premultiplied(0x62, 0x62, 0x62, 0xe0),
                Color32::WHITE
            ),
            Color32::from_gray(0x62 + 0x1f)
        );
    }

    /// Delete to Recycle Bin (Delete) and Delete Rejected Images (no key) are the last items of
    /// the Image menu, after Adjust Capture Time, a separator, the external programs (ADR 0019
    /// §2.2, T202), Show in File Explorer (no key; ADR 0019 §2.8, T203) and another separator, and no
    /// other item shows Delete (ADR 0018 B4, B5, T189, T190).
    #[test]
    fn the_delete_items_are_the_last_items_of_the_image_menu() {
        let Some(image) = MENUS.iter().find(|menu| menu.kind == MenuKind::Image) else {
            panic!("there is an Image menu");
        };
        let Some(start) = image.entries.len().checked_sub(7) else {
            panic!("the Image menu has at least seven entries");
        };
        assert_eq!(
            image.entries.get(start..),
            Some(
                &[
                    item(Command::AdjustCaptureTime, None),
                    MenuEntry::Separator,
                    MenuEntry::ExternalPrograms,
                    item(Command::ShowInExplorer, None),
                    MenuEntry::Separator,
                    item(Command::DeleteToRecycleBin, plain(Key::Delete)),
                    item(Command::DeleteRejected, None),
                ][..]
            )
        );
        for menu_item in menu_items() {
            if menu_item.key.is_some_and(|chord| chord.key == Key::Delete) {
                assert_eq!(menu_item.command, Command::DeleteToRecycleBin);
            }
        }
    }

    /// The Image menu begins with the Rating submenu, the Label submenu right below it, Reject,
    /// Move to Picked and Move to Subfolders (the owner's change of the order, ADR 0019 §2.9,
    /// 2026-11-21, T243); then, after a separator, Rotate Left (Ctrl+←) and Rotate Right (Ctrl+→)
    /// before Adjust Capture Time and the separator above the external programs. The rotate items
    /// act in both views and are not in
    /// the right-click menu (ADR 0024 §2.1, O-Q1, T237).
    #[test]
    fn the_image_menu_begins_with_rating_and_label_then_rotate_and_capture_time() {
        let Some(image) = MENUS.iter().find(|menu| menu.kind == MenuKind::Image) else {
            panic!("there is an Image menu");
        };
        assert_eq!(
            image.entries.get(..11),
            Some(
                &[
                    MenuEntry::Submenu(SubmenuKind::Rating, RATING_ITEMS),
                    MenuEntry::Submenu(SubmenuKind::Label, LABEL_ITEMS),
                    item(Command::Reject, plain(Key::X)),
                    item(Command::MovePicked, plain(Key::P)),
                    item(Command::MoveToSubfolders, None),
                    MenuEntry::Separator,
                    item(Command::RotateLeft, ctrl(Key::ArrowLeft)),
                    item(Command::RotateRight, ctrl(Key::ArrowRight)),
                    item(Command::AdjustCaptureTime, None),
                    MenuEntry::Separator,
                    MenuEntry::ExternalPrograms,
                ][..]
            )
        );
        assert_eq!(Command::RotateLeft.acts_in(), Where::Both);
        assert_eq!(Command::RotateRight.acts_in(), Where::Both);
        assert_eq!(Command::AdjustCaptureTime.acts_in(), Where::Both);
        assert_eq!(
            crate::KeyAction::of_command(Command::AdjustCaptureTime),
            None
        );
        for entry in IMAGE_CONTEXT_MENU {
            if let MenuEntry::Item(menu_item) = entry {
                assert!(
                    !matches!(
                        menu_item.command,
                        Command::RotateLeft | Command::RotateRight | Command::AdjustCaptureTime
                    ),
                    "{menu_item:?} is in the right-click menu"
                );
            }
        }
    }

    /// The right-click menu on images holds the commands that act on images, in the order of
    /// ADR 0019 §2.9 and E-Q17 (T221), with the Label submenu right after the Rating submenu (the
    /// owner's change of the order, ADR 0019 §2.9, 2026-11-21, T243), and the submenu Apply
    /// Template right after Metadata…, before its separator (ADR 0017 U13-Q8, T303).
    #[test]
    fn the_image_context_menu_holds_the_image_commands_in_order() {
        assert_eq!(
            IMAGE_CONTEXT_MENU,
            &[
                MenuEntry::ExternalPrograms,
                item(Command::ShowInExplorer, None),
                MenuEntry::Separator,
                MenuEntry::Submenu(SubmenuKind::Rating, RATING_ITEMS),
                MenuEntry::Submenu(SubmenuKind::Label, LABEL_ITEMS),
                item(Command::Reject, plain(Key::X)),
                item(Command::MovePicked, plain(Key::P)),
                MenuEntry::Separator,
                item(Command::Metadata, plain(Key::M)),
                MenuEntry::Templates,
                MenuEntry::Separator,
                MenuEntry::PreviewView,
                item(Command::DeleteToRecycleBin, plain(Key::Delete)),
            ][..]
        );
    }

    #[test]
    fn only_the_preview_context_menu_has_the_view_submenu() {
        let sheet: Vec<_> = IMAGE_CONTEXT_MENU
            .iter()
            .copied()
            .filter(|entry| *entry != MenuEntry::PreviewView)
            .collect();
        assert_eq!(image_context_entries(false, false), sheet);

        let preview = image_context_entries(true, false);
        let (prefix, suffix) = preview.split_at(preview.len() - 5);
        assert_eq!(prefix, &sheet[..sheet.len() - 3]);
        assert_eq!(
            suffix,
            [
                MenuEntry::Templates,
                MenuEntry::Separator,
                MenuEntry::PreviewView,
                MenuEntry::Separator,
                item(Command::DeleteToRecycleBin, plain(Key::Delete)),
            ]
        );
    }

    #[test]
    fn image_menus_offer_the_other_library_mode_only_with_the_catalog_on() {
        for in_preview in [false, true] {
            let without_catalog = image_context_entries(in_preview, false);
            let index = without_catalog
                .iter()
                .position(|entry| *entry == item(Command::ShowInExplorer, None))
                .unwrap();
            for (in_catalog, command) in [
                (true, Command::ShowInFolders),
                (false, Command::ShowInCatalog),
            ] {
                let mut expected = without_catalog.clone();
                expected.insert(index + 1, item(command, None));
                assert_eq!(
                    image_context_entries_for_tab(
                        in_preview, in_catalog, true, false, false, false
                    ),
                    expected
                );
                assert_eq!(
                    image_context_entries_for_tab(
                        in_preview, in_catalog, false, false, false, false
                    ),
                    without_catalog
                );
                assert!(!menu_items().iter().any(|item| item.command == command));
                assert_eq!(KeyAction::of_command(command), None);
            }
        }
    }

    #[test]
    fn only_missing_image_menus_end_with_remove_from_catalog() {
        for in_preview in [false, true] {
            let mut expected = image_context_entries(in_preview, true);
            let remove = item(Command::RemoveFromCatalog, None);
            assert!(!expected.contains(&remove));
            expected.push(remove);
            assert_eq!(
                image_context_entries_for_tab(in_preview, true, true, true, false, false),
                expected
            );
        }
    }

    /// Remove Position ends the map strip's menu only (ADR 0028 L5, T594), also after Remove from
    /// Catalog; the contact sheet's and the preview's menus do not have it.
    #[test]
    fn only_the_map_strips_menu_ends_with_remove_position() {
        let remove = item(Command::RemovePosition, None);
        for in_preview in [false, true] {
            for in_missing in [false, true] {
                let other =
                    image_context_entries_for_tab(in_preview, true, true, in_missing, false, false);
                assert!(!other.contains(&remove));
                let mut expected = other;
                expected.push(remove);
                assert_eq!(
                    image_context_entries_for_tab(in_preview, true, true, in_missing, true, false),
                    expected
                );
            }
        }
        assert_eq!(KeyAction::of_command(Command::RemovePosition), None);
    }

    /// Set on Map… is the Location section's button only (ADR 0028 L5-Q13, T595): no menu of the
    /// menu bar and no right-click menu has it, and it has no key.
    #[test]
    fn set_on_map_is_in_no_menu_and_has_no_key() {
        assert!(
            !menu_items()
                .iter()
                .any(|menu_item| menu_item.command == Command::SetOnMap),
            "Set on Map… is in the menu bar"
        );
        for in_preview in [false, true] {
            for in_missing in [false, true] {
                for on_map_strip in [false, true] {
                    let entries = image_context_entries_for_tab(
                        in_preview,
                        true,
                        true,
                        in_missing,
                        on_map_strip,
                        false,
                    );
                    assert!(
                        !items_in(entries.iter()).any(|item| item.command == Command::SetOnMap)
                    );
                }
            }
        }
        assert_eq!(KeyAction::of_command(Command::SetOnMap), None);
    }

    /// Apply Template is only in the right-click menu (U13-Q8, T303): no menu of the menu bar has
    /// the entry or either of its commands, and neither command has a key.
    #[test]
    fn apply_template_is_in_no_menu_of_the_menu_bar() {
        for menu in MENUS {
            assert!(
                !menu.entries.contains(&MenuEntry::Templates),
                "{:?} has Apply Template",
                menu.kind
            );
        }
        for menu_item in menu_items() {
            assert!(
                !matches!(
                    menu_item.command,
                    Command::ApplyTemplate(_) | Command::ApplyTemplateFile
                ),
                "{menu_item:?} is in the menu bar"
            );
        }
        assert_eq!(KeyAction::of_command(Command::ApplyTemplate(0)), None);
        assert_eq!(KeyAction::of_command(Command::ApplyTemplateFile), None);
    }

    /// The right-click menu's top-level items share the menu bar's keys and its shared submenus
    /// come from the Image menu (ADR 0019 §2.9, E-Q18, T221). Apply Template and the preview's
    /// View are exclusive to the right-click menu.
    #[test]
    fn every_item_of_the_image_context_menu_is_the_menu_bars_item() {
        let items: Vec<_> = items_in(MENUS.iter().flat_map(|menu| menu.entries)).collect();
        let Some(image) = MENUS.iter().find(|menu| menu.kind == MenuKind::Image) else {
            panic!("there is an Image menu");
        };
        for entry in IMAGE_CONTEXT_MENU {
            match entry {
                MenuEntry::Item(menu_item) => {
                    assert!(
                        items.iter().any(|bar| bar.command == menu_item.command
                            && bar.key == menu_item.key),
                        "{menu_item:?} is not an item of the menu bar with the same key"
                    );
                    assert!(
                        !matches!(
                            menu_item.command,
                            Command::MoveToSubfolders
                                | Command::ToggleMode
                                | Command::DeleteRejected
                        ),
                        "{menu_item:?} acts on the folder or the view"
                    );
                }
                MenuEntry::Submenu(kind, sub) => {
                    assert!(
                        image.entries.iter().any(|bar| matches!(
                            bar,
                            MenuEntry::Submenu(bar_kind, bar_sub)
                                if bar_kind == kind && bar_sub == sub
                        )),
                        "{entry:?} is not a submenu of the Image menu"
                    );
                }
                MenuEntry::Filter | MenuEntry::Sort => {
                    panic!("{entry:?} is in the right-click menu");
                }
                MenuEntry::Separator
                | MenuEntry::ExternalPrograms
                | MenuEntry::Templates
                | MenuEntry::PreviewView => {}
            }
        }
    }

    /// The external programs' items are drawn from the settings (ADR 0019 §2.2, T202): no
    /// `OpenIn` and no `OpenInAnother` in the static table.
    #[test]
    fn the_open_in_commands_are_not_in_the_static_menu_items() {
        for menu_item in menu_items() {
            assert!(
                !matches!(
                    menu_item.command,
                    Command::OpenIn(_) | Command::OpenInAnother
                ),
                "{menu_item:?} is in the static table"
            );
        }
        assert_eq!(Command::OpenIn(0).acts_in(), Where::Both);
        assert_eq!(Command::OpenInAnother.acts_in(), Where::Both);
    }

    /// The key of "Open in {name}" is Ctrl+E, with no Shift and no Alt (ADR 0019 §2.2, T202).
    #[test]
    fn the_open_in_key_is_ctrl_e() {
        assert_eq!(
            OPEN_IN_KEY,
            KeyChord {
                key: Key::E,
                ctrl: true,
                shift: false,
                alt: false,
            }
        );
    }

    /// Match GPX Track… ends the Edit menu, right after Metadata… (ADR 0028 L-Q13, L7-Q20, T679):
    /// no key, not in the preview and in no right-click menu.
    #[test]
    fn match_gpx_track_follows_metadata_at_the_end_of_the_edit_menu() {
        let edit = MENUS.iter().find(|menu| menu.kind == MenuKind::Edit);
        assert_eq!(
            edit.and_then(|menu| menu.entries.last_chunk()),
            Some(&[
                item(Command::Metadata, plain(Key::M)),
                item(Command::MatchGpxTrack, None),
            ])
        );
        assert_eq!(KeyAction::of_command(Command::MatchGpxTrack), None);
        assert_eq!(Command::MatchGpxTrack.acts_in(), Where::Grid);
        assert!(!IMAGE_CONTEXT_MENU.contains(&item(Command::MatchGpxTrack, None)));
    }

    /// The moves' items (ADR 0017 U9-Q5–U9-Q8, T174): Undo Move (Ctrl+Z) first in the Edit menu,
    /// followed by a separator before Mark All; Move to Picked (P) and the setting's check box,
    /// with no key, right after Reject in the Image menu. No other item shows P or Z with Ctrl.
    #[test]
    fn the_move_items_are_in_the_edit_and_image_menus() {
        let Some(edit) = MENUS.iter().find(|menu| menu.kind == MenuKind::Edit) else {
            panic!("there is an Edit menu");
        };
        assert_eq!(
            edit.entries.get(..3),
            Some(
                &[
                    item(Command::UndoMove, ctrl(Key::Z)),
                    MenuEntry::Separator,
                    item(Command::SelectAll, ctrl(Key::A)),
                ][..]
            )
        );
        let Some(image) = MENUS.iter().find(|menu| menu.kind == MenuKind::Image) else {
            panic!("there is an Image menu");
        };
        let Some(reject) = image
            .entries
            .iter()
            .position(|entry| *entry == item(Command::Reject, plain(Key::X)))
        else {
            panic!("the Image menu has Reject");
        };
        assert_eq!(
            image.entries.get(reject + 1..reject + 3),
            Some(
                &[
                    item(Command::MovePicked, plain(Key::P)),
                    item(Command::MoveToSubfolders, None),
                ][..]
            )
        );
        for menu_item in menu_items() {
            if menu_item.key.is_some_and(|chord| chord.key == Key::P) {
                assert_eq!(menu_item.command, Command::MovePicked);
            }
            if menu_item
                .key
                .is_some_and(|chord| chord.key == Key::Z && chord.ctrl)
            {
                assert_eq!(menu_item.command, Command::UndoMove);
            }
        }
    }

    /// View ▸ Show Clipped Highlights (J) and Show Deep Shadows (Shift+J) come after the zoom
    /// group, act in the preview, and no other item has their keys (ADR 0017 U7b-Q5, T148).
    /// The compare group uses C, K, Shift+K, V and L (U6-Q4, U6-Q6, U6-Q7, T153, T154).
    #[test]
    fn the_clipping_commands_have_j_and_shift_j_after_the_zoom_items() {
        let j = KeyChord {
            key: Key::J,
            ctrl: false,
            shift: false,
            alt: false,
        };
        let shift_j = KeyChord { shift: true, ..j };
        assert_eq!(plain(Key::J), Some(j));
        assert_eq!(shift(Key::J), Some(shift_j));
        let items = menu_items();
        let key_of = |command| {
            items
                .iter()
                .find(|item| item.command == command)
                .and_then(|item| item.key)
        };
        assert_eq!(key_of(Command::ClipHighlights), Some(j));
        assert_eq!(key_of(Command::ClipShadows), Some(shift_j));
        // No other item shows the key J, with any modifiers.
        for item in &items {
            if item.key.is_some_and(|chord| chord.key == Key::J) {
                assert!(
                    matches!(item.command, Command::ClipHighlights | Command::ClipShadows),
                    "{:?} has J",
                    item.command
                );
            }
        }
        assert_eq!(Command::ClipHighlights.acts_in(), Where::Loupe);
        assert_eq!(Command::ClipShadows.acts_in(), Where::Loupe);
        // The compare's keys: C, K, Shift+K, V and L. Show Crop also uses Shift+C.
        let c = KeyChord { key: Key::C, ..j };
        let k = KeyChord { key: Key::K, ..j };
        let shift_k = KeyChord { shift: true, ..k };
        let v = KeyChord { key: Key::V, ..j };
        let l = KeyChord { key: Key::L, ..j };
        let compare_items = [
            (Command::Compare, c),
            (Command::HoldImage, k),
            (Command::SwapImages, shift_k),
            (Command::AboveBelow, v),
            (Command::LockZoom, l),
        ];
        for (command, chord) in compare_items {
            assert_eq!(key_of(command), Some(chord), "{command:?}");
            assert_eq!(command.acts_in(), Where::Loupe, "{command:?}");
        }
        let crop_key = (Command::ShowCrop, KeyChord { shift: true, ..c });
        let search_catalog_key = (
            Command::SearchCatalog,
            KeyChord {
                ctrl: true,
                ..shift_k
            },
        );
        assert_eq!(key_of(search_catalog_key.0), Some(search_catalog_key.1));
        assert_eq!(search_catalog_key.0.acts_in(), Where::Grid);
        for item in &items {
            if item
                .key
                .is_some_and(|chord| matches!(chord.key, Key::C | Key::K | Key::V | Key::L))
            {
                assert!(
                    compare_items
                        .iter()
                        .chain([&crop_key, &search_catalog_key])
                        .any(
                            |(command, chord)| item.command == *command && item.key == Some(*chord)
                        ),
                    "{:?} has a key of the compare",
                    item.command
                );
            }
        }
        // In the preview's View, the marks, adjustments, and compare each have their own group.
        let Some(anchor) = PREVIEW_VIEW_MENU
            .iter()
            .position(|entry| *entry == item(Command::ToggleAnchor, plain(Key::A)))
        else {
            panic!("the View menu has Zoom at Pointer");
        };
        assert_eq!(
            PREVIEW_VIEW_MENU.get(anchor + 1..anchor + 23),
            Some(
                &[
                    MenuEntry::Separator,
                    item(Command::ClipHighlights, Some(j)),
                    item(Command::ClipShadows, Some(shift_j)),
                    item(Command::FocusMarking, Some(KeyChord { key: Key::E, ..j })),
                    item(Command::FocusPoint, shift(Key::E)),
                    item(Command::ShowCrop, shift(Key::C)),
                    MenuEntry::Separator,
                    item(Command::FineDetails, Some(KeyChord { key: Key::D, ..j })),
                    item(Command::Sharpening, Some(KeyChord { key: Key::U, ..j })),
                    item(Command::Shadows, plain(Key::O)),
                    MenuEntry::Submenu(SubmenuKind::Exposure, EXPOSURE_ITEMS),
                    MenuEntry::Submenu(SubmenuKind::WhiteBalance, WHITE_BALANCE_ITEMS),
                    MenuEntry::Submenu(SubmenuKind::Channel, CHANNEL_ITEMS),
                    item(
                        Command::ResetAdjustments,
                        Some(KeyChord {
                            key: Key::Backspace,
                            ..j
                        })
                    ),
                    MenuEntry::Separator,
                    item(Command::Compare, Some(c)),
                    item(Command::HoldImage, Some(k)),
                    item(Command::SwapImages, Some(shift_k)),
                    item(Command::AboveBelow, Some(v)),
                    item(Command::LockZoom, Some(l)),
                    MenuEntry::Separator,
                    item(Command::ShowExport, shift(Key::R)),
                ][..]
            )
        );
    }

    /// View ▸ Show Focus Marking (E) comes right after Show Deep Shadows, acts in the preview, and
    /// no other item has the chord E (ADR 0017 §2.6, U9-Q1, T168).
    #[test]
    fn the_focus_marking_command_has_e_right_after_show_deep_shadows() {
        let e = KeyChord {
            key: Key::E,
            ctrl: false,
            shift: false,
            alt: false,
        };
        assert_eq!(plain(Key::E), Some(e));
        let items = menu_items();
        for item in &items {
            if item.key == Some(e) {
                assert_eq!(
                    item.command,
                    Command::FocusMarking,
                    "{:?} has E",
                    item.command
                );
            }
        }
        assert!(
            items
                .iter()
                .any(|item| item.command == Command::FocusMarking && item.key == Some(e))
        );
        assert_eq!(Command::FocusMarking.acts_in(), Where::Loupe);
        let Some(shadows) = PREVIEW_VIEW_MENU
            .iter()
            .position(|entry| *entry == item(Command::ClipShadows, shift(Key::J)))
        else {
            panic!("the View menu has Show Deep Shadows");
        };
        assert_eq!(
            PREVIEW_VIEW_MENU.get(shadows + 1),
            Some(&item(Command::FocusMarking, Some(e)))
        );
    }

    #[test]
    fn the_focus_point_command_has_shift_e_right_after_show_focus_marking() {
        let shift_e = shift(Key::E);
        let on_shift_e: Vec<_> = menu_items()
            .into_iter()
            .filter(|item| item.key == shift_e)
            .map(|item| item.command)
            .collect();
        assert_eq!(on_shift_e, vec![Command::FocusPoint]);
        assert_eq!(Command::FocusPoint.acts_in(), Where::Loupe);

        let focus = PREVIEW_VIEW_MENU
            .iter()
            .position(|entry| *entry == item(Command::FocusMarking, plain(Key::E)))
            .unwrap();
        assert_eq!(
            PREVIEW_VIEW_MENU.get(focus + 1),
            Some(&item(Command::FocusPoint, shift_e))
        );
    }

    #[test]
    fn show_crop_uses_shift_c_in_the_view_menu_and_acts_in_the_loupe() {
        let crop = item(Command::ShowCrop, shift(Key::C));
        assert_eq!(Command::ShowCrop.acts_in(), Where::Loupe);
        assert!(PREVIEW_VIEW_MENU.contains(&crop));
        let on_shift_c: Vec<_> = menu_items()
            .into_iter()
            .filter(|item| item.key == shift(Key::C))
            .map(|item| item.command)
            .collect();
        assert_eq!(on_shift_c, [Command::ShowCrop]);
    }

    /// View ▸ Show Fine Details (D) follows the preview marks, acts in the preview, and
    /// no other item has the key D (ADR 0027 W2-Q4, T314).
    #[test]
    fn the_fine_details_command_has_d_after_the_preview_marks() {
        let d = KeyChord {
            key: Key::D,
            ctrl: false,
            shift: false,
            alt: false,
        };
        assert_eq!(plain(Key::D), Some(d));
        let items = menu_items();
        for item in &items {
            if item.key.is_some_and(|chord| chord.key == Key::D) {
                assert_eq!(
                    item.command,
                    Command::FineDetails,
                    "{:?} has D",
                    item.command
                );
            }
        }
        assert_eq!(Command::FineDetails.acts_in(), Where::Loupe);
        let Some(focus) = PREVIEW_VIEW_MENU
            .iter()
            .position(|entry| *entry == item(Command::FocusMarking, plain(Key::E)))
        else {
            panic!("the View menu has Show Focus Marking");
        };
        assert_eq!(
            PREVIEW_VIEW_MENU.get(focus + 1),
            Some(&item(Command::FocusPoint, shift(Key::E)))
        );
        assert_eq!(
            PREVIEW_VIEW_MENU.get(focus + 2),
            Some(&item(Command::ShowCrop, shift(Key::C)))
        );
        assert_eq!(
            PREVIEW_VIEW_MENU.get(focus + 3),
            Some(&MenuEntry::Separator)
        );
        assert_eq!(
            PREVIEW_VIEW_MENU.get(focus + 4),
            Some(&item(Command::FineDetails, Some(d)))
        );
    }

    /// The adjustment commands after Show Fine Details act in the preview (ADR 0027 W3, W5).
    #[test]
    fn sharpening_and_reset_adjustments_come_right_after_show_fine_details() {
        let u = KeyChord {
            key: Key::U,
            ctrl: false,
            shift: false,
            alt: false,
        };
        let backspace = KeyChord {
            key: Key::Backspace,
            ..u
        };
        assert_eq!(plain(Key::U), Some(u));
        assert_eq!(plain(Key::Backspace), Some(backspace));
        for item in &menu_items() {
            match item.key {
                Some(chord) if chord.key == Key::U => assert_eq!(item.command, Command::Sharpening),
                Some(chord) if chord == backspace => {
                    assert_eq!(item.command, Command::ResetAdjustments)
                }
                Some(chord) if Some(chord) == shift(Key::Backspace) => {
                    assert_eq!(item.command, Command::ResetExposure);
                }
                _ => {}
            }
        }
        assert_eq!(Command::Sharpening.acts_in(), Where::Loupe);
        assert_eq!(Command::ResetAdjustments.acts_in(), Where::Loupe);
        let Some(fine) = PREVIEW_VIEW_MENU
            .iter()
            .position(|entry| *entry == item(Command::FineDetails, plain(Key::D)))
        else {
            panic!("the View menu has Show Fine Details");
        };
        assert_eq!(
            PREVIEW_VIEW_MENU.get(fine + 1..fine + 7),
            Some(
                &[
                    item(Command::Sharpening, Some(u)),
                    item(Command::Shadows, plain(Key::O)),
                    MenuEntry::Submenu(SubmenuKind::Exposure, EXPOSURE_ITEMS),
                    MenuEntry::Submenu(SubmenuKind::WhiteBalance, WHITE_BALANCE_ITEMS),
                    MenuEntry::Submenu(SubmenuKind::Channel, CHANNEL_ITEMS),
                    item(Command::ResetAdjustments, Some(backspace)),
                ][..]
            )
        );
    }

    #[test]
    fn exposure_submenu_items_have_their_default_keys_and_act_in_the_loupe() {
        assert_eq!(
            EXPOSURE_ITEMS,
            &[
                MenuItem {
                    command: Command::ExposureBrighter,
                    key: ctrl(Key::ArrowUp)
                },
                MenuItem {
                    command: Command::ExposureDarker,
                    key: ctrl(Key::ArrowDown)
                },
                MenuItem {
                    command: Command::ResetExposure,
                    key: shift(Key::Backspace)
                },
                MenuItem {
                    command: Command::AutoExposure,
                    key: plain(Key::B)
                },
                MenuItem {
                    command: Command::CameraBrightness,
                    key: shift(Key::B)
                },
            ]
        );
        assert_eq!(Command::Shadows.acts_in(), Where::Loupe);
        for item in EXPOSURE_ITEMS {
            assert_eq!(item.command.acts_in(), Where::Loupe);
        }
    }

    #[test]
    fn white_balance_submenu_items_have_their_default_keys_and_act_in_the_loupe() {
        assert_eq!(
            WHITE_BALANCE_ITEMS,
            &[
                MenuItem {
                    command: Command::WhiteBalanceShot,
                    key: None
                },
                MenuItem {
                    command: Command::AutoWhiteBalance,
                    key: plain(Key::W)
                },
                MenuItem {
                    command: Command::WhiteBalanceDaylight,
                    key: None
                },
                MenuItem {
                    command: Command::PickGray,
                    key: shift(Key::W),
                },
            ],
        );
        let key_map = KeyMap::default();
        for item in WHITE_BALANCE_ITEMS.iter().copied().chain([MenuItem {
            command: Command::WhiteBalancePreset(95),
            key: None,
        }]) {
            assert_eq!(item.command.acts_in(), Where::Loupe);
            assert_eq!(menu_key(item, &key_map), item.key);
            assert_eq!(
                KeyAction::of_command(item.command),
                match item.command {
                    Command::AutoWhiteBalance => Some(KeyAction::AutoWhiteBalance),
                    Command::PickGray => Some(KeyAction::PickGray),
                    _ => None,
                }
            );
        }
    }

    #[test]
    fn channel_submenu_items_have_their_default_keys_and_act_in_the_loupe() {
        let expected = [
            (Command::NextChannel, plain(Key::N)),
            (Command::PreviousChannel, shift(Key::N)),
            (Command::Channel(Channel::Color), None),
            (Command::Channel(Channel::Red), None),
            (Command::Channel(Channel::Green), None),
            (Command::Channel(Channel::Blue), None),
            (Command::Channel(Channel::Luminance), None),
        ];
        assert_eq!(
            CHANNEL_ITEMS,
            &expected.map(|(command, key)| MenuItem { command, key })
        );
        for item in CHANNEL_ITEMS {
            assert_eq!(item.command.acts_in(), Where::Loupe);
        }
    }

    /// The dimmed mark's colour is mid grey and is held against the black plate at 4.5:1 (T314).
    #[test]
    fn the_weak_mark_text_reaches_4_5_on_the_black_plate() {
        assert_eq!(image_area::WEAK_TEXT, Color32::from_gray(0x80));
        for theme in THEMES {
            assert!(text_pairs(theme).iter().any(|(_, text, background)| {
                *text == image_area::WEAK_TEXT && *background == Color32::BLACK
            }));
        }
        assert!(contrast_ratio(image_area::WEAK_TEXT, Color32::BLACK) >= TEXT_CONTRAST);
    }

    #[test]
    fn font_definitions_append_hack_last_to_proportional() {
        use egui::FontFamily;
        let fonts = font_definitions();
        assert_eq!(
            fonts.families[&FontFamily::Proportional],
            ["Inter", "egui-icons", "Hack"]
        );
        assert_eq!(
            fonts.families[&FontFamily::Monospace],
            ["Hack", "Inter", "egui-icons"]
        );
    }

    #[test]
    fn font_definitions_register_all_fonts_used_by_the_families() {
        let fonts = font_definitions();
        assert!(fonts.font_data.contains_key("Inter"));
        assert!(fonts.font_data.contains_key("Ubuntu-Light"));
        for name in fonts.families.values().flatten() {
            assert_ne!(name, "Ubuntu-Light");
            assert!(fonts.font_data.contains_key(name), "missing font: {name}");
        }
    }

    /// The band titles' font (ADR 0017 U19-Q5, T395).
    #[test]
    fn the_band_title_font_is_inter_semibold() {
        let fonts = font_definitions();
        let family = egui::FontFamily::Name("Inter-SemiBold".into());
        assert!(fonts.font_data.contains_key("Inter-SemiBold"));
        assert_eq!(
            fonts.families[&family],
            ["Inter-SemiBold", "egui-icons", "Hack"]
        );
        let font = band_title_font(11.0);
        assert_eq!(font.size, 11.0);
        assert_eq!(font.family, family);
        for name in fonts.families.values().flatten() {
            assert!(fonts.font_data.contains_key(name), "missing font: {name}");
        }
    }

    /// The user-visible texts with arrows (T155), each from its own text function.
    fn texts_with_arrows() -> Vec<String> {
        use crate::import::{ItemAction, PreviewLine};
        use crate::import_text::preview_line;
        use crate::preview_text::{PreviewText, preview_text};
        use crate::shell_text::{command_text, sort_direction_text};
        use crate::tasks_text::import_route_text;
        let mut texts: Vec<String> = [
            PreviewText::ZoomSection,
            PreviewText::Fit,
            PreviewText::ToggleZoom,
            PreviewText::ZoomIn,
            PreviewText::ZoomOut,
            PreviewText::ZoomAtPointer,
            PreviewText::OnlyMarked,
            PreviewText::OnlyMarkedHover,
            PreviewText::CollapseColumn,
            PreviewText::ExpandColumn,
        ]
        .into_iter()
        .map(|text| preview_text(text).to_owned())
        .collect();
        texts.extend(
            menu_items()
                .into_iter()
                .map(|item| command_text(item.command)),
        );
        texts.push(sort_direction_text(true).to_owned());
        texts.push(sort_direction_text(false).to_owned());
        for action in [
            ItemAction::Copy,
            ItemAction::Renamed,
            ItemAction::Present,
            ItemAction::BackupOnly,
        ] {
            texts.push(preview_line(&PreviewLine {
                source_name: "A.ARW".to_owned(),
                rel: "folder/A.ARW".to_owned(),
                action,
            }));
        }
        texts.push(import_route_text("E:\\DCIM", "D:\\Photos"));
        texts
    }

    /// The texts of `texts` that miss a glyph in the proportional font at 14 points with `fonts`.
    fn texts_missing_glyphs(fonts: egui::FontDefinitions, texts: &[String]) -> Vec<String> {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts);
        ctx.run_ui(Default::default(), |_| {})
            .drop_without_applying_deltas();
        let font_id = egui::FontId::proportional(14.0);
        texts
            .iter()
            .filter(|text| !ctx.fonts_mut(|fonts| fonts.has_glyphs(&font_id, text)))
            .cloned()
            .collect()
    }

    #[test]
    fn font_definitions_preserve_proportional_glyph_coverage() {
        let texts: Vec<String> = "…·åäöÄÅøé⅓⅔×−–→↔↑↓←≥≤•©«»★✕§３５"
            .chars()
            .map(|character| character.to_string())
            .collect();
        let mut previous_fonts = egui::FontDefinitions::default();
        previous_fonts
            .families
            .get_mut(&egui::FontFamily::Proportional)
            .expect("default proportional family")
            .push("Hack".to_owned());
        let previously_missing = texts_missing_glyphs(previous_fonts, &texts);
        let missing = texts_missing_glyphs(font_definitions(), &texts);
        let lost: Vec<_> = missing
            .iter()
            .filter(|text| !previously_missing.contains(text))
            .collect();
        assert!(
            lost.is_empty(),
            "glyphs lost after switching to Inter: {lost:?}"
        );
    }

    #[test]
    fn font_definitions_have_every_glyph_of_the_texts_with_arrows() {
        let missing = texts_missing_glyphs(font_definitions(), &texts_with_arrows());
        assert!(missing.is_empty(), "texts missing a glyph: {missing:?}");
    }

    #[test]
    fn default_fonts_miss_the_zoom_arrow() {
        let missing = texts_missing_glyphs(egui::FontDefinitions::default(), &texts_with_arrows());
        assert!(
            missing.iter().any(|text| text == "Fit ↔ 100% (Z)"),
            "egui's default fonts should miss the arrow of \"Fit ↔ 100% (Z)\"; missing: {missing:?}"
        );
    }

    /// A key event as egui reports it.
    fn key_event(key: Key, pressed: bool, repeat: bool, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat,
            modifiers,
        }
    }

    /// A waiting Change on the page Keyboard Shortcuts takes the first press of a key that is
    /// not a modifier: taken, refused (the map unchanged, still waiting), Escape cancels; a
    /// release, a repeat, a modifier key alone and other events are skipped (ADR 0017 U8-Q4,
    /// U8-Q5, U8-Q7, T281).
    #[test]
    fn take_key_press_takes_refuses_cancels_and_skips() {
        let none = egui::Modifiers::NONE;
        let fit = KeySlot {
            action: KeyAction::Fit,
            slot: 0,
        };
        let q = KeyChord {
            key: Key::Q,
            ctrl: false,
            shift: false,
            alt: false,
        };
        let mut map = KeyMap::default();
        let before = map.clone();

        // Skipped: the map unchanged.
        for event in [
            key_event(Key::Q, false, false, none),
            key_event(Key::Q, true, true, none),
            key_event(Key::ShiftLeft, true, false, egui::Modifiers::SHIFT),
            key_event(Key::ControlRight, true, false, egui::Modifiers::CTRL),
            key_event(Key::AltLeft, true, false, egui::Modifiers::ALT),
            egui::Event::Text("q".to_owned()),
        ] {
            assert_eq!(take_key_press(&mut map, fit, &event), KeyPress::Skipped);
        }
        assert_eq!(map, before);

        // Escape cancels, with or without modifiers.
        for modifiers in [none, egui::Modifiers::SHIFT] {
            let event = key_event(Key::Escape, true, false, modifiers);
            assert_eq!(take_key_press(&mut map, fit, &event), KeyPress::Cancelled);
        }
        assert_eq!(map, before);

        // Refused: the map unchanged.
        let ctrl_alt = egui::Modifiers {
            alt: true,
            ctrl: true,
            ..none
        };
        let refused = [
            (
                key_event(Key::K, true, false, ctrl_alt),
                KeyRefusal::CtrlAlt,
            ),
            (
                key_event(Key::ArrowLeft, true, false, none),
                KeyRefusal::Fixed,
            ),
            (key_event(Key::Tab, true, false, none), KeyRefusal::Fixed),
            (
                key_event(Key::C, true, false, none),
                KeyRefusal::Taken(KeyAction::Compare),
            ),
        ];
        for (event, refusal) in refused {
            assert_eq!(
                take_key_press(&mut map, fit, &event),
                KeyPress::Refused(refusal)
            );
        }
        assert_eq!(map, before);

        // Taken: Q becomes Fit's first key.
        let event = key_event(Key::Q, true, false, none);
        assert_eq!(take_key_press(&mut map, fit, &event), KeyPress::Taken);
        assert_eq!(map.keys(KeyAction::Fit), [Some(q), None]);

        // Command counts as Ctrl, as in the key loop; Ctrl+Q fills the second slot.
        let second = KeySlot { slot: 1, ..fit };
        let event = key_event(Key::Q, true, false, egui::Modifiers::COMMAND);
        assert_eq!(take_key_press(&mut map, second, &event), KeyPress::Taken);
        assert_eq!(
            map.keys(KeyAction::Fit),
            [Some(q), Some(KeyChord { ctrl: true, ..q })]
        );
    }

    #[test]
    fn label_column_width_falls_back_below_240_points() {
        assert_eq!(label_column_width(239.9, 80.0), None);
        assert!(label_column_width(240.0, 80.0).is_some());
    }

    #[test]
    fn label_column_width_is_the_widest_label_up_to_40_percent() {
        assert_eq!(label_column_width(300.0, 80.0), Some(80.0));
        assert_eq!(label_column_width(300.0, 200.0), Some(120.0));
        assert_eq!(label_column_width(240.0, 200.0), Some(96.0));
    }

    /// The field Companion File Suffixes is written as `settings.txt` writes the list and read
    /// back by the same rule; an empty field gives the default list (ADR 0017 U8-Q10, T281).
    #[test]
    fn the_companion_suffixes_field_is_written_and_read_back() {
        use crate::settings::parse_companion_suffixes;
        let list = |suffixes: &[&str]| -> Vec<String> {
            suffixes.iter().map(|suffix| (*suffix).to_owned()).collect()
        };
        for (suffixes, text) in [
            (list(&["dop", "pp3", "on1"]), "dop, pp3, on1"),
            (list(&["dop", "xmp2"]), "dop, xmp2"),
        ] {
            let field = companion_suffixes_field(&suffixes);
            assert_eq!(field, text);
            assert_eq!(parse_companion_suffixes(&field), suffixes);
        }
        for empty in ["", "   ", " , "] {
            assert_eq!(
                parse_companion_suffixes(empty),
                list(&["dop", "pp3", "on1"]),
                "{empty:?}"
            );
        }
    }
}
