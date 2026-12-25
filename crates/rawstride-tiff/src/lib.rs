//! TIFF decoding to 8-bit RGB for RawStride (ADR 0015 §4.1).
//!
//! The decoder and the sample conversions moved here from `src-tauri` (`tiff_view.rs` and
//! `imaging.rs`) unchanged in behaviour and messages (ADR 0015 D1). Additions:
//! - an optional memory limit for one decode (`decode_rgb8(path, Some(bytes))`, ADR 0015 Q4),
//!   for all buffers of the whole image together; `None` decodes without a limit;
//! - one decode at a time in the whole process (ADR 0015 §4.4): `decode_rgb8` holds a private
//!   lock for the whole decode; `dimensions` does not.
//!
//! The target size `fit` and the area-averaging `downscale` moved here from `src-tauri`
//! (`imaging.rs`) in ADR 0015 D3, for the TIFF thumbnails of RawStride.
//!
//! `decode_rgb8_for_display` (ADR 0016 C3) decodes like `decode_rgb8` and converts the pixels from
//! the file's embedded ICC profile (tag 34675) into a destination profile; 16-bit RGB is converted
//! before the reduction to 8 bit (ADR 0016 §3.1, §4.1). Nothing calls it yet (ADR 0016 C4).
//!
//! Orientation is not applied; `decode_rgb8` does no colour management; CMYK is converted naively.

mod convert;
mod resize;

use std::fmt;
use std::fs::File;
use std::io::{self, BufReader, Read as _, Seek as _};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use rawstride_colour::{Profile, Transform, TransformCache};
use tiff::decoder::ifd::Value;
use tiff::decoder::{ChunkType, Decoder, DecodingResult, Limits};
use tiff::tags::{CompressionMethod, PlanarConfiguration, Predictor, SampleFormat, Tag};
use tiff::{ColorType, TiffUnsupportedError};

pub use convert::{Layout, Rgb8, f32_to_u8, to_rgb8, u16_to_u8};
use convert::{into_rgb8, to_rgb16};
pub use resize::{downscale, fit};

/// Why a TIFF could not be read. Each `String` is the complete message that `Display` shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TiffError {
    /// The file could not be opened ("{path}: {io error}").
    Io(String),
    /// The `tiff` crate refused the file ("TIFF: {error}") or the image data is short.
    Decode(String),
    /// A colour type, sample format or TIFF feature that is not supported.
    Unsupported(String),
    /// The decode needs more memory than `limit` bytes.
    TooLarge { limit: usize },
}

impl fmt::Display for TiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TiffError::Io(m) | TiffError::Decode(m) | TiffError::Unsupported(m) => f.write_str(m),
            TiffError::TooLarge { limit } => write!(
                f,
                "TIFF: the file needs more memory than the limit of {} MB",
                limit / (1024 * 1024)
            ),
        }
    }
}

impl std::error::Error for TiffError {}

/// Maps an error of the `tiff` crate; `LimitsExceeded` is `TooLarge` only when a limit was set.
fn tiff_error(e: tiff::TiffError, limit: Option<usize>) -> TiffError {
    match (e, limit) {
        (tiff::TiffError::LimitsExceeded, Some(limit)) => TiffError::TooLarge { limit },
        (e @ tiff::TiffError::UnsupportedError(_), _) => {
            TiffError::Unsupported(format!("TIFF: {e}"))
        }
        (e, _) => TiffError::Decode(format!("TIFF: {e}")),
    }
}

/// One decode at a time in the whole process (ADR 0015 §4.4).
static DECODE: Mutex<()> = Mutex::new(());

fn decode_lock() -> MutexGuard<'static, ()> {
    DECODE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Holds the decode lock, so tests can check that `decode_rgb8` waits for it.
#[cfg(test)]
fn hold_decode_lock() -> MutexGuard<'static, ()> {
    decode_lock()
}

fn open(path: &Path) -> Result<File, TiffError> {
    File::open(path).map_err(|e| TiffError::Io(format!("{}: {e}", path.display())))
}

