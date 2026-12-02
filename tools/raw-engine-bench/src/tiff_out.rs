//! An uncompressed 8-bit RGB TIFF writer for the `save` mode (T406 point 5): a little-endian
//! baseline TIFF with one strip, written by the tool's own code (no image crate).

use std::io::Write;
use std::path::Path;

/// TIFF field types.
const SHORT: u16 = 3;
const LONG: u16 = 4;
const RATIONAL: u16 = 5;

/// The entries of the one image directory, in ascending tag order.
const ENTRIES: u16 = 13;
/// Where the image directory starts (right after the 8-byte header).
const IFD_OFFSET: u32 = 8;
/// After the directory (count, entries, next-directory offset): BitsPerSample's three values.
const BITS_OFFSET: u32 = IFD_OFFSET + 2 + ENTRIES as u32 * 12 + 4;
/// Then XResolution and YResolution (one rational each).
const XRES_OFFSET: u32 = BITS_OFFSET + 6;
const YRES_OFFSET: u32 = XRES_OFFSET + 8;
/// Then the pixels.
pub const DATA_OFFSET: u32 = YRES_OFFSET + 8;

fn entry(out: &mut Vec<u8>, tag: u16, kind: u16, count: u32, value: u32) {
    out.extend_from_slice(&tag.to_le_bytes());
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    if kind == SHORT && count == 1 {
        // A single SHORT sits in the first two bytes of the value field.
        let short = u16::try_from(value).unwrap_or(u16::MAX);
        out.extend_from_slice(&short.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
    } else {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

/// The header, the image directory and its values for an image of `width × height` RGB pixels:
/// everything before the pixel bytes, which follow at [`DATA_OFFSET`].
pub fn header(width: u32, height: u32) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err(format!("an image of {width} x {height} pixels is empty"));
    }
    let bytes = u64::from(width) * u64::from(height) * 3;
    let strip = u32::try_from(bytes)
        .ok()
        .filter(|b| b.checked_add(DATA_OFFSET).is_some())
        .ok_or_else(|| format!("an image of {width} x {height} pixels is too large for a TIFF"))?;
    let mut out = Vec::with_capacity(DATA_OFFSET as usize);
    out.extend_from_slice(b"II");
    out.extend_from_slice(&42u16.to_le_bytes());
    out.extend_from_slice(&IFD_OFFSET.to_le_bytes());
    out.extend_from_slice(&ENTRIES.to_le_bytes());
    entry(&mut out, 256, LONG, 1, width); // ImageWidth
    entry(&mut out, 257, LONG, 1, height); // ImageLength
    entry(&mut out, 258, SHORT, 3, BITS_OFFSET); // BitsPerSample 8, 8, 8
    entry(&mut out, 259, SHORT, 1, 1); // Compression: none
    entry(&mut out, 262, SHORT, 1, 2); // PhotometricInterpretation: RGB
    entry(&mut out, 273, LONG, 1, DATA_OFFSET); // StripOffsets
    entry(&mut out, 277, SHORT, 1, 3); // SamplesPerPixel
    entry(&mut out, 278, LONG, 1, height); // RowsPerStrip: one strip
    entry(&mut out, 279, LONG, 1, strip); // StripByteCounts
    entry(&mut out, 282, RATIONAL, 1, XRES_OFFSET); // XResolution
    entry(&mut out, 283, RATIONAL, 1, YRES_OFFSET); // YResolution
    entry(&mut out, 284, SHORT, 1, 1); // PlanarConfiguration: chunky
    entry(&mut out, 296, SHORT, 1, 2); // ResolutionUnit: inch
    out.extend_from_slice(&0u32.to_le_bytes()); // no next directory
    for _ in 0..3 {
        out.extend_from_slice(&8u16.to_le_bytes());
    }
    for _ in 0..2 {
        out.extend_from_slice(&72u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
    }
    if out.len() != DATA_OFFSET as usize {
        return Err(format!(
            "the TIFF header has {} bytes, not {DATA_OFFSET}",
            out.len()
        ));
    }
    Ok(out)
}

/// Writes `data` (`width × height × 3` bytes, RGB, rows top to bottom) as a TIFF to `out`.
pub fn write_rgb8(
    out: &mut impl Write,
    width: u32,
    height: u32,
    data: &[u8],
) -> Result<(), String> {
    let head = header(width, height)?;
    let expected = u64::from(width) * u64::from(height) * 3;
    if data.len() as u64 != expected {
        return Err(format!(
            "an image of {width} x {height} pixels needs {expected} bytes, not {}",
            data.len()
        ));
    }
    out.write_all(&head).map_err(|e| e.to_string())?;
    out.write_all(data).map_err(|e| e.to_string())
}

/// Writes the image as a TIFF file at `path` (replacing a file that is there).
pub fn save_rgb8(path: &Path, width: u32, height: u32, data: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut w = std::io::BufWriter::new(file);
    write_rgb8(&mut w, width, height, data).map_err(|e| format!("{}: {e}", path.display()))?;
    w.flush().map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(b: &[u8], at: usize) -> u16 {
        u16::from_le_bytes([b[at], b[at + 1]])
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
    }

    /// (type, count, value or offset) of `tag` in the first directory.
    fn tag(b: &[u8], tag: u16) -> Option<(u16, u32, u32)> {
        let ifd = u32_at(b, 4) as usize;
        let n = u16_at(b, ifd) as usize;
        (0..n).map(|i| ifd + 2 + i * 12).find_map(|e| {
            (u16_at(b, e) == tag).then(|| {
                let kind = u16_at(b, e + 2);
                let count = u32_at(b, e + 4);
                let value = if kind == SHORT && count == 1 {
                    u32::from(u16_at(b, e + 8))
                } else {
                    u32_at(b, e + 8)
                };
                (kind, count, value)
            })
        })
    }

    #[test]
    fn a_small_image_gives_the_expected_header_tags_and_pixels() {
        let (w, h) = (3u32, 2u32);
        let pixels: Vec<u8> = (0..(w * h * 3) as u8).map(|v| v * 10 + 1).collect();
        let mut file = Vec::new();
        write_rgb8(&mut file, w, h, &pixels).expect("write");

        assert_eq!(&file[0..4], b"II*\0");
        assert_eq!(file.len(), DATA_OFFSET as usize + pixels.len());
        assert_eq!(tag(&file, 256), Some((LONG, 1, w)));
        assert_eq!(tag(&file, 257), Some((LONG, 1, h)));
        let (kind, count, at) = tag(&file, 258).expect("BitsPerSample");
        assert_eq!((kind, count), (SHORT, 3));
        let at = at as usize;
        assert_eq!(
            [
                u16_at(&file, at),
                u16_at(&file, at + 2),
                u16_at(&file, at + 4)
            ],
            [8, 8, 8]
        );
        assert_eq!(tag(&file, 259), Some((SHORT, 1, 1)), "no compression");
        assert_eq!(tag(&file, 262), Some((SHORT, 1, 2)), "RGB");
        assert_eq!(tag(&file, 277), Some((SHORT, 1, 3)), "3 samples");
        assert_eq!(tag(&file, 278), Some((LONG, 1, h)));
        assert_eq!(tag(&file, 279), Some((LONG, 1, w * h * 3)));
        assert_eq!(tag(&file, 284), Some((SHORT, 1, 1)));
        let (_, _, strip) = tag(&file, 273).expect("StripOffsets");
        assert_eq!(&file[strip as usize..], &pixels[..]);
        // The directory's tags are in ascending order and it is the only one.
        let n = u16_at(&file, 8) as usize;
        let tags: Vec<u16> = (0..n).map(|i| u16_at(&file, 10 + i * 12)).collect();
        assert!(tags.windows(2).all(|p| p[0] < p[1]), "{tags:?}");
        assert_eq!(u32_at(&file, 10 + n * 12), 0);
    }

    #[test]
    fn a_wrong_data_length_or_an_empty_image_is_refused() {
        let mut file = Vec::new();
        assert!(write_rgb8(&mut file, 2, 2, &[0; 11]).is_err());
        assert!(write_rgb8(&mut file, 0, 2, &[]).is_err());
        assert!(file.is_empty());
    }
}
