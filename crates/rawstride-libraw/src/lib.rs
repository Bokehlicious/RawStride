//! LibRaw binding for RawStride's RAW rendering pipeline (ADR 0006).
//!
//! - One [`Session`] = one opened and unpacked RAW file. Unpacking (~0.3 s for a 61 MP Sony) is
//!   done once; any number of regions can then be rendered from it.
//! - Every render uses the same fixed settings (no auto brightness, no
//!   white-level adjustment from the image data, sensor orientation, 8-bit sRGB). With them a
//!   region is **pixel-identical** to the same area of a whole-image render, so tiles cannot show
//!   seams or differ in colour (measured: docs/analyses/2026-11-04-m2-libraw-decode.md; checked
//!   again by `tests/regions.rs`).
//! - Exposure and white balance are passed per render ([`Adjust`], ADR 0027 §§3.4–3.5) and applied
//!   by LibRaw before the demosaic ([`Session::render_half_adjusted`],
//!   [`Session::render_region_adjusted`]). Every render sets both, so nothing carries over to the
//!   next render. The camera's own brightness and balance are read once at the open.
//! - The demosaic method is chosen per render ([`Demosaic`]): **AHD** is the default and what
//!   [`Session::render_full`] and [`Session::render_region`] use (ADR 0006);
//!   **PPG** is the decided method for the egui loupe (ADR 0008 §11, ADR 0009) and is used through
//!   [`Session::render_full_with`] and [`Session::render_region_with`]. The region identity holds
//!   for both (`tests/regions.rs`).
//! - LibRaw is built with OpenMP: one render uses all cores.
//! - Images come out in **sensor orientation**; the viewer rotates them like the M1 previews.
//! - [`Session::statistics`] gives the histogram and the exposure statistics of the unpacked RAW
//!   data itself (ADR 0017 §2.6, U7): no new decode, and independent of any render.
//! - [`Session::clipping_map`] says where in the image the clipped and the deep-shadow parts of
//!   those statistics are ([`ClippingMap`], ADR 0017 U7b), from the same data by the same rules.

use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::fmt;
use std::path::Path;

/// Errors from LibRaw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LibRaw: {}", self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

#[repr(C)]
struct Info {
    width: c_int,
    height: c_int,
    flip: c_int,
    warnings: c_uint,
    data_errors: c_int,
    short_reads: i64,
    missing: i64,
    file_size: i64,
    damaged: c_int,
    camera_ev: f32,
    camera_ev_from: c_int,
    cam_mul: [f32; 4],
    pre_mul: [f32; 4],
    matrix_mul: [f32; 4],
    daylight_from: c_int,
    measurable: c_int,
    preset_count: c_int,
    other_ids: [u8; 16],
    other_count: c_int,
    presets_ns: i64,
    error: [c_char; 200],
}

const MAX_PRESETS: usize = 96;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ShimPreset {
    name: [c_char; 24],
    mul: [f32; 4],
}

/// Where a file's own brightness ([`CameraExposure`]) comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CameraEv {
    /// A DNG's `BaselineExposure` tag.
    DngBaseline,
    /// A Fujifilm RAW file's maker note, read as ExifTool's `RawExposureBias`.
    Fujifilm,
}

/// The brightness the camera asks for on top of the RAW data, in EV (ADR 0027 W5-Q5), as the file
/// has it: not limited to [`Exposure`]'s range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraExposure {
    pub ev: f32,
    pub from: CameraEv,
}

impl CameraExposure {
    /// The shim's `camera_ev` and `camera_ev_from`; `None` for any source other than 1 and 2.
    fn from_shim(ev: f32, from: c_int) -> Option<CameraExposure> {
        let from = match from {
            1 => CameraEv::DngBaseline,
            2 => CameraEv::Fujifilm,
            _ => return None,
        };
        Some(CameraExposure { ev, from })
    }
}

/// The temporary exposure of one render (ADR 0027 §3.4), in EV: applied by LibRaw before the
/// demosaic (its `exp_shift`, the linear factor 2^EV, with highlight protection when brightening).
/// It is passed with each render and never kept in the [`Session`]; the statistics and the clipping
/// map never see it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exposure {
    ev: f32,
}

impl Exposure {
    /// No correction (0 EV).
    pub const NONE: Exposure = Exposure { ev: 0.0 };
    /// The darkest correction LibRaw takes (its `exp_shift` 0.25).
    pub const MIN_EV: f32 = -2.0;
    /// The brightest correction LibRaw takes (its `exp_shift` 8.0).
    pub const MAX_EV: f32 = 3.0;

    /// The correction `ev`; `None` when it is not finite or lies outside
    /// [`MIN_EV`](Self::MIN_EV)`..=`[`MAX_EV`](Self::MAX_EV).
    pub fn from_ev(ev: f32) -> Option<Exposure> {
        (ev.is_finite() && (Self::MIN_EV..=Self::MAX_EV).contains(&ev)).then_some(Exposure { ev })
    }

    /// The correction in EV.
    pub fn ev(self) -> f32 {
        self.ev
    }

    /// LibRaw's `exp_shift`: the linear factor 2^EV (exactly 0.25 at -2 EV and 8.0 at +3 EV).
    fn shift(self) -> f32 {
        self.ev.exp2()
    }
}

/// The white balance of one render (ADR 0027 §3.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WhiteBalance {
    AsShot,
    Multipliers(Multipliers),
}

/// Finite, positive R, G and B gains with a maximum ratio of 64.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Multipliers([f32; 3]);

impl Multipliers {
    pub fn new(r: f32, g: f32, b: f32) -> Option<Self> {
        let rgb = [r, g, b];
        let low = r.min(g).min(b);
        let high = r.max(g).max(b);
        (rgb.into_iter().all(|v| v.is_finite() && v > 0.0)
            && f64::from(high) <= 64.0 * f64::from(low))
        .then_some(Self(rgb))
    }

    pub fn get(self) -> [f32; 3] {
        self.0
    }

    fn from_shim([r, g, b, _]: [f32; 4]) -> Option<Self> {
        Self::new(r, g, b)
    }
}

/// The temporary exposure and white balance of one render.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adjust {
    pub exposure: Exposure,
    pub white_balance: WhiteBalance,
}

impl Adjust {
    pub const NONE: Self = Self {
        exposure: Exposure::NONE,
        white_balance: WhiteBalance::AsShot,
    };
}

/// Black-subtracted RAW means and photosite counts in R, G, B order. Both mosaic greens count as
/// G. `used` counts the photosites of cells without clipping and with light above deep shadow.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelMeans {
    pub mean: [f64; 3],
    pub used: [u64; 3],
    pub total: [u64; 3],
}