/// Reads the header of the first image, within the `tiff` crate's own default limits.
fn read_header(file: File, limit: Option<usize>) -> Result<Decoder<BufReader<File>>, TiffError> {
    Decoder::new(BufReader::with_capacity(1 << 20, file)).map_err(|e| tiff_error(e, limit))
}

/// Opens a file for a decode and refuses it before a buffer of the image is made: when it is not
/// supported, needs more memory than `limit`, or has JPEG data that do not fit it. `for_display`
/// is for the buffers of `decode_rgb8_for_display`.
fn open_checked(
    path: &Path,
    limit: Option<usize>,
    for_display: bool,
) -> Result<(Decoder<BufReader<File>>, Stated), TiffError> {
    let file = open(path)?;
    let same_file = file
        .try_clone()
        .map_err(|e| TiffError::Io(format!("{}: {e}", path.display())))?;
    let mut dec = read_header(file, limit)?;
    // The tags are read before the limit is set: with a small limit the `tiff` crate refuses a
    // tag with several values.
    let stated = Stated::read(&mut dec, limit)?;
    let refuse_over = |need: u128| match limit {
        Some(limit) if need > limit as u128 => Err(TiffError::TooLarge { limit }),
        _ => Ok(()),
    };
    refuse_over(stated.need(for_display))?;
    let jpeg = jpeg_need(&mut dec, &same_file, &stated, limit)?;
    refuse_over(stated.crate_buffer() + stated.float_row + jpeg)?;

    let limits = match limit {
        // Default limits (256 MB) reject large 16-bit files from high-resolution cameras.
        None => Limits::unlimited(),
        Some(bytes) => {
            let mut limits = Limits::default();
            limits.decoding_buffer_size = bytes;
            limits.intermediate_buffer_size = bytes;
            limits
        }
    };
    Ok((dec.with_limits(limits), stated))
}

/// Image size from the TIFF decoder (used when rawstride-raw cannot inspect the file, e.g. BigTIFF).
pub fn dimensions(path: &Path) -> Result<(u32, u32), TiffError> {
    read_header(open(path)?, None)?
        .dimensions()
        .map_err(|e| tiff_error(e, None))
}

/// Decodes the first image of a TIFF to 8-bit RGB. `limit` is the most memory in bytes the
/// buffers of the whole image may use together (`None` = no limit). Only one decode runs at a
/// time.
pub fn decode_rgb8(path: &Path, limit: Option<usize>) -> Result<Rgb8, TiffError> {
    let _decoding = decode_lock();
    let (mut dec, Stated { w, h, layout, .. }) = open_checked(path, limit, false)?;
    let samples = match dec.read_image().map_err(|e| tiff_error(e, limit))? {
        DecodingResult::U8(v) => v,
        DecodingResult::U16(v) => u16_to_u8(&v),
        DecodingResult::F32(v) => f32_to_u8(&v),
        _ => {
            return Err(TiffError::Unsupported(
                "TIFF sample format is not supported yet".into(),
            ));
        }
    };
    into_rgb8(samples, layout, w, h).map_err(TiffError::Decode)
}

/// The TIFF tag that holds an embedded ICC profile (InterColorProfile).
const ICC_PROFILE_TAG: u16 = 34675;

/// Which source profile `decode_rgb8_for_display` used for the pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceColour {
    /// The file's embedded ICC profile.
    Embedded,
    /// No embedded profile, or a layout whose profile is not applied (Gray, GrayAlpha, CMYK);
    /// the pixels are treated as sRGB.
    AssumedSrgb,
    /// The file has a profile that could not be used (the detail, e.g. the `ColourError` text);
    /// the pixels are treated as sRGB.
    Unusable(String),
}

