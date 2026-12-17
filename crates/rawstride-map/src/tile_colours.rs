/// The window theme used to colour a map tile. Both themes give a light map, the dark one a
/// little darker so that it does not glare (ADR 0028 L9-Q13); a tile is never inverted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TileTheme {
    Dark,
    Light,
}

/// Adjust HSL lightness and saturation in place, preserving hue and alpha.
pub fn tile_colours(rgba: &mut [u8], theme: TileTheme) {
    let (pixels, remainder) = rgba.as_chunks_mut::<4>();
    if !remainder.is_empty() {
        return;
    }
    for [red, green, blue, _] in pixels {
        let rgb = [*red, *green, *blue].map(|channel| f32::from(channel) / 255.0);
        let [r, g, b] = rgb;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let chroma = max - min;
        let lightness = (max + min) / 2.0;
        let saturation = if chroma == 0.0 {
            0.0
        } else {
            chroma / (1.0 - (2.0 * lightness - 1.0).abs())
        };
        let (lightness, saturation) = match theme {
            TileTheme::Dark => (0.88 * lightness, 0.75 * saturation),
            TileTheme::Light => (lightness, 0.75 * saturation),
        };
        let new_chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
        // Each channel's position within the original chroma preserves the HSL hue.
        let channel = |value| {
            let hue_component = if chroma == 0.0 {
                0.0
            } else {
                (value - min) / chroma - 0.5
            };
            ((lightness + hue_component * new_chroma) * 255.0).round() as u8
        };
        [*red, *green, *blue] = rgb.map(channel);
    }
}
