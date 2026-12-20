//! Canon CR3 (ADR 0036). Only descend along the known box paths, at most
//! moov/trak/mdia/minf/stbl/sample table. All paths share one box budget.

use std::io;

use crate::{Error, Format, ImageInfo, PreviewRef, Result, Source, jpeg, tiff};

const CANON: [u8; 16] = 0x85c0b687_820f_11e0_8111_f4ce462b6a48_u128.to_be_bytes();
const PREVIEW: [u8; 16] = 0xeaf42b5e_1c98_4b88_b9fb_b7dc406e4d16_u128.to_be_bytes();
const MAX_BOXES: usize = 4096;

#[derive(Clone, Copy)]
struct Region {
    start: u64,
    end: u64,
}

impl Region {
    fn skip(self, bytes: u64) -> Option<Self> {
        let start = self.start.checked_add(bytes)?;
        (start <= self.end).then_some(Self { start, ..self })
    }

    fn take(self, bytes: u64) -> Option<Self> {
        let end = self.skip(bytes)?.start;
        Some(Self { end, ..self })
    }

    fn read<const N: usize>(self, src: &mut impl Source) -> Option<[u8; N]> {
        self.take(N as u64)?;
        let mut bytes = [0; N];
        src.read_at(self.start, &mut bytes).ok()?;
        Some(bytes)
    }

    fn word(self, src: &mut impl Source) -> Option<u32> {
        self.read(src).map(u32::from_be_bytes)
    }

    // Advance the sibling cursor only for a complete, forward-moving box.
    fn next_box(
        &mut self,
        src: &mut impl Source,
        remaining: &mut usize,
    ) -> Option<([u8; 4], Self)> {
        *remaining = remaining.checked_sub(1)?;
        let [a, b, c, d, e, f, g, h] = self.read(src)?;
        let (header, end) = match u32::from_be_bytes([a, b, c, d]) {
            0 => (8, self.end),
            1 => (
                16,
                self.take(u64::from_be_bytes(self.skip(8)?.read(src)?))?.end,
            ),
            size => (8, self.take(u64::from(size))?.end),
        };
        let body = Self {
            start: self.start,
            end,
        }
        .skip(header)?;
        self.start = end;
        Some(([e, f, g, h], body))
    }
}

/// A TIFF offset is relative to its CMT payload. Also bound the JPEG marker
/// reader to the declared byte length, even for a short frame header.
struct Window<'a, S>(&'a mut S, Region);

impl<S: Source> Source for Window<'_, S> {
    fn len(&self) -> u64 {
        self.1.end - self.1.start
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        let range = self
            .1
            .skip(offset)
            .and_then(|r| r.take(buf.len() as u64))
            .ok_or(io::ErrorKind::UnexpectedEof)?;
        self.0.read_at(range.start, buf)
    }
}

pub(crate) fn after_ftyp(src: &mut impl Source) -> Option<u64> {
    let mut file = Region {
        start: 0,
        end: src.len(),
    };
    let (kind, brand) = file.next_box(src, &mut 1)?;
    (kind == *b"ftyp" && brand.read::<4>(src)? == *b"crx ").then_some(file.start)
}

#[derive(Default)]
struct Parts {
    cmt1: Option<Region>,
    cmt2: Option<Region>,
    thumb: Option<Region>,
    preview: Option<Region>,
    full: Option<Region>,
}

fn boxed_jpeg(src: &mut impl Source, body: Region, length_at: u64) -> Option<Region> {
    let length = body.skip(length_at)?.word(src)?;
    body.skip(16)?.take(u64::from(length))
}