/// Decodes the first image of a TIFF like [`decode_rgb8`] and converts it from its source profile
/// to `destination` (ADR 0016 §4.1). The source profile is the embedded ICC profile for RGB and
/// RGBA, else sRGB (see [`SourceColour`]). 16-bit RGB and RGBA are converted before the
/// reduction to 8 bit. Decode errors are the same as those of `decode_rgb8`; a profile or
/// conversion problem is never an error, only `Unusable`. Only one decode runs at a time.
pub fn decode_rgb8_for_display(
    path: &Path,
    limit: Option<usize>,
    destination: &Profile,
    cache: &TransformCache,
) -> Result<(Rgb8, SourceColour), TiffError> {
    let _decoding = decode_lock();
    let (mut dec, Stated { w, h, layout, .. }) = open_checked(path, limit, true)?;

    let (source, mut colour) = source_profile(&mut dec, layout);
    let transform = match cache.get(&source, destination) {
        Ok(transform) => Some(transform),
        Err(e) => {
            colour = SourceColour::Unusable(e.to_string());
            cache.get(&Profile::srgb(), destination).ok()
        }
    };

    let result = dec.read_image().map_err(|e| tiff_error(e, limit))?;
    let rgb_16_bit = matches!(layout, Layout::Rgb | Layout::Rgba);
    let (image, converted) = match result {
        DecodingResult::U16(v) if rgb_16_bit => {
            let mut data = to_rgb16(v, layout, w, h).map_err(TiffError::Decode)?;
            let converted = convert(transform.as_deref(), |t| t.convert_rgb16(&mut data));
            let image = Rgb8 {
                width: w,
                height: h,
                data: u16_to_u8(&data),
            };
            (image, converted)
        }
        result => {
            let samples = match result {
                DecodingResult::U8(v) => v,
                DecodingResult::U16(v) => u16_to_u8(&v),
                DecodingResult::F32(v) => f32_to_u8(&v),
                _ => {
                    return Err(TiffError::Unsupported(
                        "TIFF sample format is not supported yet".into(),
                    ));
                }
            };
            let mut image = into_rgb8(samples, layout, w, h).map_err(TiffError::Decode)?;
            let converted = convert(transform.as_deref(), |t| t.convert_rgb8(&mut image.data));
            (image, converted)
        }
    };
    if let Err(detail) = converted {
        colour = SourceColour::Unusable(detail);
    }
    Ok((image, colour))
}

/// What the file states about its first image.
struct Stated {
    w: u32,
    h: u32,
    layout: Layout,
    /// Bytes per sample in the `tiff` crate's buffer: 1, 2 or 4.
    sample_bytes: u8,
    /// The channels are stored one after the other; the `tiff` crate reads the first only.
    planar: bool,
    /// Bytes of the row the `tiff` crate copies for the floating-point predictor, as wide as the
    /// strip or tile says it is; 0 without that predictor.
    float_row: u128,
}

impl Stated {
    fn read(dec: &mut Decoder<BufReader<File>>, limit: Option<usize>) -> Result<Self, TiffError> {
        let (w, h) = dec.dimensions().map_err(|e| tiff_error(e, limit))?;
        let color = dec.colortype().map_err(|e| tiff_error(e, limit))?;
        let (layout, bits) = layout_of(color)?;
        let format = dec
            .find_tag_unsigned_vec::<u16>(Tag::SampleFormat)
            .map_err(|e| tiff_error(e, limit))?
            .and_then(|formats| formats.first().copied())
            .map_or(SampleFormat::Uint, SampleFormat::from_u16_exhaustive);
        let planar = dec
            .find_tag_unsigned::<u16>(Tag::PlanarConfiguration)
            .map_err(|e| tiff_error(e, limit))?
            == Some(PlanarConfiguration::Planar.to_u16());
        let predictor = dec
            .find_tag_unsigned::<u16>(Tag::Predictor)
            .map_err(|e| tiff_error(e, limit))?;
        let mut stated = Self {
            w,
            h,
            layout,
            sample_bytes: sample_bytes(color, format, bits)?,
            planar,
            float_row: 0,
        };
        // The crate refuses this predictor for other samples than float.
        if format == SampleFormat::IEEEFP && predictor == Some(Predictor::FloatingPoint.to_u16()) {
            stated.float_row = u128::from(dec.chunk_dimensions().0)
                * u128::from(stated.channels())
                * u128::from(stated.sample_bytes);
        }
        Ok(stated)
    }