impl ChannelMeans {
    /// A balance with G = 1 when at least half the photosites of each colour are usable and each
    /// mean is positive. Returns `None` if the resulting gains are outside the supported range.
    pub fn multipliers(&self) -> Option<Multipliers> {
        for ((used, total), mean) in self.used.into_iter().zip(self.total).zip(self.mean) {
            if total == 0 || used < total.div_ceil(2) || !mean.is_finite() || mean <= 0.0 {
                return None;
            }
        }
        let [r, g, b] = self.mean;
        Multipliers::new((g / r) as f32, 1.0, (g / b) as f32)
    }
}

/// A named balance from the file's white balance tables.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    pub multipliers: Multipliers,
}

/// White balance values and preset-reading time at open, for tests and logs.
#[derive(Clone, Debug, PartialEq)]
pub struct WbDiagnostics {
    pub cam_mul: [f32; 4],
    pub pre_mul: [f32; 4],
    pub matrix_mul: [f32; 4],
    /// 0 for none, 1 for `pre_mul`, 2 for the matrix.
    pub daylight_from: u8,
    pub other_ids: Vec<u8>,
    pub presets_ns: u64,
}

/// What LibRaw reported while unpacking a file (see `csrc/pwlr.cpp`).
///
/// - `warnings` are LibRaw's `process_warnings` (`LIBRAW_WARN_*`: camera white balance, colour
///   profiles, fallbacks). They do not mean that image data is missing and never make a file
///   count as damaged.
/// - `data_errors` (corrupt data or an unexpected end reported by a decoder) and `missing`
///   (bytes of RAW data the file does not have) do: such a file is refused as damaged.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Diagnostics {
    pub warnings: u32,
    pub data_errors: i32,
    pub short_reads: i64,
    pub missing: i64,
    pub file_size: i64,
    pub damaged: bool,
}

/// The thresholds for the RAW statistics and clipping map (ADR 0027 §3.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Levels {
    /// Clipping level in percent of the span from black to white.
    pub clip_percent: u8,
    /// Deep-shadow level in EV below white, measured over the span from black to white.
    pub shadow_ev: u8,
}

impl Levels {
    pub const DEFAULT: Self = Self {
        clip_percent: 100,
        shadow_ev: 8,
    };
    pub const CLIP_PERCENT_RANGE: std::ops::RangeInclusive<u8> = 90..=100;
    pub const SHADOW_EV_RANGE: std::ops::RangeInclusive<u8> = 5..=12;

    /// An error when either level is outside its supported range.
    pub fn check(self) -> Result<()> {
        if Self::CLIP_PERCENT_RANGE.contains(&self.clip_percent)
            && Self::SHADOW_EV_RANGE.contains(&self.shadow_ev)
        {
            Ok(())
        } else {
            Err(Error(format!(
                "levels out of range: clipping {} %, deep shadows {} EV",
                self.clip_percent, self.shadow_ev
            )))
        }
    }
}

/// The shim's `pwlr_stats` (see `csrc/pwlr.cpp`).
#[repr(C)]
struct Stats {
    histogram: [[u64; 256]; 3],
    pixels: [u64; 3],
    clipped: [u64; 3],
    marked: [u64; 3],
    shadow_pixels: u64,
    deep_shadows: u64,
}

/// The histogram and the exposure statistics of a file's unpacked RAW data (ADR 0017 §2.6, U7),
/// per colour channel in the order R, G, B; the two greens of a Bayer sensor are one G.
///
/// - `histogram`: 256 bins of the values after the black level is subtracted and the camera's
///   white balance applied, scaled so the white level is the top bin, on an sRGB-like curve
///   (U7-Q3).
/// - `pixels`: the pixels counted per channel, the sum of its bins. A mosaic has one channel per
///   photosite, so the three add up to the image's pixel count; a three- or four-colour image has
///   every pixel in every channel.
/// - `clipped`: of them, the pixels with a raw value at or above the white
///   level LibRaw reports (`linear_max` of the channel when the file gives it, else `maximum`),
///   before white balance (U7-Q4).
/// - `marked`: of them, the pixels with a raw value at or above the chosen clipping level.
/// - `deep_shadows` of `shadow_pixels`: the pixels where every channel is below the chosen
///   deep-shadow level above black. A mosaic is judged in cells
///   that hold every colour (2×2 for a Bayer pattern, 3×3 for X-Trans): a cell is in the deep
///   shadows when all its photosites are, and `shadow_pixels` is the pixels of the whole cells.
#[derive(Clone, PartialEq, Eq)]
pub struct RawStatistics {
    pub histogram: [[u64; 256]; 3],
    pub pixels: [u64; 3],
    pub clipped: [u64; 3],
    pub marked: [u64; 3],
    pub shadow_pixels: u64,
    pub deep_shadows: u64,
}

impl fmt::Debug for RawStatistics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RawStatistics")
            .field("pixels", &self.pixels)
            .field("clipped", &self.clipped)
            .field("marked", &self.marked)
            .field("shadow_pixels", &self.shadow_pixels)
            .field("deep_shadows", &self.deep_shadows)
            .finish_non_exhaustive()
    }
}

impl RawStatistics {
    /// The share (0 to 1) of channel `channel`'s pixels at or above white; 0 for a channel
    /// without pixels or a channel number above 2.
    pub fn clipped_share(&self, channel: usize) -> f64 {
        match (self.clipped.get(channel), self.pixels.get(channel)) {
            (Some(&clipped), Some(&pixels)) if pixels > 0 => clipped as f64 / pixels as f64,
            _ => 0.0,
        }
    }

    /// The share (0 to 1) of channel `channel`'s pixels at or above the chosen clipping level;
    /// 0 for a channel without pixels or a channel number above 2.
    pub fn marked_share(&self, channel: usize) -> f64 {
        match (self.marked.get(channel), self.pixels.get(channel)) {
            (Some(&marked), Some(&pixels)) if pixels > 0 => marked as f64 / pixels as f64,
            _ => 0.0,
        }
    }

    /// The share (0 to 1) of the pixels in the deepest shadows.
    pub fn deep_shadow_share(&self) -> f64 {
        if self.shadow_pixels == 0 {
            0.0
        } else {
            self.deep_shadows as f64 / self.shadow_pixels as f64
        }
    }
}

/// Where the clipped highlights and the deepest shadows of a file's unpacked RAW data are
/// (ADR 0017 §2.6, U7b), by the same rules as [`RawStatistics`].
///
/// The visible image (the grid of [`Session::width`] × [`Session::height`], in sensor orientation,
/// no flip applied) is divided into cells of `cell` × `cell` photosites (2 for a Bayer mosaic and
/// a three- or four-colour image, 3 for X-Trans), counted from its top left corner. The map has
/// `width` × `height` cells (the image's size divided by `cell`, rounded up; a cell at the right
/// or bottom edge holds fewer photosites and is judged on those) and `data` holds one byte per
/// cell, row by row. Its bits follow the [`Levels`] used to make the map:
/// - [`CLIPPED_R`](Self::CLIPPED_R), [`CLIPPED_G`](Self::CLIPPED_G),
///   [`CLIPPED_B`](Self::CLIPPED_B) (bits 0–2): at least one photosite of that colour in the cell
///   has a raw value at or above the clipping level, before white balance (the two greens of a
///   Bayer sensor are G);
/// - [`DEEP_SHADOWS`](Self::DEEP_SHADOWS) (bit 3): every photosite of the cell, in every channel,
///   is below the deep-shadow level above black;
/// - bits 4–7 are 0.
#[derive(Clone, PartialEq, Eq)]
pub struct ClippingMap {
    pub cell: u32,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl fmt::Debug for ClippingMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ClippingMap({}x{} cells of {}x{}, {} bytes)",
            self.width,
            self.height,
            self.cell,
            self.cell,
            self.data.len()
        )
    }
}

