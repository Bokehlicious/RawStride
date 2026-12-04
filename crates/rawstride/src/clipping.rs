//! The clipping marks drawn over the image in the preview (ADR 0017 §2.6, U7b, T149): the view
//! core's clipping map turned into the overlay's pixels and texture coordinates, and the rule for
//! when the overlay's texture is made again. Plain Rust, tested without a window (GR11);
//! `main.rs` uploads the pixels and draws the quad.

use std::sync::Arc;

use rawstride_viewcore::ClippingMap;

/// The available colours for marks drawn over the preview image (W7-Q5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkColour {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Magenta,
    White,
}

impl MarkColour {
    pub const ALL: [Self; 8] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Cyan,
        Self::Blue,
        Self::Magenta,
        Self::White,
    ];

    pub fn rgba(self) -> [u8; 4] {
        match self {
            Self::Red => [255, 0, 0, 255],
            Self::Orange => [255, 128, 0, 255],
            Self::Yellow => [255, 255, 0, 255],
            Self::Green => [0, 255, 0, 255],
            Self::Cyan => [0, 255, 255, 255],
            Self::Blue => [0, 0, 255, 255],
            Self::Magenta => [255, 0, 255, 255],
            Self::White => [255, 255, 255, 255],
        }
    }
}

/// The chosen colours for the clipping overlays, focus marking and focus point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkColours {
    pub highlights: MarkColour,
    pub shadows: MarkColour,
    pub focus: MarkColour,
    /// The camera's focus point (ADR 0027 W9-Q9).
    pub focus_point: MarkColour,
}

impl MarkColours {
    pub const DEFAULT: Self = Self {
        highlights: MarkColour::Red,
        shadows: MarkColour::Blue,
        focus: MarkColour::Green,
        focus_point: MarkColour::Red,
    };
}

/// A cell without a mark: fully transparent.
pub const CLEAR_RGBA: [u8; 4] = [0, 0, 0, 0];

/// Which of the two overlays the user has on (T148's `clip_highlights` and `clip_shadows`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClipChoice {
    pub highlights: bool,
    pub shadows: bool,
}

impl ClipChoice {
    /// Whether at least one overlay is on.
    pub fn any(self) -> bool {
        self.highlights || self.shadows
    }
}

/// The overlay's pixels for one clipping map, choice and set of colours.
#[derive(Clone, Debug, PartialEq)]
pub struct Overlay {
    /// Width and height in pixels: one pixel per cell of the map, or per joined cell.
    pub size: [usize; 2],
    /// `size[0] × size[1]` RGBA pixels, row by row. Each uses the chosen colour or [`CLEAR_RGBA`],
    /// so premultiplied and unmultiplied alpha are the same.
    pub rgba: Vec<u8>,
    /// What the map's texture coordinates are multiplied by, for u and v ([`overlay_uv`]): 1.0
    /// unless cells were joined on a side with an odd number of them.
    pub uv_scale: [f32; 2],
}

/// A cell uses the chosen colour for highlights when a clipped bit (any of R, G, B) is set and
/// the highlight overlay is on, or the chosen colour for shadows when the deep-shadow bit is set
/// and the shadow overlay is on. Other cells are transparent. Highlights take priority when both
/// overlays are on and a joined cell holds both bits.
pub fn cell_rgba(bits: u8, choice: ClipChoice, colours: MarkColours) -> [u8; 4] {
    let clipped = ClippingMap::CLIPPED_R | ClippingMap::CLIPPED_G | ClippingMap::CLIPPED_B;
    if choice.highlights && bits & clipped != 0 {
        colours.highlights.rgba()
    } else if choice.shadows && bits & ClippingMap::DEEP_SHADOWS != 0 {
        colours.shadows.rgba()
    } else {
        CLEAR_RGBA
    }
}