    fn pixels(&self) -> u128 {
        u128::from(self.w) * u128::from(self.h)
    }

    /// Samples per pixel in the `tiff` crate's buffer.
    fn channels(&self) -> u8 {
        if self.planar {
            1
        } else {
            self.layout.channels() as u8
        }
    }

    /// Bytes of the `tiff` crate's buffer. The sums in `u128` cannot overflow.
    fn crate_buffer(&self) -> u128 {
        self.pixels() * u128::from(self.channels()) * u128::from(self.sample_bytes)
    }

    /// Bytes of the buffers of the whole image at the worst moment of the decode, without what
    /// the JPEG decoder and the floating-point predictor need.
    fn need(&self, for_display: bool) -> u128 {
        let first = self.crate_buffer();
        let samples = self.pixels() * u128::from(self.channels());
        // Of a planar image with several channels no RGB is made: its data is short.
        let rgb = if usize::from(self.channels()) == self.layout.channels() {
            self.pixels() * 3
        } else {
            0
        };
        match (self.layout, self.sample_bytes) {
            // Converted to the destination with 16 bits: RGB in the first buffer, RGBA in a
            // second one of 16-bit RGB.
            (Layout::Rgb, 2) if for_display => first + rgb,
            (Layout::Rgba, 2) if for_display => first + 2 * rgb,
            (Layout::Gray | Layout::GrayAlpha, 1) => first + rgb,
            // The first buffer is gone when the RGB is made of the 8-bit samples.
            (Layout::Gray | Layout::GrayAlpha, _) => (first + samples).max(samples + rgb),
            // The RGB is made in the buffer of the 8-bit samples.
            (_, 1) => first,
            _ => first + samples,
        }
    }
}

/// The pixel layout of a TIFF colour type, and its bits per sample.
fn layout_of(color: ColorType) -> Result<(Layout, u8), TiffError> {
    match color {
        ColorType::Gray(bits) => Ok((Layout::Gray, bits)),
        ColorType::GrayA(bits) => Ok((Layout::GrayAlpha, bits)),
        ColorType::RGB(bits) => Ok((Layout::Rgb, bits)),
        ColorType::RGBA(bits) => Ok((Layout::Rgba, bits)),
        ColorType::CMYK(bits) => Ok((Layout::Cmyk, bits)),
        other => Err(TiffError::Unsupported(format!(
            "TIFF colour type {other:?} is not supported yet"
        ))),
    }
}

/// Bytes per sample in the `tiff` crate's buffer. Samples that RawStride or the crate does not
/// support are refused here, with the crate's own error if it is the crate that does not.
fn sample_bytes(color: ColorType, format: SampleFormat, bits: u8) -> Result<u8, TiffError> {
    let error = match (format, bits) {
        (SampleFormat::Uint, 8) => return Ok(1),
        (SampleFormat::Uint, 0..8) if matches!(color, ColorType::Gray(_)) => return Ok(1),
        (SampleFormat::Uint, 16) => return Ok(2),
        (SampleFormat::IEEEFP, 32) => return Ok(4),
        (SampleFormat::Uint | SampleFormat::IEEEFP, 32 | 64)
        | (SampleFormat::Int, 8 | 16 | 32 | 64) => {
            return Err(TiffError::Unsupported(
                "TIFF sample format is not supported yet".into(),
            ));
        }
        (SampleFormat::Uint | SampleFormat::Int, 0..=64) => {
            TiffUnsupportedError::UnsupportedColorType(color)
        }
        (SampleFormat::Uint | SampleFormat::Int | SampleFormat::IEEEFP, _) => {
            TiffUnsupportedError::UnsupportedBitsPerChannel(bits)
        }
        (format, _) => TiffUnsupportedError::UnsupportedSampleFormat(vec![format]),
    };
    Err(tiff_error(error.into(), None))
}