impl ClippingMap {
    /// A photosite of R in the cell is at the clipping level.
    pub const CLIPPED_R: u8 = 1;
    /// A photosite of G in the cell is at the clipping level.
    pub const CLIPPED_G: u8 = 2;
    /// A photosite of B in the cell is at the clipping level.
    pub const CLIPPED_B: u8 = 4;
    /// The clipped bit of each channel, in the order R, G, B (as [`RawStatistics::marked`]).
    pub const CLIPPED: [u8; 3] = [Self::CLIPPED_R, Self::CLIPPED_G, Self::CLIPPED_B];
    /// Every photosite of the cell is in the deep shadows.
    pub const DEEP_SHADOWS: u8 = 8;
    /// The bits a cell can have; the others are 0.
    pub const USED_BITS: u8 = 0x0f;

    /// The byte of the cell in column `x` and row `y` (in cells); `None` outside the map.
    pub fn at(&self, x: u32, y: u32) -> Option<u8> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let index = (y as usize)
            .checked_mul(self.width as usize)?
            .checked_add(x as usize)?;
        self.data.get(index).copied()
    }
}

/// Prefix of the error for a file whose RAW data is missing or corrupt.
pub const DAMAGED: &str = "damaged:";

/// Prefix of the error for a render that the caller's stop check ended (T327); see
/// [`Error::is_cancelled`].
pub const CANCELLED: &str = "cancelled";

impl Error {
    /// True when a stoppable render was ended by its stop check. A spent session's error (the
    /// text starts with `spent:`) is not one; ask [`Session::is_spent`].
    pub fn is_cancelled(&self) -> bool {
        self.0.starts_with(CANCELLED)
    }
}

/// The type of a stop check as the shim calls it: non-zero ends the render.
type StopFn = extern "C" fn(*mut c_void) -> c_int;

/// What the shim calls for a stop check. `ctx` points at the caller's `&(dyn Fn() -> bool + Sync)`.
/// A panic of the check answers "stop"; it never crosses into C++.
extern "C" fn stop_trampoline(ctx: *mut c_void) -> c_int {
    // SAFETY: `ctx` is the address of a `&(dyn Fn() -> bool + Sync)` that lives on the stack of
    // `Session::render` for the whole call of `pwlr_render`, the only place the shim calls this.
    let stop = unsafe { &*(ctx as *const &(dyn Fn() -> bool + Sync)) };
    let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(stop));
    c_int::from(answer.unwrap_or(true))
}

unsafe extern "C" {
    fn pwlr_version() -> *const c_char;
    fn pwlr_capabilities() -> c_uint;
    fn pwlr_open(path: *const u16, info: *mut Info) -> *mut c_void;
    fn pwlr_presets(session: *mut c_void, out: *mut ShimPreset, max: c_int) -> c_int;
    fn pwlr_render(
        session: *mut c_void,
        quality: c_int,
        half: c_int,
        exp_shift: f32,
        user_mul: *const f32,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        ox: *mut c_int,
        oy: *mut c_int,
        ow: *mut c_int,
        oh: *mut c_int,
        error: *mut c_char,
        stop: Option<StopFn>,
        ctx: *mut c_void,
    ) -> *mut c_void;
    fn pwlr_spent(session: *mut c_void) -> c_int;
    fn pwlr_image(
        img: *const c_void,
        w: *mut c_int,
        h: *mut c_int,
        data: *mut *const u8,
        size: *mut c_uint,
    );
    fn pwlr_free(img: *mut c_void);
    fn pwlr_statistics(
        session: *mut c_void,
        clip_percent: c_uint,
        shadow_ev: c_uint,
        out: *mut Stats,
        error: *mut c_char,
    ) -> c_int;
    fn pwlr_channel_means(
        session: *mut c_void,
        x: c_uint,
        y: c_uint,
        w: c_uint,
        h: c_uint,
        out: *mut ChannelMeans,
        error: *mut c_char,
    ) -> c_int;
    fn pwlr_clipping_map(
        session: *mut c_void,
        clip_percent: c_uint,
        shadow_ev: c_uint,
        map: *mut u8,
        length: usize,
        cell: *mut c_uint,
        width: *mut c_uint,
        height: *mut c_uint,
        error: *mut c_char,
    ) -> c_int;
    fn pwlr_close(session: *mut c_void);
}

/// LibRaw version string, e.g. "0.22.3-Release".
pub fn version() -> String {
    // SAFETY: returns a pointer to a static NUL-terminated string.
    unsafe { CStr::from_ptr(pwlr_version()) }
        .to_string_lossy()
        .into_owned()
}

/// LibRaw capability flags (`libraw_capabilities()`).
pub fn capabilities() -> u32 {
    // SAFETY: plain query without arguments.
    unsafe { pwlr_capabilities() }
}

/// The demosaic method of a full-resolution render (LibRaw `user_qual`). Half-size renders
/// bin 2×2 pixels and do not demosaic, so the method does not affect them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Demosaic {
    /// AHD: the default and the quality reference (ADR 0006, ADR 0008 §11).
    #[default]
    Ahd,
    /// PPG: the decided method for the viewer core (ADR 0008 §11), about twice as fast as AHD.
    Ppg,
}

impl Demosaic {
    /// LibRaw's `user_qual` value for the method.
    fn user_qual(self) -> c_int {
        match self {
            Demosaic::Ahd => 3,
            Demosaic::Ppg => 2,
        }
    }
}

/// A rectangle in sensor pixels of the visible image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub fn new(x: u32, y: u32, w: u32, h: u32) -> Rect {
        Rect { x, y, w, h }
    }
}

/// An 8-bit RGB image (3 bytes per pixel, rows top to bottom), in sensor orientation.
#[derive(Clone, PartialEq, Eq)]
pub struct Rgb8 {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl fmt::Debug for Rgb8 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Rgb8({}x{}, {} bytes)",
            self.width,
            self.height,
            self.data.len()
        )
    }
}