/// One joining of 2 × 2 cells: `width` cells per row become `width / 2` rounded up, and so the
/// rows. A joined cell has every bit that any of its cells has; a cell past an odd side counts
/// as unmarked.
pub(crate) fn join(width: usize, data: &[u8]) -> (usize, Vec<u8>) {
    let any = |cells: &[u8]| cells.iter().fold(0u8, |bits, cell| bits | cell);
    let joined_width = width.div_ceil(2);
    let mut joined = Vec::with_capacity(data.len().div_ceil(4));
    if width == 0 {
        return (0, joined);
    }
    for rows in data.chunks(width.saturating_mul(2)) {
        let (top, bottom) = rows.split_at(width.min(rows.len()));
        let mut bottom = bottom.chunks(2);
        joined.extend(
            top.chunks(2)
                .map(|cells| any(cells) | bottom.next().map_or(0, any)),
        );
    }
    (joined_width, joined)
}

/// The overlay of `map` for `choice`, no wider or higher than `max_side` (the GPU's largest
/// texture side). A larger map is made smaller by joining 2 × 2 cells until it fits; a side with
/// an odd number of cells then gives a joined grid that reaches past the map by half a joined
/// cell, and `uv_scale` is `w / (2 · ceil(w / 2))` per joining for it, so the marks stay in
/// place. `None` (nothing is drawn) for a map without cells, a map whose `data` length is not
/// `width × height`, or a `max_side` of 0.
pub fn overlay(
    map: &ClippingMap,
    choice: ClipChoice,
    colours: MarkColours,
    max_side: usize,
) -> Option<Overlay> {
    let mut width = usize::try_from(map.width).ok()?;
    let mut height = usize::try_from(map.height).ok()?;
    if width == 0 || height == 0 || max_side == 0 || width.checked_mul(height)? != map.data.len() {
        return None;
    }
    let mut uv_scale = [1.0f64; 2];
    let mut joined: Option<Vec<u8>> = None;
    while width > max_side || height > max_side {
        let (joined_width, data) = join(width, joined.as_deref().unwrap_or(&map.data));
        let joined_height = height.div_ceil(2);
        uv_scale[0] *= width as f64 / (2.0 * joined_width as f64);
        uv_scale[1] *= height as f64 / (2.0 * joined_height as f64);
        width = joined_width;
        height = joined_height;
        joined = Some(data);
    }
    let cells = joined.as_deref().unwrap_or(&map.data);
    let mut rgba = Vec::with_capacity(cells.len().saturating_mul(4));
    for &bits in cells {
        rgba.extend_from_slice(&cell_rgba(bits, choice, colours));
    }
    Some(Overlay {
        size: [width, height],
        rgba,
        uv_scale: uv_scale.map(|scale| scale as f32),
    })
}

/// The overlay's texture coordinates at the corners of the drawn image: the map's (T147's, in
/// which 1.0 is the map's right or bottom edge) scaled for the joined cells ([`Overlay::uv_scale`]).
pub fn overlay_uv(uv: [[f32; 2]; 4], uv_scale: [f32; 2]) -> [[f32; 2]; 4] {
    uv.map(|[u, v]| [u * uv_scale[0], v * uv_scale[1]])
}

/// What the kept texture was made from.
struct Kept<T> {
    map: Arc<ClippingMap>,
    choice: ClipChoice,
    colours: MarkColours,
    max_side: usize,
    /// `None` when the map cannot be drawn, so it is not tried again every frame.
    texture: Option<(T, [f32; 2])>,
}

/// The overlay's one texture (`T`; an egui texture in the program), made again when the map
/// (by `Arc::ptr_eq`), choice, colours or largest texture side changes, and dropped by
/// [`release`](Self::release) when no overlay is shown.
pub struct OverlayCache<T> {
    kept: Option<Kept<T>>,
}

impl<T> std::fmt::Debug for OverlayCache<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OverlayCache")
            .field("kept", &self.kept.as_ref().map(|kept| &kept.map))
            .finish()
    }
}