/// Reads the JPEG header of each strip or tile (compression 7) and gives the most bytes the JPEG
/// decoder needs for one of them; 0 without JPEG. The decoder makes its buffers from the JPEG's
/// own size, which the `tiff` crate compares with nothing, so a JPEG that is larger than its
/// strip or tile, or has other components, is refused. `file` is the decoder's own file.
fn jpeg_need(
    dec: &mut Decoder<BufReader<File>>,
    file: &File,
    stated: &Stated,
    limit: Option<usize>,
) -> Result<u128, TiffError> {
    let error = |e| tiff_error(e, limit);
    let compression = dec
        .find_tag_unsigned::<u16>(Tag::Compression)
        .map_err(error)?;
    if compression != Some(CompressionMethod::ModernJPEG.to_u16()) {
        return Ok(0);
    }
    let tables = dec
        .find_tag(Tag::JPEGTables)
        .and_then(|value| value.map(Value::into_u8_vec).transpose())
        .map_err(error)?;
    let (width, mut rows) = dec.chunk_dimensions();
    let (kind, offsets, counts) = match dec.get_chunk_type() {
        ChunkType::Strip => {
            // A strip may state more rows than the image has. Rows that fill up the last blocks
            // of the JPEG (at most 32 rows high) are allowed, but no more.
            rows = rows.min(stated.h.div_ceil(32).saturating_mul(32));
            ("strip", Tag::StripOffsets, Tag::StripByteCounts)
        }
        ChunkType::Tile => ("tile", Tag::TileOffsets, Tag::TileByteCounts),
    };
    let offsets = dec.get_tag_u64_vec(offsets).map_err(error)?;
    let counts = dec.get_tag_u64_vec(counts).map_err(error)?;
    let read = if stated.planar {
        offsets.len() / stated.layout.channels()
    } else {
        offsets.len()
    };

    let io_error = |e: io::Error| tiff_error(e.into(), limit);
    let mut headers = JpegHeaders::new(file, offsets.len()).map_err(io_error)?;
    let mut need = 0;
    let mut last = None;
    for chunk in offsets.into_iter().zip(counts).take(read) {
        // Empty tiles of an image can share their data.
        if last.replace(chunk) == Some(chunk) {
            continue;
        }
        let frame = match headers.read_frame(tables.as_deref(), chunk) {
            Ok(frame) => frame,
            // The decode ends here with the decoder's own error.
            Err(Stop::Refused) => break,
            Err(Stop::TooLong) => {
                return Err(TiffError::Decode(format!(
                    "TIFF: the JPEG headers of the {kind}s are too long to check"
                )));
            }
            Err(Stop::Io(e)) => return Err(io_error(e)),
        };
        if u32::from(frame.width) > width || u32::from(frame.height) > rows {
            return Err(TiffError::Decode(format!(
                "TIFF: the JPEG data of a {kind} says {} × {} pixels, but the {kind} has {width} × {rows}",
                frame.width, frame.height
            )));
        }
        if frame.components != stated.channels() {
            return Err(TiffError::Decode(format!(
                "TIFF: the JPEG data of a {kind} says {} components, but the {kind} has {}",
                frame.components,
                stated.channels()
            )));
        }
        need = need.max(frame.need());
    }
    Ok(need)
}

/// The frame header (SOF) that the JPEG decoder makes its buffers from.
struct JpegFrame {
    /// The second byte of its marker: 0xC0 to 0xC3.
    kind: u8,
    width: u16,
    height: u16,
    components: u8,
    /// Samples of all components in whole blocks.
    samples: u64,
}

impl JpegFrame {
    /// The most bytes `jpeg-decoder` 0.3 uses at the same time. Not counted: buffers of a few rows,
    /// and rows that wait when its own threads fall behind.
    fn need(&self) -> u128 {
        let image = u128::from(self.width) * u128::from(self.height) * u128::from(self.components);
        let samples = u128::from(self.samples);
        match self.kind {
            // Lossless: per sample two of 16 bits and a difference of 32 bits.
            0xC3 => 8 * image,
            // Progressive: all coefficients (16 bits) beside the samples and the image.
            0xC2 => 3 * samples + image,
            _ => samples + image,
        }
    }
}