impl Rgb8 {
    /// Copies the region `r`, which must lie inside the image. A region outside the image —
    /// including one where `x + w` or `y + h` overflows — and a `data` buffer shorter than the
    /// image's size says are refused; nothing is read out of bounds.
    pub fn crop(&self, r: Rect) -> Result<Rgb8> {
        let outside = || {
            Error(format!(
                "crop region {r:?} is outside the image ({}x{})",
                self.width, self.height
            ))
        };
        let Some(x_end) = r.x.checked_add(r.w) else {
            return Err(outside());
        };
        let Some(y_end) = r.y.checked_add(r.h) else {
            return Err(outside());
        };
        if x_end > self.width || y_end > self.height {
            return Err(outside());
        }
        let required = (self.width as usize)
            .checked_mul(self.height as usize)
            .and_then(|pixels| pixels.checked_mul(3))
            .ok_or_else(|| {
                Error(format!(
                    "image {}x{} is too large for its data buffer",
                    self.width, self.height
                ))
            })?;
        if self.data.len() < required {
            return Err(Error(format!(
                "image data is {} bytes, shorter than {}x{}x3 = {required}",
                self.data.len(),
                self.width,
                self.height
            )));
        }
        let row = r.w as usize * 3;
        let mut data = Vec::with_capacity(row * r.h as usize);
        for y in r.y..y_end {
            let start = (y as usize * self.width as usize + r.x as usize) * 3;
            // `start + row <= required <= self.data.len()`; `get` keeps it free of panics.
            let Some(slice) = self.data.get(start..start + row) else {
                return Err(outside());
            };
            data.extend_from_slice(slice);
        }
        Ok(Rgb8 {
            width: r.w,
            height: r.h,
            data,
        })
    }
}

fn wide(path: &Path) -> Vec<u16> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        path.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }
    #[cfg(not(windows))]
    {
        path.to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect()
    }
}

fn c_text(buf: &[c_char]) -> String {
    let bytes: Vec<u8> = buf
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// One opened and unpacked RAW file. Not shared between threads (use one per worker); it can be
/// moved to another thread.
pub struct Session {
    ptr: *mut c_void,
    width: u32,
    height: u32,
    flip: u8,
    diagnostics: Diagnostics,
    camera: Option<CameraExposure>,
    camera_multipliers: Option<Multipliers>,
    daylight: Option<Multipliers>,
    measurable: bool,
    presets: Vec<Preset>,
    wb_diagnostics: WbDiagnostics,
}

// SAFETY: LibRaw's thread-safe build (`raw_r`) keeps all state in the instance; a Session is
// used by one thread at a time (it is Send, not Sync).
unsafe impl Send for Session {}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("flip", &self.flip)
            .finish()
    }
}

impl Session {
    /// Opens and unpacks `path` (the expensive, single-threaded part: ~0.3 s for 61 MP).
    /// A file whose RAW data is missing (truncated) or corrupt is refused with an error that
    /// contains [`DAMAGED`].
    pub fn open(path: &Path) -> Result<Session> {
        Self::open_with_diagnostics(path).0
    }

    /// Like [`open`](Self::open), and also returns what LibRaw reported (also on failure).
    pub fn open_with_diagnostics(path: &Path) -> (Result<Session>, Diagnostics) {
        let w = wide(path);
        let mut info = Info {
            width: 0,
            height: 0,
            flip: 0,
            warnings: 0,
            data_errors: 0,
            short_reads: 0,
            missing: 0,
            file_size: 0,
            damaged: 0,
            camera_ev: 0.0,
            camera_ev_from: 0,
            cam_mul: [0.0; 4],
            pre_mul: [0.0; 4],
            matrix_mul: [0.0; 4],
            daylight_from: 0,
            measurable: 0,
            preset_count: 0,
            other_ids: [0; 16],
            other_count: 0,
            presets_ns: 0,
            error: [0; 200],
        };
        // SAFETY: NUL-terminated UTF-16 path and a valid out-pointer.
        let ptr = unsafe { pwlr_open(w.as_ptr(), &mut info) };
        let diagnostics = Diagnostics {
            warnings: info.warnings,
            data_errors: info.data_errors,
            short_reads: info.short_reads,
            missing: info.missing,
            file_size: info.file_size,
            damaged: info.damaged != 0,
        };
        if ptr.is_null() {
            let e = Error(format!("{}: {}", path.display(), c_text(&info.error)));
            return (Err(e), diagnostics);
        }
        let mut rows = [ShimPreset::default(); MAX_PRESETS];
        let max = info.preset_count.clamp(0, MAX_PRESETS as c_int);
        // SAFETY: `ptr` is a newly opened session and `rows` has room for at least `max` presets.
        let count = unsafe { pwlr_presets(ptr, rows.as_mut_ptr(), max) }.clamp(0, max);
        let presets = rows
            .into_iter()
            .take(count as usize)
            .filter_map(|row| {
                Some(Preset {
                    multipliers: Multipliers::from_shim(row.mul)?,
                    name: c_text(&row.name),
                })
            })
            .collect();
        let s = Session {
            ptr,
            width: info.width.max(0) as u32,
            height: info.height.max(0) as u32,
            flip: info.flip.clamp(0, 7) as u8,
            diagnostics,
            camera: CameraExposure::from_shim(info.camera_ev, info.camera_ev_from),
            camera_multipliers: Multipliers::from_shim(info.cam_mul),
            daylight: match info.daylight_from {
                1 => Multipliers::from_shim(info.pre_mul),
                2 => Multipliers::from_shim(info.matrix_mul),
                _ => None,
            },
            measurable: info.measurable != 0,
            presets,
            wb_diagnostics: WbDiagnostics {
                cam_mul: info.cam_mul,
                pre_mul: info.pre_mul,
                matrix_mul: info.matrix_mul,
                daylight_from: info.daylight_from.clamp(0, 2) as u8,
                other_ids: info
                    .other_ids
                    .into_iter()
                    .take(info.other_count.max(0) as usize)
                    .collect(),
                presets_ns: info.presets_ns.max(0) as u64,
            },
        };
        (Ok(s), diagnostics)
    }

    /// What LibRaw reported while unpacking this file.
    pub fn diagnostics(&self) -> Diagnostics {
        self.diagnostics
    }

    /// The camera's own brightness, read once at the open (ADR 0027 W5-Q5): a DNG's
    /// `BaselineExposure`, or a Fujifilm file's value read as ExifTool's `RawExposureBias`; `None`
    /// for any other file. Given as the file has it, not limited to [`Exposure`]'s range.
    pub fn camera_exposure(&self) -> Option<CameraExposure> {
        self.camera
    }

    /// The camera's as-shot multipliers, read at open.
    pub fn camera_multipliers(&self) -> Option<Multipliers> {
        self.camera_multipliers
    }

    /// LibRaw's daylight multipliers, when available, read at open.
    pub fn daylight(&self) -> Option<Multipliers> {
        self.daylight
    }

    /// The file's named white balance presets, read at open.
    pub fn white_balance_presets(&self) -> &[Preset] {
        &self.presets
    }