impl<T> Default for OverlayCache<T> {
    fn default() -> Self {
        OverlayCache { kept: None }
    }
}

impl<T> OverlayCache<T> {
    /// The texture of `map` and its [`Overlay::uv_scale`]. When the cache key changes, the old
    /// texture is dropped before `make` uploads the new pixels. Returns `None` when the map cannot
    /// be drawn ([`overlay`]).
    pub fn texture(
        &mut self,
        map: &Arc<ClippingMap>,
        choice: ClipChoice,
        colours: MarkColours,
        max_side: usize,
        make: impl FnOnce(Overlay) -> T,
    ) -> Option<(&T, [f32; 2])> {
        let same = self.kept.as_ref().is_some_and(|kept| {
            Arc::ptr_eq(&kept.map, map)
                && kept.choice == choice
                && kept.colours == colours
                && kept.max_side == max_side
        });
        if !same {
            self.kept = None;
            let texture = overlay(map, choice, colours, max_side).map(|overlay| {
                let uv_scale = overlay.uv_scale;
                (make(overlay), uv_scale)
            });
            self.kept = Some(Kept {
                map: Arc::clone(map),
                choice,
                colours,
                max_side,
                texture,
            });
        }
        let (texture, uv_scale) = self.kept.as_ref()?.texture.as_ref()?;
        Some((texture, *uv_scale))
    }

    /// Drops the texture: no overlay is shown.
    pub fn release(&mut self) {
        self.kept = None;
    }