/// Why no frame header was read.
enum Stop {
    /// The JPEG decoder is sure to refuse the data too, before it makes a buffer.
    Refused,
    /// More was read than the headers of a real file can hold.
    TooLong,
    Io(io::Error),
}

/// Reads the headers of the JPEG data in a TIFF byte for byte as `jpeg-decoder` 0.3 does.
struct JpegHeaders<'a> {
    file: BufReader<&'a File>,
    /// Where `file` is.
    at: u64,
    /// What is left of the shared tables, which are read before the strip.
    tables: &'a [u8],
    /// What is left of the strip.
    left: u64,
    /// How many bytes may still be read in all, so that strips that lie over each other cannot
    /// make this take for ever.
    budget: u64,
}

impl<'a> JpegHeaders<'a> {
    fn new(mut file: &'a File, chunks: usize) -> io::Result<Self> {
        file.rewind()?;
        Ok(Self {
            file: BufReader::with_capacity(4096, file),
            at: 0,
            tables: &[],
            left: 0,
            budget: file.metadata()?.len() + 128 * chunks as u64,
        })
    }

    /// The frame header the decoder will use for the strip or tile at `offset` with `count` bytes.
    fn read_frame(
        &mut self,
        tables: Option<&'a [u8]>,
        (offset, count): (u64, u64),
    ) -> Result<JpegFrame, Stop> {
        self.tables = &[];
        self.left = count;
        self.go_to(offset)?;
        if let Some(tables) = tables {
            // The `tiff` crate leaves out the end marker of the tables and the start marker of
            // the strip.
            self.byte()?;
            self.byte()?;
            self.tables = tables.split_last_chunk::<2>().map_or(&[], |(head, _)| head);
        }
        if [self.byte()?, self.byte()?] != [0xFF, 0xD8] {
            return Err(Stop::Refused);
        }
        loop {
            // Other bytes between two segments are passed over, as are fill bytes (0xFF).
            while self.byte()? != 0xFF {}
            let mut marker = self.byte()?;
            while marker == 0xFF {
                marker = self.byte()?;
            }
            match marker {
                0x00 => {}
                0xC0..=0xC3 => return self.frame(marker),
                // Tables (DHT, DQT, DRI), application data and comments.
                0xC4 | 0xDB | 0xDD | 0xE0..=0xEF | 0xFE => {
                    let length = self.segment_length()?;
                    self.skip(length)?;
                }
                // Arithmetic and hierarchical coding are not supported by the decoder; no other
                // marker may come before the frame header.
                _ => return Err(Stop::Refused),
            }
        }
    }

    fn frame(&mut self, kind: u8) -> Result<JpegFrame, Stop> {
        let length = self.segment_length()?;
        let _precision = self.byte()?;
        let height = self.two_bytes()?;
        let width = self.two_bytes()?;
        let components = self.byte()?;
        // A height of 0 (given later by a DNL marker) is not supported by the decoder.
        if height == 0 || width == 0 || length != 6 + 3 * u64::from(components) {
            return Err(Stop::Refused);
        }
        let (mut h_max, mut v_max, mut blocks) = (0, 0, 0);
        for _ in 0..components {
            let _identifier = self.byte()?;
            let sampling = self.byte()?;
            let _quantization_table = self.byte()?;
            let (h, v) = (u64::from(sampling >> 4), u64::from(sampling & 0x0F));
            if !(1..=4).contains(&h) || !(1..=4).contains(&v) {
                return Err(Stop::Refused);
            }
            h_max = h_max.max(h);
            v_max = v_max.max(v);
            blocks += h * v;
        }
        if components == 0 {
            return Err(Stop::Refused);
        }
        let units = u64::from(width).div_ceil(8 * h_max) * u64::from(height).div_ceil(8 * v_max);
        Ok(JpegFrame {
            kind,
            width,
            height,
            components,
            samples: units * blocks * 64,
        })
    }