    /// The white balance values and timing captured at open, for tests and logs.
    pub fn white_balance_diagnostics(&self) -> WbDiagnostics {
        self.wb_diagnostics.clone()
    }

    /// Whether the file has a RAW layout supported by [`channel_means`](Self::channel_means).
    pub fn can_measure(&self) -> bool {
        self.measurable
    }

    /// Visible image width in sensor orientation.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Visible image height in sensor orientation.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// LibRaw's flip code for the file (0 none, 3 180°, 5 90° CCW, 6 90° CW). The pipeline does
    /// not apply it; the viewer rotates.
    pub fn flip(&self) -> u8 {
        self.flip
    }

    /// The histogram and the exposure statistics of the unpacked RAW data ([`RawStatistics`]).
    /// Computed from the data [`open`](Self::open) unpacked: nothing is decoded again, and a
    /// render before or after does not change the result. `Ok(None)` for a file whose RAW data
    /// is not a Bayer or X-Trans mosaic or a three- or four-colour image of an RGB sensor (for
    /// example floating-point data or a four-colour sensor).
    pub fn statistics(&mut self) -> Result<Option<RawStatistics>> {
        self.statistics_at(Levels::DEFAULT)
    }

    /// As [`statistics`](Self::statistics), using the given clipping and deep-shadow levels.
    pub fn statistics_at(&mut self, levels: Levels) -> Result<Option<RawStatistics>> {
        levels.check()?;
        let mut stats = Box::new(Stats {
            histogram: [[0; 256]; 3],
            pixels: [0; 3],
            clipped: [0; 3],
            marked: [0; 3],
            shadow_pixels: 0,
            deep_shadows: 0,
        });
        let mut err = [0 as c_char; 200];
        // SAFETY: live session (exclusive &mut), a valid out-pointer and error buffer.
        let rc = unsafe {
            pwlr_statistics(
                self.ptr,
                c_uint::from(levels.clip_percent),
                c_uint::from(levels.shadow_ev),
                &mut *stats,
                err.as_mut_ptr(),
            )
        };
        match rc {
            1 => Ok(Some(RawStatistics {
                histogram: stats.histogram,
                pixels: stats.pixels,
                clipped: stats.clipped,
                marked: stats.marked,
                shadow_pixels: stats.shadow_pixels,
                deep_shadows: stats.deep_shadows,
            })),
            0 => Ok(None),
            _ => Err(Error(c_text(&err))),
        }
    }

    /// The RAW means of complete cells inside `r`, in visible sensor coordinates. Returns
    /// `Ok(None)` for the same layouts as [`statistics`](Self::statistics), and `Err` for an
    /// empty or out-of-bounds rectangle or a spent session.
    pub fn channel_means(&mut self, r: Rect) -> Result<Option<ChannelMeans>> {
        let mut out = ChannelMeans {
            mean: [0.0; 3],
            used: [0; 3],
            total: [0; 3],
        };
        let mut err = [0 as c_char; 200];
        // SAFETY: live exclusive session and valid output and error buffers.
        let rc =
            unsafe { pwlr_channel_means(self.ptr, r.x, r.y, r.w, r.h, &mut out, err.as_mut_ptr()) };
        match rc {
            1 => Ok(Some(out)),
            0 => Ok(None),
            _ => Err(Error(c_text(&err))),
        }
    }

    /// Where the clipped highlights and the deepest shadows are ([`ClippingMap`]), by the same
    /// rules and from the same unpacked data as [`statistics`](Self::statistics): nothing is
    /// decoded again, and a render before or after does not change it. `Ok(None)` for the
    /// layouts `statistics` gives `Ok(None)` for; `Err` on an internal failure.
    pub fn clipping_map(&mut self) -> Result<Option<ClippingMap>> {
        self.clipping_map_at(Levels::DEFAULT)
    }