    /// Whether a map's texture (or the note that it cannot be drawn) is kept.
    pub fn is_kept(&self) -> bool {
        self.kept.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: u8 = ClippingMap::CLIPPED_R;
    const G: u8 = ClippingMap::CLIPPED_G;
    const B: u8 = ClippingMap::CLIPPED_B;
    const DARK: u8 = ClippingMap::DEEP_SHADOWS;

    const BOTH: ClipChoice = ClipChoice {
        highlights: true,
        shadows: true,
    };
    const HIGHLIGHTS: ClipChoice = ClipChoice {
        highlights: true,
        shadows: false,
    };
    const SHADOWS: ClipChoice = ClipChoice {
        highlights: false,
        shadows: true,
    };
    const NEITHER: ClipChoice = ClipChoice {
        highlights: false,
        shadows: false,
    };

    fn map(width: u32, height: u32, data: Vec<u8>) -> ClippingMap {
        ClippingMap {
            levels: rawstride_viewcore::Levels::DEFAULT,
            cell: 2,
            width,
            height,
            data,
        }
    }

    /// The overlay's pixels, one `[u8; 4]` per cell.
    fn pixels(overlay: &Overlay) -> Vec<[u8; 4]> {
        overlay.rgba.as_chunks::<4>().0.to_vec()
    }

    #[test]
    fn focus_point_colour_defaults_to_red() {
        assert_eq!(MarkColours::DEFAULT.focus_point, MarkColour::Red);
    }

    #[test]
    fn mark_colours_are_opaque_and_in_palette_order() {
        let palette = [
            (MarkColour::Red, [255, 0, 0, 255]),
            (MarkColour::Orange, [255, 128, 0, 255]),
            (MarkColour::Yellow, [255, 255, 0, 255]),
            (MarkColour::Green, [0, 255, 0, 255]),
            (MarkColour::Cyan, [0, 255, 255, 255]),
            (MarkColour::Blue, [0, 0, 255, 255]),
            (MarkColour::Magenta, [255, 0, 255, 255]),
            (MarkColour::White, [255, 255, 255, 255]),
        ];
        assert_eq!(MarkColour::ALL, palette.map(|(colour, _)| colour));
        for (colour, rgba) in palette {
            assert_eq!(colour.rgba(), rgba);
        }
    }

    #[test]
    fn cells_use_the_chosen_colours_with_highlights_taking_priority() {
        let colours = MarkColours {
            highlights: MarkColour::Yellow,
            shadows: MarkColour::Magenta,
            ..MarkColours::DEFAULT
        };
        assert_eq!(cell_rgba(R, BOTH, colours), MarkColour::Yellow.rgba());
        assert_eq!(cell_rgba(DARK, BOTH, colours), MarkColour::Magenta.rgba());
        assert_eq!(
            cell_rgba(R | DARK, BOTH, colours),
            MarkColour::Yellow.rgba()
        );
        assert_eq!(
            cell_rgba(R | DARK, SHADOWS, colours),
            MarkColour::Magenta.rgba()
        );
        assert_eq!(cell_rgba(R | DARK, NEITHER, colours), CLEAR_RGBA);
        assert_eq!(cell_rgba(0, BOTH, colours), CLEAR_RGBA);
    }

    #[test]
    fn highlights_and_shadows_can_share_the_same_colour() {
        let colours = MarkColours {
            highlights: MarkColour::Cyan,
            shadows: MarkColour::Cyan,
            ..MarkColours::DEFAULT
        };
        assert_eq!(cell_rgba(R, BOTH, colours), MarkColour::Cyan.rgba());
        assert_eq!(cell_rgba(DARK, BOTH, colours), MarkColour::Cyan.rgba());
    }

    #[test]
    fn changing_the_mark_colours_rebuilds_the_texture_once_per_change() {
        let map = Arc::new(map(2, 1, vec![R, DARK]));
        let mut cache = OverlayCache::default();
        let defaults = MarkColours::DEFAULT;
        let new_highlights = MarkColours {
            highlights: MarkColour::Orange,
            ..defaults
        };
        let new_shadows = MarkColours {
            shadows: MarkColour::White,
            ..new_highlights
        };
        for (colours, expected) in [
            (defaults, [MarkColour::Red.rgba(), MarkColour::Blue.rgba()]),
            (
                new_highlights,
                [MarkColour::Orange.rgba(), MarkColour::Blue.rgba()],
            ),
            (
                new_shadows,
                [MarkColour::Orange.rgba(), MarkColour::White.rgba()],
            ),
        ] {
            let expected = expected.to_vec();
            assert_eq!(
                cache.texture(&map, BOTH, colours, 16, |overlay| pixels(&overlay)),
                Some((&expected, [1.0, 1.0]))
            );
            assert_eq!(
                cache.texture(&map, BOTH, colours, 16, |_| panic!(
                    "rebuilt an unchanged texture"
                )),
                Some((&expected, [1.0, 1.0]))
            );
        }
    }

    #[test]
    fn a_highlight_bit_is_red_and_a_shadow_bit_blue_only_when_its_overlay_is_on() {
        // R, G, B alone, two channels, nothing, the deep shadows
        let m = map(3, 2, vec![R, G, B, R | B, 0, DARK]);
        let (red, blue, clear) = (MarkColour::Red.rgba(), MarkColour::Blue.rgba(), CLEAR_RGBA);
        assert_eq!(red, [255, 0, 0, 255]);
        assert_eq!(blue, [0, 0, 255, 255]);
        assert_eq!(clear, [0, 0, 0, 0]);

        let both = overlay(&m, BOTH, MarkColours::DEFAULT, 16).unwrap();
        assert_eq!(both.size, [3, 2]);
        assert_eq!(both.uv_scale, [1.0, 1.0]);
        assert_eq!(pixels(&both), [red, red, red, red, clear, blue]);

        let highlights = overlay(&m, HIGHLIGHTS, MarkColours::DEFAULT, 16).unwrap();
        assert_eq!(pixels(&highlights), [red, red, red, red, clear, clear]);

        let shadows = overlay(&m, SHADOWS, MarkColours::DEFAULT, 16).unwrap();
        assert_eq!(pixels(&shadows), [clear, clear, clear, clear, clear, blue]);

        let neither = overlay(&m, NEITHER, MarkColours::DEFAULT, 16).unwrap();
        assert_eq!(pixels(&neither), [clear; 6]);
        assert!(BOTH.any() && HIGHLIGHTS.any() && SHADOWS.any() && !NEITHER.any());
    }

    #[test]
    fn a_map_that_fits_is_not_joined() {
        let m = map(4, 3, vec![0; 12]);
        let o = overlay(&m, BOTH, MarkColours::DEFAULT, 4).unwrap();
        assert_eq!(o.size, [4, 3]);
        assert_eq!(o.uv_scale, [1.0, 1.0]);
        assert_eq!(o.rgba.len(), 4 * 3 * 4);
    }

    #[test]
    fn joining_marks_a_joined_cell_when_any_of_its_cells_is_marked() {
        #[rustfmt::skip]
        let m = map(4, 4, vec![
            R, 0,   0, 0,
            0, 0,   0, G,
            0, 0,   0, 0,
            DARK, 0, 0, 0,
        ]);
        let (red, blue, clear) = (MarkColour::Red.rgba(), MarkColour::Blue.rgba(), CLEAR_RGBA);
        // 4 × 4 does not fit a side of 2: joined once
        let o = overlay(&m, BOTH, MarkColours::DEFAULT, 2).unwrap();
        assert_eq!(o.size, [2, 2]);
        assert_eq!(o.uv_scale, [1.0, 1.0]);
        assert_eq!(pixels(&o), [red, red, blue, clear]);
        // only the overlay that is on
        let o = overlay(&m, SHADOWS, MarkColours::DEFAULT, 2).unwrap();
        assert_eq!(pixels(&o), [clear, clear, blue, clear]);
        // a side of 1: joined twice, and the highlights are drawn over the shadows
        let o = overlay(&m, BOTH, MarkColours::DEFAULT, 1).unwrap();
        assert_eq!(o.size, [1, 1]);
        assert_eq!(pixels(&o), [red]);
        let o = overlay(&m, SHADOWS, MarkColours::DEFAULT, 1).unwrap();
        assert_eq!(pixels(&o), [blue]);
    }

    #[test]
    fn joining_fits_the_largest_side_also_when_only_one_side_is_too_long() {
        // 9 × 2 on a side of 4: 5 × 1 after one joining, 3 × 1 after two
        let mut data = vec![0; 18];
        data[8] = B; // the last cell of the first row
        data[9] = DARK; // the first cell of the second row
        let m = map(9, 2, data);
        let o = overlay(&m, BOTH, MarkColours::DEFAULT, 4).unwrap();
        assert_eq!(o.size, [3, 1]);
        assert!(o.size.iter().all(|&side| side <= 4));
        assert_eq!(
            pixels(&o),
            [MarkColour::Blue.rgba(), CLEAR_RGBA, MarkColour::Red.rgba()],
            "the marks stay at their ends"
        );
        for max_side in 1..=9 {
            let o = overlay(&m, BOTH, MarkColours::DEFAULT, max_side).unwrap();
            assert!(o.size.iter().all(|&side| side <= max_side), "{max_side}");
            assert_eq!(o.rgba.len(), o.size[0] * o.size[1] * 4, "{max_side}");
        }
    }

    /// Where a texture coordinate lies in the original map, in cells from its left or top edge:
    /// the overlay has `side` pixels of `joined` cells each.
    fn cells(coordinate: f32, side: usize, joined: usize) -> f32 {
        coordinate * side as f32 * joined as f32
    }

    #[test]
    fn a_corner_of_an_odd_map_stays_on_the_same_image_point_after_joining() {
        // 5 × 3 cells: before joining the corner (1, 1) is 5 and 3 cells from the top left
        let m = map(5, 3, vec![0; 15]);
        let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let whole = overlay(&m, BOTH, MarkColours::DEFAULT, 8).unwrap();
        assert_eq!(overlay_uv(corners, whole.uv_scale), corners);

        // joined once: 3 × 2 joined cells, which reach to 6 and 4 cells
        let once = overlay(&m, BOTH, MarkColours::DEFAULT, 4).unwrap();
        assert_eq!(once.size, [3, 2]);
        assert!((once.uv_scale[0] - 5.0 / 6.0).abs() < 1e-6);
        assert!((once.uv_scale[1] - 3.0 / 4.0).abs() < 1e-6);
        let uv = overlay_uv(corners, once.uv_scale);
        assert_eq!(uv[0], [0.0, 0.0]);
        assert!((cells(uv[2][0], 3, 2) - 5.0).abs() < 1e-5);
        assert!((cells(uv[2][1], 2, 2) - 3.0).abs() < 1e-5);
        assert!((cells(uv[1][0], 3, 2) - 5.0).abs() < 1e-5);
        assert!((cells(uv[3][1], 2, 2) - 3.0).abs() < 1e-5);

        // joined twice: 2 × 1 cells of 4 × 4, which reach to 8 and 4 cells
        let twice = overlay(&m, BOTH, MarkColours::DEFAULT, 2).unwrap();
        assert_eq!(twice.size, [2, 1]);
        let uv = overlay_uv(corners, twice.uv_scale);
        assert!((cells(uv[2][0], 2, 4) - 5.0).abs() < 1e-5);
        assert!((cells(uv[2][1], 1, 4) - 3.0).abs() < 1e-5);

        // a point inside the map, and a turned image (u and v swapped between the corners)
        let turned = [[0.4, 1.0], [0.4, 0.0], [1.0, 0.0], [1.0, 1.0]];
        let uv = overlay_uv(turned, once.uv_scale);
        assert!((cells(uv[0][0], 3, 2) - 2.0).abs() < 1e-5);
        assert!((cells(uv[0][1], 2, 2) - 3.0).abs() < 1e-5);
        assert!((cells(uv[2][0], 3, 2) - 5.0).abs() < 1e-5);
        assert_eq!(uv[2][1], 0.0);
    }

    #[test]
    fn an_even_side_keeps_its_coordinates_when_joined() {
        let m = map(8, 6, vec![0; 48]);
        let o = overlay(&m, BOTH, MarkColours::DEFAULT, 4).unwrap();
        assert_eq!(o.size, [4, 3]);
        assert_eq!(o.uv_scale, [1.0, 1.0]);
    }

    #[test]
    fn a_map_that_cannot_be_drawn_gives_no_overlay() {
        // the data is shorter or longer than width × height
        assert_eq!(
            overlay(&map(3, 2, vec![R; 5]), BOTH, MarkColours::DEFAULT, 16),
            None
        );
        assert_eq!(
            overlay(&map(3, 2, vec![R; 7]), BOTH, MarkColours::DEFAULT, 16),
            None
        );
        assert_eq!(
            overlay(&map(3, 2, Vec::new()), BOTH, MarkColours::DEFAULT, 1),
            None
        );
        // no cells, or no texture side
        assert_eq!(
            overlay(&map(0, 2, Vec::new()), BOTH, MarkColours::DEFAULT, 16),
            None
        );
        assert_eq!(
            overlay(&map(2, 0, Vec::new()), BOTH, MarkColours::DEFAULT, 16),
            None
        );
        assert_eq!(
            overlay(&map(2, 2, vec![R; 4]), BOTH, MarkColours::DEFAULT, 0),
            None
        );
        // a size whose product does not fit is not multiplied blindly
        assert_eq!(
            overlay(
                &map(u32::MAX, u32::MAX, vec![R; 4]),
                BOTH,
                MarkColours::DEFAULT,
                16
            ),
            None
        );
    }

    #[test]
    fn the_texture_is_made_again_only_for_another_map_or_choice() {
        let made = std::cell::Cell::new(0);
        let mut cache = OverlayCache::<Vec<[u8; 4]>>::default();
        let mut texture = |map: &Arc<ClippingMap>, choice: ClipChoice, max_side: usize| {
            cache
                .texture(map, choice, MarkColours::DEFAULT, max_side, |overlay| {
                    made.set(made.get() + 1);
                    pixels(&overlay)
                })
                .map(|(texture, uv_scale)| (texture.clone(), uv_scale))
        };

        let first = Arc::new(map(2, 1, vec![R, DARK]));
        let both = Some((
            vec![MarkColour::Red.rgba(), MarkColour::Blue.rgba()],
            [1.0, 1.0],
        ));
        assert_eq!(texture(&first, BOTH, 16), both);
        assert_eq!(made.get(), 1);
        // the same map and choice, frame after frame: not made again
        for _ in 0..3 {
            assert_eq!(texture(&first, BOTH, 16), both);
        }
        // another `Arc` handle of the same map is the same map
        assert_eq!(texture(&Arc::clone(&first), BOTH, 16), both);
        assert_eq!(made.get(), 1);
        // another choice
        let highlights = Some((vec![MarkColour::Red.rgba(), CLEAR_RGBA], [1.0, 1.0]));
        assert_eq!(texture(&first, HIGHLIGHTS, 16), highlights);
        assert_eq!(texture(&first, HIGHLIGHTS, 16), highlights);
        assert_eq!(made.get(), 2);
        // an equal map in another allocation is another map (the view core made a new one)
        let second = Arc::new(map(2, 1, vec![R, DARK]));
        assert_eq!(texture(&second, HIGHLIGHTS, 16), highlights);
        assert_eq!(texture(&second, HIGHLIGHTS, 16), highlights);
        assert_eq!(made.get(), 3);
        // another largest side joins the cells
        let joined = Some((vec![MarkColour::Red.rgba()], [1.0, 0.5]));
        assert_eq!(texture(&second, HIGHLIGHTS, 1), joined);
        assert_eq!(texture(&second, HIGHLIGHTS, 1), joined);
        assert_eq!(made.get(), 4);
    }

    #[test]
    fn a_released_texture_is_made_again_when_an_overlay_is_shown() {
        let m = Arc::new(map(1, 1, vec![DARK]));
        let mut cache = OverlayCache::<u32>::default();
        assert!(!cache.is_kept());
        // kept between the frames: the second call does not make it
        assert_eq!(
            cache.texture(&m, SHADOWS, MarkColours::DEFAULT, 16, |_| 1),
            Some((&1, [1.0, 1.0]))
        );
        assert_eq!(
            cache.texture(&m, SHADOWS, MarkColours::DEFAULT, 16, |_| 2),
            Some((&1, [1.0, 1.0]))
        );
        assert!(cache.is_kept());
        cache.release();
        assert!(!cache.is_kept());
        assert_eq!(
            cache.texture(&m, SHADOWS, MarkColours::DEFAULT, 16, |_| 3),
            Some((&3, [1.0, 1.0]))
        );
    }

    #[test]
    fn a_map_that_cannot_be_drawn_is_tried_once() {
        let broken = Arc::new(map(3, 2, vec![R; 5]));
        let mut cache = OverlayCache::<()>::default();
        let mut tried = 0;
        for _ in 0..3 {
            let texture = cache.texture(&broken, BOTH, MarkColours::DEFAULT, 16, |_| tried += 1);
            assert!(texture.is_none());
        }
        assert_eq!(tried, 0, "nothing is uploaded for it");
        assert!(cache.is_kept(), "the note that it cannot be drawn is kept");
        // a good map after it is drawn
        let good = Arc::new(map(1, 1, vec![G]));
        assert!(
            cache
                .texture(&good, BOTH, MarkColours::DEFAULT, 16, |_| tried += 1)
                .is_some()
        );
        assert_eq!(tried, 1);
    }
}