    fn byte(&mut self) -> Result<u8, Stop> {
        self.budget = self.budget.checked_sub(1).ok_or(Stop::TooLong)?;
        if let Some((&byte, rest)) = self.tables.split_first() {
            self.tables = rest;
            return Ok(byte);
        }
        self.left = self.left.checked_sub(1).ok_or(Stop::Refused)?;
        let mut byte = [0];
        match self.file.read_exact(&mut byte) {
            Ok(()) => {
                self.at += 1;
                let [byte] = byte;
                Ok(byte)
            }
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Err(Stop::Refused),
            Err(e) => Err(Stop::Io(e)),
        }
    }

    fn two_bytes(&mut self) -> Result<u16, Stop> {
        Ok(u16::from_be_bytes([self.byte()?, self.byte()?]))
    }

    /// The length of a segment without the two bytes of the length itself.
    fn segment_length(&mut self) -> Result<u64, Stop> {
        u64::from(self.two_bytes()?)
            .checked_sub(2)
            .ok_or(Stop::Refused)
    }

    fn skip(&mut self, length: u64) -> Result<(), Stop> {
        let in_tables = length.min(self.tables.len() as u64);
        self.tables = self.tables.get(in_tables as usize..).unwrap_or_default();
        let length = length - in_tables;
        self.left = self.left.checked_sub(length).ok_or(Stop::Refused)?;
        self.go_to(self.at.saturating_add(length))
    }

    /// Moves in the file, within the bytes already read if it can.
    fn go_to(&mut self, offset: u64) -> Result<(), Stop> {
        // The `tiff` crate cannot go to an offset over `i64::MAX` either.
        let (Ok(to), Ok(from)) = (i64::try_from(offset), i64::try_from(self.at)) else {
            return Err(Stop::Refused);
        };
        self.file.seek_relative(to - from).map_err(Stop::Io)?;
        self.at = offset;
        Ok(())
    }
}

/// The source profile of the pixels and how it was chosen. The embedded profile is applied to
/// RGB and RGBA only: a gray or CMYK profile does not describe the RGB that `to_rgb8` makes
/// (ADR 0016 §3.2).
fn source_profile<R: std::io::Read + std::io::Seek>(
    dec: &mut Decoder<R>,
    layout: Layout,
) -> (Profile, SourceColour) {
    if !matches!(layout, Layout::Rgb | Layout::Rgba) {
        return (Profile::srgb(), SourceColour::AssumedSrgb);
    }
    let bytes = dec
        .find_tag(Tag::Unknown(ICC_PROFILE_TAG))
        .and_then(|value| value.map(icc_bytes).transpose());
    match bytes {
        Ok(None) => (Profile::srgb(), SourceColour::AssumedSrgb),
        Ok(Some(bytes)) => match Profile::from_icc(&bytes) {
            Ok(profile) => (profile, SourceColour::Embedded),
            Err(e) => (Profile::srgb(), SourceColour::Unusable(e.to_string())),
        },
        Err(e) => (
            Profile::srgb(),
            SourceColour::Unusable(format!("TIFF ICC profile tag: {e}")),
        ),
    }
}

/// The bytes of the ICC profile tag. The `tiff` crate reads type UNDEFINED (as Lightroom writes
/// it) as bytes (`into_u8_vec`), but type BYTE longer than 4 bytes as `UnsignedBig` values, so
/// those are taken one by one.
fn icc_bytes(value: Value) -> tiff::TiffResult<Vec<u8>> {
    match value {
        Value::List(items) if matches!(items.first(), Some(Value::UnsignedBig(_))) => items
            .into_iter()
            .map(|v| v.into_u64().and_then(|n| Ok(u8::try_from(n)?)))
            .collect(),
        value => value.into_u8_vec(),
    }
}

/// Runs a conversion if there is a transform; an error becomes its text. Without a transform
/// (no transform could be built at all) the data stays as it is.
fn convert(
    transform: Option<&Transform>,
    run: impl FnOnce(&Transform) -> Result<(), rawstride_colour::ColourError>,
) -> Result<(), String> {
    match transform {
        Some(transform) => run(transform).map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