    /// As [`clipping_map`](Self::clipping_map), using the given clipping and deep-shadow levels.
    pub fn clipping_map_at(&mut self, levels: Levels) -> Result<Option<ClippingMap>> {
        levels.check()?;
        let mut err = [0 as c_char; 200];
        let (mut cell, mut width, mut height): (c_uint, c_uint, c_uint) = (0, 0, 0);
        // SAFETY: live session (exclusive &mut); no buffer, so the shim only reads the session and
        // writes the three out-values and the error buffer, all valid.
        let rc = unsafe {
            pwlr_clipping_map(
                self.ptr,
                c_uint::from(levels.clip_percent),
                c_uint::from(levels.shadow_ev),
                std::ptr::null_mut(),
                0,
                &mut cell,
                &mut width,
                &mut height,
                err.as_mut_ptr(),
            )
        };
        match rc {
            1 => {}
            0 => return Ok(None),
            _ => return Err(Error(c_text(&err))),
        }
        let length = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| Error(format!("clipping map: {width}x{height} cells is too large")))?;
        let mut data = Vec::new();
        data.try_reserve_exact(length)
            .map_err(|_| Error(format!("clipping map: out of memory for {length} bytes")))?;
        data.resize(length, 0u8);
        let (mut cell2, mut width2, mut height2): (c_uint, c_uint, c_uint) = (0, 0, 0);
        // SAFETY: live session (exclusive &mut); `data` is a valid buffer of exactly `data.len()`
        // bytes that the shim fills and does not keep; the out-values and error buffer are valid.
        let rc = unsafe {
            pwlr_clipping_map(
                self.ptr,
                c_uint::from(levels.clip_percent),
                c_uint::from(levels.shadow_ev),
                data.as_mut_ptr(),
                data.len(),
                &mut cell2,
                &mut width2,
                &mut height2,
                err.as_mut_ptr(),
            )
        };
        if rc != 1 {
            let reason = c_text(&err);
            return Err(Error(if reason.is_empty() {
                "clipping map: the second call failed".into()
            } else {
                reason
            }));
        }
        if (cell2, width2, height2) != (cell, width, height) {
            return Err(Error(format!(
                "clipping map: the size changed between the calls ({width}x{height} cells of \
                 {cell}, then {width2}x{height2} of {cell2})"
            )));
        }
        Ok(Some(ClippingMap {
            cell,
            width,
            height,
            data,
        }))
    }

    /// Renders the whole image (`r` is `None`) or the region `r`, and returns the image with the
    /// box of the visible image the shim processed: all 0 for the whole image, `r` for a region
    /// of a Bayer file, and for a region of an X-Trans file a wider box that holds `r` (its origin
    /// on a multiple of 1488 px, at least 512 px; `csrc/pwlr.cpp`). The shim sets `adjust` for
    /// every render.
    fn render(
        &mut self,
        half: bool,
        r: Option<Rect>,
        demosaic: Demosaic,
        adjust: Adjust,
        stop: Option<&(dyn Fn() -> bool + Sync)>,
    ) -> Result<(Rgb8, Rect)> {
        let r = r.unwrap_or(Rect::new(0, 0, 0, 0));
        let mut err = [0 as c_char; 200];
        let (mut ox, mut oy, mut ow, mut oh): (c_int, c_int, c_int, c_int) = (0, 0, 0, 0);
        let stop_ref = stop;
        let user_mul = match adjust.white_balance {
            WhiteBalance::AsShot => None,
            WhiteBalance::Multipliers(mul) => {
                let [r, g, b] = mul.get();
                Some([r, g, b, g])
            }
        };
        let mul_ptr = user_mul
            .as_ref()
            .map_or(std::ptr::null(), |mul| mul.as_ptr());
        let (check, ctx): (Option<StopFn>, *mut c_void) = match &stop_ref {
            Some(reference) => (
                Some(stop_trampoline),
                std::ptr::from_ref(reference).cast_mut().cast(),
            ),
            None => (None, std::ptr::null_mut()),
        };
        // SAFETY: live session (exclusive &mut), valid out-pointers and error buffer; `ctx` points
        // at `stop_ref`, which outlives the call, and the shim keeps neither it nor `check`
        // beyond it. `mul_ptr` is null or points to four floats that outlive the call.
        let img = unsafe {
            pwlr_render(
                self.ptr,
                demosaic.user_qual(),
                c_int::from(half),
                adjust.exposure.shift(),
                mul_ptr,
                r.x as c_int,
                r.y as c_int,
                r.w as c_int,
                r.h as c_int,
                &mut ox,
                &mut oy,
                &mut ow,
                &mut oh,
                err.as_mut_ptr(),
                check,
                ctx,
            )
        };
        if img.is_null() {
            return Err(Error(c_text(&err)));
        }
        let (mut w, mut h, mut data, mut size) = (0, 0, std::ptr::null(), 0);
        // SAFETY: img is a valid LibRaw image until pwlr_free below.
        unsafe { pwlr_image(img, &mut w, &mut h, &mut data, &mut size) };
        let expected = w.max(0) as usize * h.max(0) as usize * 3;
        let out = if data.is_null() || (size as usize) < expected {
            Err(Error("image buffer is smaller than its size".into()))
        } else {
            // SAFETY: data points to `size` bytes owned by img, which is still alive.
            let bytes = unsafe { std::slice::from_raw_parts(data, expected) };
            Ok(Rgb8 {
                width: w as u32,
                height: h as u32,
                data: bytes.to_vec(),
            })
        };
        // SAFETY: img came from pwlr_render and is freed exactly once.
        unsafe { pwlr_free(img) };
        let used = Rect::new(
            ox.max(0) as u32,
            oy.max(0) as u32,
            ow.max(0) as u32,
            oh.max(0) as u32,
        );
        out.map(|image| (image, used))
    }

    /// The whole image at full resolution, with AHD.
    pub fn render_full(&mut self) -> Result<Rgb8> {
        self.render_full_with(Demosaic::Ahd)
    }

    /// The whole image at full resolution, with the given demosaic method.
    pub fn render_full_with(&mut self, demosaic: Demosaic) -> Result<Rgb8> {
        self.render(false, None, demosaic, Adjust::NONE, None)
            .map(|(image, _)| image)
    }

    /// The whole image at half resolution (2×2 binning, no demosaicing).
    pub fn render_half(&mut self) -> Result<Rgb8> {
        self.render(true, None, Demosaic::Ahd, Adjust::NONE, None)
            .map(|(image, _)| image)
    }

    /// Like [`render_half`](Self::render_half), and `stop` is asked before LibRaw starts and
    /// while it works (from the thread that renders; it must be quick and may read an atomic set
    /// by another thread). When it answers `true` the render ends with an error for which
    /// [`Error::is_cancelled`] is true. A stop before LibRaw starts costs nothing: the session is
    /// untouched. A stop while LibRaw works makes LibRaw free the unpacked RAW data (measured with
    /// LibRaw 0.22: every time): then [`is_spent`](Self::is_spent) is true and the file must be
    /// opened again (about 0.3 s for 61 Mpix). LibRaw asks only between its stages, so a stop can
    /// take most of a stage to take effect, or come after the last ask and let the render finish.
    pub fn render_half_stoppable(&mut self, stop: &(dyn Fn() -> bool + Sync)) -> Result<Rgb8> {
        self.render_half_exposed(Exposure::NONE, stop)
    }

    /// Like [`render_half_stoppable`](Self::render_half_stoppable) (the same stop and its cost),
    /// with the temporary exposure `exposure` applied by LibRaw before the binning. It is this
    /// render's alone: a later render without it gives the plain image.
    pub fn render_half_exposed(
        &mut self,
        exposure: Exposure,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Result<Rgb8> {
        self.render_half_adjusted(
            Adjust {
                exposure,
                ..Adjust::NONE
            },
            stop,
        )
    }

    /// Like [`render_half_stoppable`](Self::render_half_stoppable), with the same stop and its
    /// cost. LibRaw applies the exposure and white balance for this render before binning.
    pub fn render_half_adjusted(
        &mut self,
        adjust: Adjust,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Result<Rgb8> {
        self.render(true, None, Demosaic::Ahd, adjust, Some(stop))
            .map(|(image, _)| image)
    }

    /// True after a stopped or failed render made LibRaw free the unpacked RAW data (its exception
    /// handler does that for every failure of the processing, not only a stop): every later render,
    /// [`statistics`](Self::statistics), [`channel_means`](Self::channel_means) and
    /// [`clipping_map`](Self::clipping_map) fails with an
    /// error that starts with `spent:`, and the file must be opened again.
    pub fn is_spent(&self) -> bool {
        // SAFETY: live session; the shim only reads a flag.
        unsafe { pwlr_spent(self.ptr) != 0 }
    }

    /// Exactly the region `r`, rendered with AHD and with `margin` extra pixels of context on
    /// every side (clamped at the image border) that are cut off again. The result equals the same
    /// area of [`render_full`](Self::render_full) with a margin of at least 8 px on a Bayer file;
    /// on an X-Trans file (Fujifilm) with any margin, because the shim processes a wider box with
    /// context of its own (its origin on a multiple of 1488 px, 32 px more on every side, at least
    /// 512 px; `csrc/pwlr.cpp`), which also makes a region there slower than one of the same size
    /// on a Bayer file.
    pub fn render_region(&mut self, r: Rect, margin: u32) -> Result<Rgb8> {
        self.render_region_with(r, margin, Demosaic::Ahd)
    }

    /// Like [`render_region`](Self::render_region), with the given demosaic method. The result
    /// equals the same area of [`render_full_with`](Self::render_full_with) with that method (on
    /// a Bayer file with a margin of at least 8 px). An image from LibRaw whose size is not the
    /// box the shim processed, or a box that does not hold the asked one, is refused.
    pub fn render_region_with(&mut self, r: Rect, margin: u32, demosaic: Demosaic) -> Result<Rgb8> {
        self.render_region_checked(r, margin, demosaic, Adjust::NONE, None)
    }

    /// Like [`render_region_with`](Self::render_region_with), with a stop check as in
    /// [`render_half_stoppable`](Self::render_half_stoppable) (the same cost: a stop while LibRaw
    /// works spends the session, see [`is_spent`](Self::is_spent)).
    pub fn render_region_stoppable(
        &mut self,
        r: Rect,
        margin: u32,
        demosaic: Demosaic,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Result<Rgb8> {
        self.render_region_exposed(r, margin, demosaic, Exposure::NONE, stop)
    }

    /// Like [`render_region_stoppable`](Self::render_region_stoppable) (the same stop and its
    /// cost), with the temporary exposure `exposure` applied by LibRaw before the demosaic. It is
    /// this render's alone: a later render without it gives the plain image. The region identity
    /// holds with it: the result equals the same area of the whole image rendered with the same
    /// exposure (on a Bayer file with a margin of at least 8 px; `tests/exposure.rs`).
    pub fn render_region_exposed(
        &mut self,
        r: Rect,
        margin: u32,
        demosaic: Demosaic,
        exposure: Exposure,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Result<Rgb8> {
        self.render_region_adjusted(
            r,
            margin,
            demosaic,
            Adjust {
                exposure,
                ..Adjust::NONE
            },
            stop,
        )
    }

    /// Like [`render_region_stoppable`](Self::render_region_stoppable), with the same stop and its
    /// cost. LibRaw applies the exposure and white balance for this render before demosaicing.
    pub fn render_region_adjusted(
        &mut self,
        r: Rect,
        margin: u32,
        demosaic: Demosaic,
        adjust: Adjust,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Result<Rgb8> {
        self.render_region_checked(r, margin, demosaic, adjust, Some(stop))
    }

    fn render_region_checked(
        &mut self,
        r: Rect,
        margin: u32,
        demosaic: Demosaic,
        adjust: Adjust,
        stop: Option<&(dyn Fn() -> bool + Sync)>,
    ) -> Result<Rgb8> {
        if r.w == 0
            || r.h == 0
            || r.x.saturating_add(r.w) > self.width
            || r.y.saturating_add(r.h) > self.height
        {
            return Err(Error(format!(
                "region {r:?} is outside the image ({}x{})",
                self.width, self.height
            )));
        }
        let x0 = r.x.saturating_sub(margin);
        let y0 = r.y.saturating_sub(margin);
        let x1 = (r.x + r.w).saturating_add(margin).min(self.width);
        let y1 = (r.y + r.h).saturating_add(margin).min(self.height);
        let asked = Rect::new(x0, y0, x1 - x0, y1 - y0);
        let (big, used) = self.render(false, Some(asked), demosaic, adjust, stop)?;
        // The image must be exactly the box the shim processed: the asked one, or (X-Trans) a
        // wider box inside the image that holds it.
        let (ux1, uy1) = (
            u64::from(used.x) + u64::from(used.w),
            u64::from(used.y) + u64::from(used.h),
        );
        let holds = used.x <= x0
            && used.y <= y0
            && ux1 >= u64::from(x1)
            && uy1 >= u64::from(y1)
            && ux1 <= u64::from(self.width)
            && uy1 <= u64::from(self.height);
        if big.width != used.w || big.height != used.h || !holds {
            return Err(Error(format!(
                "LibRaw returned {}x{} for the {}x{} box at {},{} (asked: {}x{} at {x0},{y0})",
                big.width, big.height, used.w, used.h, used.x, used.y, asked.w, asked.h
            )));
        }
        big.crop(Rect::new(r.x - used.x, r.y - used.y, r.w, r.h))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: the pointer came from pwlr_open and is closed exactly once.
        unsafe { pwlr_close(self.ptr) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_balance_multipliers_are_positive_finite_and_within_range() {
        for [r, g, b] in [[2.4, 1.0, 1.6], [1.0; 3], [64.0, 1.0, 1.0]] {
            assert_eq!(
                Multipliers::new(r, g, b).map(Multipliers::get),
                Some([r, g, b])
            );
        }
        for r in [0.0, -1.0, f32::NAN, f32::INFINITY, 64.01] {
            assert_eq!(Multipliers::new(r, 1.0, 1.0), None);
        }
        assert_eq!(Adjust::NONE.white_balance, WhiteBalance::AsShot);
        assert_eq!(Adjust::NONE.exposure.ev(), 0.0);
    }

    #[test]
    fn channel_means_need_positive_means_and_at_least_half_of_every_colour() {
        let whole = ChannelMeans {
            mean: [100.0, 200.0, 50.0],
            used: [4; 3],
            total: [4; 3],
        };
        let expected = Multipliers::new(2.0, 1.0, 4.0);
        assert_eq!(whole.multipliers(), expected);
        assert_eq!(
            ChannelMeans {
                used: [2, 4, 4],
                ..whole
            }
            .multipliers(),
            expected
        );
        for means in [
            ChannelMeans {
                used: [1, 4, 4],
                ..whole
            },
            ChannelMeans {
                total: [0, 4, 4],
                used: [0, 4, 4],
                ..whole
            },
            ChannelMeans {
                mean: [0.0, 200.0, 50.0],
                ..whole
            },
            ChannelMeans {
                mean: [100.0, 200.0, 1.0],
                ..whole
            },
        ] {
            assert_eq!(means.multipliers(), None);
        }
    }

    #[test]
    fn demosaic_maps_to_libraw_user_qual() {
        assert_eq!(Demosaic::default(), Demosaic::Ahd);
        assert_eq!(Demosaic::Ahd.user_qual(), 3);
        assert_eq!(Demosaic::Ppg.user_qual(), 2);
    }

    #[test]
    fn an_exposure_is_taken_only_inside_libraws_range() {
        for ev in [-2.0f32, 0.0, 1.0 / 3.0, 3.0] {
            let exposure = Exposure::from_ev(ev);
            assert_eq!(exposure.map(Exposure::ev), Some(ev), "{ev}");
        }
        for ev in [-2.01f32, 3.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(Exposure::from_ev(ev), None, "{ev}");
        }
        assert_eq!(Exposure::MIN_EV, -2.0);
        assert_eq!(Exposure::MAX_EV, 3.0);
    }

    #[test]
    fn the_exposure_ends_are_libraws_exact_shifts() {
        let darkest = Exposure::from_ev(-2.0).map(Exposure::shift);
        let brightest = Exposure::from_ev(3.0).map(Exposure::shift);
        assert!(darkest == Some(0.25), "{darkest:?}");
        assert!(brightest == Some(8.0), "{brightest:?}");
        assert!(Exposure::NONE.shift() == 1.0);
        assert_eq!(Exposure::NONE.ev(), 0.0);
    }

    #[test]
    fn the_camera_exposure_comes_only_from_a_known_source() {
        assert_eq!(
            CameraExposure::from_shim(-0.5, 1),
            Some(CameraExposure {
                ev: -0.5,
                from: CameraEv::DngBaseline
            })
        );
        assert_eq!(
            CameraExposure::from_shim(-0.7, 2),
            Some(CameraExposure {
                ev: -0.7,
                from: CameraEv::Fujifilm
            })
        );
        for from in [0, 3, -1] {
            assert_eq!(CameraExposure::from_shim(1.0, from), None, "{from}");
        }
    }

    #[test]
    fn a_cancelled_error_is_told_from_a_damaged_and_a_spent_one() {
        assert!(Error("cancelled: the render was stopped".into()).is_cancelled());
        assert!(!Error(format!("{DAMAGED} RAW data incomplete")).is_cancelled());
        assert!(!Error("spent: a render failed or was stopped".into()).is_cancelled());
    }

    #[test]
    fn the_stop_trampoline_passes_the_answer_and_a_panic_means_stop() {
        let yes: &(dyn Fn() -> bool + Sync) = &|| true;
        let no: &(dyn Fn() -> bool + Sync) = &|| false;
        let boom: &(dyn Fn() -> bool + Sync) = &|| panic!("a stop check that panics");
        let ask = |f: &&(dyn Fn() -> bool + Sync)| {
            stop_trampoline(std::ptr::from_ref(f).cast_mut().cast())
        };
        assert_eq!(ask(&yes), 1);
        assert_eq!(ask(&no), 0);
        assert_eq!(ask(&boom), 1);
    }

    #[test]
    fn levels_accept_the_endpoints_and_refuse_values_outside_them() {
        for clip_percent in [90, 100] {
            for shadow_ev in [5, 12] {
                assert!(
                    Levels {
                        clip_percent,
                        shadow_ev
                    }
                    .check()
                    .is_ok()
                );
            }
        }
        for (clip_percent, shadow_ev) in [(89, 8), (101, 8), (100, 4), (100, 13)] {
            let error = Levels {
                clip_percent,
                shadow_ev,
            }
            .check()
            .unwrap_err();
            assert_eq!(
                error.0,
                format!(
                    "levels out of range: clipping {clip_percent} %, deep shadows {shadow_ev} EV"
                )
            );
        }
    }

    #[test]
    fn stats_has_the_size_of_the_shim_struct() {
        assert_eq!(std::mem::size_of::<Stats>(), 6232);
    }

    #[test]
    fn shares_are_parts_of_the_counted_pixels() {
        let mut stats = RawStatistics {
            histogram: [[0; 256]; 3],
            pixels: [200, 400, 0],
            clipped: [50, 4, 0],
            marked: [100, 8, 0],
            shadow_pixels: 800,
            deep_shadows: 200,
        };
        assert_eq!(stats.clipped_share(0), 0.25);
        assert_eq!(stats.clipped_share(1), 0.01);
        // a channel without pixels, and a channel that does not exist
        assert_eq!(stats.clipped_share(2), 0.0);
        assert_eq!(stats.clipped_share(3), 0.0);
        assert_eq!(stats.marked_share(0), 0.5);
        assert_eq!(stats.marked_share(1), 0.02);
        assert_eq!(stats.marked_share(2), 0.0);
        assert_eq!(stats.marked_share(3), 0.0);
        assert_eq!(stats.deep_shadow_share(), 0.25);
        stats.shadow_pixels = 0;
        assert_eq!(stats.deep_shadow_share(), 0.0);
    }

    #[test]
    fn the_clipping_map_bits_are_the_four_low_bits() {
        let bits = [
            ClippingMap::CLIPPED_R,
            ClippingMap::CLIPPED_G,
            ClippingMap::CLIPPED_B,
            ClippingMap::DEEP_SHADOWS,
        ];
        assert_eq!(bits, [1, 2, 4, 8]);
        assert_eq!(ClippingMap::CLIPPED, [1, 2, 4]);
        assert_eq!(
            bits.iter().fold(0, |all, bit| all | bit),
            ClippingMap::USED_BITS
        );
    }

    #[test]
    fn a_cell_of_the_clipping_map_is_read_by_column_and_row() {
        let map = ClippingMap {
            cell: 2,
            width: 3,
            height: 2,
            data: vec![0, 1, 2, 4, 8, 9],
        };
        assert_eq!(map.at(0, 0), Some(0));
        assert_eq!(map.at(2, 0), Some(2));
        assert_eq!(map.at(0, 1), Some(4));
        assert_eq!(map.at(2, 1), Some(9));
        // outside the map
        assert_eq!(map.at(3, 0), None);
        assert_eq!(map.at(0, 2), None);
        assert_eq!(map.at(u32::MAX, u32::MAX), None);
        // a map whose data is shorter than its size gives None, not a panic
        let short = ClippingMap {
            data: vec![0, 1],
            ..map
        };
        assert_eq!(short.at(2, 1), None);
    }

    #[test]
    fn crop_copies_rows() {
        let img = Rgb8 {
            width: 3,
            height: 2,
            data: (0..18).collect(),
        };
        let c = img.crop(Rect::new(1, 1, 2, 1)).expect("crop inside image");
        assert_eq!((c.width, c.height), (2, 1));
        assert_eq!(c.data, vec![12, 13, 14, 15, 16, 17]);
    }

    #[test]
    fn crop_refuses_a_region_outside_the_image() {
        let img = Rgb8 {
            width: 3,
            height: 2,
            data: (0..18).collect(),
        };
        // one pixel past each edge
        assert!(img.crop(Rect::new(2, 0, 2, 1)).is_err());
        assert!(img.crop(Rect::new(0, 1, 1, 2)).is_err());
        // a region entirely outside
        assert!(img.crop(Rect::new(3, 0, 1, 1)).is_err());
        assert!(img.crop(Rect::new(0, 2, 1, 1)).is_err());
        assert!(img.crop(Rect::new(4, 4, 1, 1)).is_err());
        // `x + w` or `y + h` overflowing u32 is refused, not panicking or wrapping
        assert!(img.crop(Rect::new(u32::MAX, 0, 1, 1)).is_err());
        assert!(img.crop(Rect::new(0, u32::MAX, 1, 1)).is_err());
        assert!(img.crop(Rect::new(u32::MAX - 1, 0, u32::MAX, 1)).is_err());
        assert!(img.crop(Rect::new(0, u32::MAX - 1, 1, u32::MAX)).is_err());
        assert!(
            img.crop(Rect::new(u32::MAX, u32::MAX, u32::MAX, u32::MAX))
                .is_err()
        );
    }

    #[test]
    fn crop_refuses_a_data_buffer_shorter_than_the_size_says() {
        // width 3, height 2 needs 18 bytes
        let short = Rgb8 {
            width: 3,
            height: 2,
            data: (0..17).collect(),
        };
        assert!(short.crop(Rect::new(0, 0, 3, 2)).is_err());
        // even a region that would read only part of the image needs the whole buffer
        assert!(short.crop(Rect::new(0, 0, 1, 1)).is_err());
    }
}