fn movie(src: &mut impl Source, mut boxes: Region, remaining: &mut usize, parts: &mut Parts) {
    let mut first_track = true;
    while let Some((kind, body)) = boxes.next_box(src, remaining) {
        match &kind {
            b"trak" if first_track => {
                first_track = false;
                parts.full = first_sample(src, body, remaining);
            }
            b"uuid" if body.read(src) == Some(CANON) => {
                let Some(mut children) = body.skip(16) else {
                    continue;
                };
                while let Some((name, data)) = children.next_box(src, remaining) {
                    match &name {
                        b"CMT1" => parts.cmt1 = Some(data),
                        b"CMT2" => parts.cmt2 = Some(data),
                        b"THMB" if data.read(src) == Some([0]) => {
                            parts.thumb = boxed_jpeg(src, data, 8)
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

// Both tables start with version and flags. Check the entire declared
// table fits, but read only the first entry, including for RAW bursts.
fn first_sample(src: &mut impl Source, mut boxes: Region, remaining: &mut usize) -> Option<Region> {
    for wanted in [b"mdia", b"minf", b"stbl"] {
        loop {
            let (kind, body) = boxes.next_box(src, remaining)?;
            if &kind == wanted {
                boxes = body;
                break;
            }
        }
    }
    let mut offset = None;
    let mut length = None;
    while let Some((kind, body)) = boxes.next_box(src, remaining) {
        match &kind {
            b"co64" => {
                let count = body.skip(4)?.word(src)?;
                let table = body.skip(8)?.take(u64::from(count) * 8)?;
                offset = Some(u64::from_be_bytes(table.read(src)?));
            }
            b"stsz" => {
                let size = body.skip(4)?.word(src)?;
                let count = body.skip(8)?.word(src)?;
                if count == 0 {
                    return None;
                }
                length = Some(if size == 0 {
                    body.skip(12)?.take(u64::from(count) * 4)?.word(src)?
                } else {
                    size
                });
            }
            _ => {}
        }
    }
    Region {
        start: offset?,
        end: src.len(),
    }
    .take(u64::from(length?))
}

pub(crate) fn inspect_cr3(src: &mut impl Source, start: u64) -> Result<ImageInfo> {
    let mut boxes = Region {
        start,
        end: src.len(),
    };
    let mut remaining = MAX_BOXES - 1;
    let mut parts = Parts::default();
    while let Some((kind, body)) = boxes.next_box(src, &mut remaining) {
        match &kind {
            b"moov" => movie(src, body, &mut remaining, &mut parts),
            b"uuid" if body.read(src) == Some(PREVIEW) => {
                // UUID and eight reserved bytes precede the PRVW box.
                if let Some(mut children) = body.skip(24) {
                    while let Some((name, data)) = children.next_box(src, &mut remaining) {
                        if &name == b"PRVW" {
                            parts.preview = boxed_jpeg(src, data, 12);
                            break;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let mut info = ImageInfo {
        format: Some(Format::Cr3),
        orientation: 1,
        ..ImageInfo::default()
    };
    if let Some(region) = parts.cmt2 {
        tiff::fill_cmt2(&mut Window(src, region), &mut info);
    }
    if let Some(region) = parts.cmt1 {
        tiff::fill_cmt1(&mut Window(src, region), &mut info);
    }
    for (name, region) in [
        ("THMB", parts.thumb),
        ("PRVW", parts.preview),
        ("trak", parts.full),
    ] {
        let Some(range) = region else { continue };
        let mut window = Window(src, range);
        let length = window.len();
        if let Some((width, height)) = jpeg::dimensions(&mut window, 0, length) {
            info.previews.push(PreviewRef {
                offset: range.start,
                length,
                width,
                height,
                source: name.into(),
            });
        }
    }
    if info.previews.is_empty() {
        return Err(Error::Format("CR3: no readable JPEG preview".into()));
    }
    info.previews.sort_by_key(|p| (p.width, p.length));
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ExifColourSpace, SliceSource, inspect_source, tests::tiny_jpeg};

    fn atom(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut bytes = (8 + data.len() as u32).to_be_bytes().to_vec();
        bytes.extend(kind);
        bytes.extend(data);
        bytes
    }

    fn tiff(entries: &[(u16, u16, u32, u32)], text: &[u8]) -> Vec<u8> {
        let mut bytes = b"II*\0\x08\0\0\0".to_vec();
        bytes.extend((entries.len() as u16).to_le_bytes());
        for &(tag, typ, count, value) in entries {
            bytes.extend(tag.to_le_bytes());
            bytes.extend(typ.to_le_bytes());
            bytes.extend(count.to_le_bytes());
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend([0; 4]);
        bytes.extend(text);
        bytes
    }

    fn picture(kind: &[u8; 4], width: u16, at: usize) -> Vec<u8> {
        let jpeg = tiny_jpeg(width, width / 2, None);
        let mut bytes = vec![0; 16]; // Leave the box dimensions zero.
        bytes[at..at + 4].copy_from_slice(&(jpeg.len() as u32).to_be_bytes());
        bytes.extend(jpeg);
        atom(kind, &bytes)
    }

    fn file(exif: bool, fixed: bool) -> Vec<u8> {
        let mut bytes = atom(b"ftyp", b"crx \0\0\0\0");
        bytes.extend(atom(b"uuid", &[0; 16]));
        let mut preview = PREVIEW.to_vec();
        preview.extend([0; 8]);
        preview.extend(picture(b"PRVW", 1620, 12));
        bytes.extend(atom(b"uuid", &preview));

        let full = tiny_jpeg(6000, 3000, None);
        let offset = bytes.len() as u64 + 8;
        bytes.extend(atom(b"mdat", &full));
        let mut canon = CANON.to_vec();
        let ifd0 = tiff(
            &[
                (0x100, 4, 1, 6000),
                (0x101, 4, 1, 3000),
                (0x112, 3, 1, 8),
                (0x10f, 2, 6, 62),
            ],
            b"Canon\0",
        );
        canon.extend(atom(b"CMT1", &ifd0));
        if exif {
            let fields = tiff(
                &[(0x8827, 3, 1, 800), (0xa001, 3, 1, 1), (0xa431, 2, 6, 50)],
                b"01234\0",
            );
            canon.extend(atom(b"CMT2", &fields));
        }
        canon.extend(picture(b"THMB", 160, 8));
        let mut movie = atom(b"uuid", &canon);
        let mut offsets = vec![0; 4];
        offsets.extend(1u32.to_be_bytes());
        offsets.extend(offset.to_be_bytes());
        let mut sizes = vec![0; 4];
        let length = full.len() as u32;
        sizes.extend(if fixed { length } else { 0 }.to_be_bytes());
        sizes.extend(2u32.to_be_bytes());
        if !fixed {
            sizes.extend(length.to_be_bytes());
            sizes.extend(1u32.to_be_bytes());
        }
        let mut track = atom(b"co64", &offsets);
        track.extend(atom(b"stsz", &sizes));
        for kind in [b"stbl", b"minf", b"mdia", b"trak"] {
            track = atom(kind, &track);
        }
        movie.extend(track);
        bytes.extend(atom(b"moov", &movie));
        bytes
    }

    fn find(bytes: &[u8], key: &[u8]) -> usize {
        bytes.windows(key.len()).position(|w| w == key).unwrap()
    }

    fn inspect(bytes: &[u8]) -> Result<ImageInfo> {
        inspect_source(&mut SliceSource(bytes))
    }

    fn widths(bytes: &[u8]) -> Vec<u32> {
        inspect(bytes)
            .unwrap()
            .previews
            .iter()
            .map(|p| p.width)
            .collect()
    }

    #[test]
    fn fields_and_three_jpeg_ranges() {
        let bytes = file(true, false);
        let info = inspect(&bytes).unwrap();
        assert_eq!(info.format, Some(Format::Cr3));
        assert_eq!(info.orientation, 8);
        assert_eq!(info.make.as_deref(), Some("Canon"));
        assert_eq!((info.width, info.height), (Some(6000), Some(3000)));
        assert_eq!(info.iso, Some(800));
        assert_eq!(info.colour_space, ExifColourSpace::Srgb);
        assert_eq!(info.serial_number.as_deref(), Some("01234"));
        assert_eq!(info.previews.len(), 3);
        for (p, w) in info.previews.iter().zip([160, 1620, 6000]) {
            let jpeg = tiny_jpeg(w, w / 2, None);
            assert_eq!((p.width, p.height), (u32::from(w), u32::from(w / 2)));
            assert_eq!(p.offset, find(&bytes, &jpeg) as u64);
            assert_eq!(p.length, jpeg.len() as u64);
        }
    }

    #[test]
    fn without_cmt2_and_with_fixed_sample_size() {
        let bytes = file(false, true);
        let info = inspect(&bytes).unwrap();
        assert_eq!(info.iso, None);
        assert_eq!(info.exposure_time, None);
        assert_eq!(info.f_number, None);
        assert_eq!(info.orientation, 8);
        assert_eq!(widths(&bytes), [160, 1620, 6000]);
    }

    #[test]
    fn cmt_offsets_stay_local() {
        let mut bytes = file(true, false);
        let start = find(&bytes, b"CMT1") + 4;
        let outside = find(&bytes, b"01234") - start;
        bytes[start + 54..start + 58].copy_from_slice(&(outside as u32).to_le_bytes());
        assert_eq!(inspect(&bytes).unwrap().make, None);
        bytes[start] = 0;
        let info = inspect(&bytes).unwrap();
        assert_eq!((info.width, info.height), (None, None));
        assert_eq!(info.orientation, 1);
        assert_eq!(info.iso, Some(800));
    }

    #[test]
    fn thumb_cannot_overrun_parent_or_read_past_jpeg() {
        let mut bytes = file(true, false);
        let at = find(&bytes, b"THMB");
        bytes[at + 12..at + 16].copy_from_slice(&7u32.to_be_bytes());
        assert_eq!(widths(&bytes), [1620, 6000]);
        let mut bytes = file(true, false);
        bytes[at - 4..at].copy_from_slice(&60u32.to_be_bytes());
        assert_eq!(widths(&bytes), [1620, 6000]);
    }

    #[test]
    fn zero_and_extended_box_sizes() {
        let mut bytes = file(true, false);
        let at = find(&bytes, b"THMB") - 4;
        bytes[at..at + 4].fill(0);
        let at = find(&bytes, b"moov") - 4;
        let size = (bytes.len() - at + 8) as u64;
        bytes[at..at + 4].copy_from_slice(&1u32.to_be_bytes());
        bytes.splice(at + 8..at + 8, size.to_be_bytes());
        assert_eq!(widths(&bytes), [160, 1620, 6000]);
        bytes[at + 8..at + 16].fill(255);
        assert_eq!(widths(&bytes), [1620]);
    }

    #[test]
    fn bad_chunk_offset_or_table_count_loses_full_preview() {
        for (kind, delta, len) in [(b"co64", 12, 8), (b"co64", 8, 4), (b"stsz", 12, 4)] {
            let mut bytes = file(true, false);
            let at = find(&bytes, kind) + delta;
            bytes[at..at + len].fill(255);
            assert_eq!(widths(&bytes), [160, 1620]);
        }
    }

    #[test]
    fn brand_and_missing_previews() {
        let mut bytes = atom(b"ftyp", b"crx ");
        assert!(matches!(inspect(&bytes),Err(Error::Format(s)) if s.starts_with("CR3: ")));
        bytes = file(true, false);
        bytes[8..12].copy_from_slice(b"heic");
        assert!(matches!(inspect(&bytes),Err(Error::Format(s)) if s == "not a TIFF/RAW file"));
    }

    #[test]
    fn box_budget_limits_sibling_walk() {
        let mut bytes = file(true, false);
        bytes.splice(16..16, atom(b"free", &[]).repeat(MAX_BOXES));
        assert!(matches!(inspect(&bytes),Err(Error::Format(s)) if s.starts_with("CR3: ")));
    }
}
