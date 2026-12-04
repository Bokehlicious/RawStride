//! `raw-engine-bench` – `rawler` against LibRaw (ADR 0033 Y0, T406): time, threads, peak memory
//! and the image difference, on the owner's files. A development tool, not application code;
//! `rawler` is in this tool only (the owner's decision of 2026-12-01).
//!
//! ```text
//! raw-engine-bench measure <file>... --out <folder> [--reps N] [--timeout-secs S]
//! raw-engine-bench compare <file>... --out <folder> [--timeout-secs S]
//! raw-engine-bench save    <file>    --out <folder>
//! ```
//!
//! `measure` runs every configuration of [`CONFIGS`] in a child process of its own, one child
//! per run, with one thread and with all threads. `compare` compares the full images of both
//! engines (in a child per file). `save` writes the full images and a crop as TIFF. The README
//! says what each configuration and column means.

mod compare;
mod tiff_out;

use std::ffi::OsString;
use std::io::{Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use compare::{Image8, Offset, Stats, ToeCurve};
use rawler::RawImage;
use rawler::decoders::RawDecodeParams;
use rawler::imgop::develop::{Intermediate, ProcessingStep, RawDevelop};
use rawler::imgop::sensor::bayer::ppg::PPGDemosaic;
use rawler::imgop::sensor::bayer::superpixel::Superpixel3Channel;
use rawler::imgop::sensor::xtrans::markesteijn::XTransMarkesteijnDemosaic;
use rawler::imgop::sensor::{Demosaic as _, SensorType};
use rawler::imgop::{Dim2, Point};
use rawler::pixarray::PixF32;
use rawler::rawimage::{CFAConfig, RawPhotometricInterpretation};
use rawler::rawsource::RawSource;

/// The `rawler` version the tool is built with (pinned in its `Cargo.toml`).
const RAWLER_VERSION: &str = "0.8.0";

/// The region of `libraw-region` and `rawler-region-step`: a 100 % view on a QHD screen.
const REGION_W: usize = 2560;
const REGION_H: usize = 1440;
/// The margin of `libraw-region`, as `crates/rawstride-viewcore/src/native.rs` renders a region.
const LIBRAW_REGION_MARGIN: u32 = 16;
/// The crop of `save`, at the centre of the aligned common area.
const SAVE_CROP: usize = 1024;
/// The threshold of `share_over_8`, in levels of 255.
const DIFF_THRESHOLD: f64 = 8.0;

/// `rawler::decode`'s error text when it caught a panic in a decoder.
const RAWLER_PANIC_TEXT: &str = "Caught a panic while decoding.";

/// `rawler-full`: `RawDevelop::default()`'s steps without `CropDefault`.
const FULL_STEPS: [ProcessingStep; 7] = [
    ProcessingStep::Rescale,
    ProcessingStep::Demosaic,
    ProcessingStep::FujiRotate,
    ProcessingStep::CropActiveArea,
    ProcessingStep::WhiteBalance,
    ProcessingStep::Calibrate,
    ProcessingStep::SRgb,
];
/// The steps up to the demosaic's end (the first stop point after the unpack).
const DEMOSAIC_STEPS: [ProcessingStep; 4] = [
    ProcessingStep::Rescale,
    ProcessingStep::Demosaic,
    ProcessingStep::FujiRotate,
    ProcessingStep::CropActiveArea,
];

// ---------- configurations ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Engine {
    Rawler,
    Libraw,
}

impl Engine {
    fn name(self) -> &'static str {
        match self {
            Engine::Rawler => "rawler",
            Engine::Libraw => "libraw",
        }
    }
}

/// The sensor types a configuration applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Applies {
    All,
    Bayer,
    Xtrans,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Config {
    RawlerUnpack,
    RawlerFull,
    RawlerHalfStep,
    RawlerRegionStep,
    RawlerMarkesteijn1Step,
    RawlerMarkesteijn3Step,
    LibrawFullAhd,
    LibrawFullPpg,
    LibrawHalf,
    LibrawRegion,
}

const CONFIGS: [Config; 10] = [
    Config::RawlerUnpack,
    Config::RawlerFull,
    Config::RawlerHalfStep,
    Config::RawlerRegionStep,
    Config::RawlerMarkesteijn1Step,
    Config::RawlerMarkesteijn3Step,
    Config::LibrawFullAhd,
    Config::LibrawFullPpg,
    Config::LibrawHalf,
    Config::LibrawRegion,
];

impl Config {
    fn name(self) -> &'static str {
        match self {
            Config::RawlerUnpack => "rawler-unpack",
            Config::RawlerFull => "rawler-full",
            Config::RawlerHalfStep => "rawler-half-step",
            Config::RawlerRegionStep => "rawler-region-step",
            Config::RawlerMarkesteijn1Step => "rawler-xtrans-markesteijn-step-pass1",
            Config::RawlerMarkesteijn3Step => "rawler-xtrans-markesteijn-step-pass3",
            Config::LibrawFullAhd => "libraw-full-ahd",
            Config::LibrawFullPpg => "libraw-full-ppg",
            Config::LibrawHalf => "libraw-half",
            Config::LibrawRegion => "libraw-region",
        }
    }

    fn from_name(name: &str) -> Option<Config> {
        CONFIGS.into_iter().find(|c| c.name() == name)
    }

    fn engine(self) -> Engine {
        match self {
            Config::LibrawFullAhd
            | Config::LibrawFullPpg
            | Config::LibrawHalf
            | Config::LibrawRegion => Engine::Libraw,
            _ => Engine::Rawler,
        }
    }

    fn applies(self) -> Applies {
        match self {
            Config::RawlerHalfStep | Config::RawlerRegionStep => Applies::Bayer,
            Config::RawlerMarkesteijn1Step | Config::RawlerMarkesteijn3Step => Applies::Xtrans,
            _ => Applies::All,
        }
    }

    /// Whether the row is the cost of one demosaic step only (no image, no colour step).
    fn step_only(self) -> bool {
        self.applies() != Applies::All
    }
}

/// The sensor of a file, as `rawler` reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sensor {
    Bayer,
    Xtrans,
    /// Not a one-sample RGB mosaic (for example a linear DNG or a four-colour sensor).
    Other,
    /// `rawler` could not read the file.
    Unknown,
}

impl Sensor {
    fn name(self) -> &'static str {
        match self {
            Sensor::Bayer => "bayer",
            Sensor::Xtrans => "xtrans",
            Sensor::Other => "other",
            Sensor::Unknown => "unknown",
        }
    }

    fn from_name(name: &str) -> Sensor {
        match name {
            "bayer" => Sensor::Bayer,
            "xtrans" => Sensor::Xtrans,
            "other" => Sensor::Other,
            _ => Sensor::Unknown,
        }
    }
}

fn sensor_of(raw: &RawImage) -> Sensor {
    match &raw.photometric {
        RawPhotometricInterpretation::Cfa(c) if raw.cpp == 1 && c.cfa.is_rgb() => match c.sensor {
            SensorType::Bayer => Sensor::Bayer,
            SensorType::Xtrans => Sensor::Xtrans,
        },
        _ => Sensor::Other,
    }
}

/// Why a configuration is skipped for a file of this sensor, or `None` when it applies.
fn skip_reason(c: Config, sensor: Sensor, probe_message: &str) -> Option<String> {
    let wanted = match c.applies() {
        Applies::All => return None,
        Applies::Bayer => Sensor::Bayer,
        Applies::Xtrans => Sensor::Xtrans,
    };
    if sensor == wanted {
        return None;
    }
    Some(match sensor {
        Sensor::Unknown => format!(
            "the step needs a {} sensor, and rawler could not read the sensor ({probe_message})",
            wanted.name()
        ),
        _ => format!(
            "the step needs a {} sensor; this file's is {}",
            wanted.name(),
            sensor.name()
        ),
    })
}

// ---------- results ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Ok,
    Refused,
    Panic,
    Crash,
    Timeout,
    Skipped,
}

impl Status {
    fn name(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Refused => "refused",
            Status::Panic => "panic",
            Status::Crash => "crash",
            Status::Timeout => "timeout",
            Status::Skipped => "skipped",
        }
    }

    fn from_name(name: &str) -> Option<Status> {
        [
            Status::Ok,
            Status::Refused,
            Status::Panic,
            Status::Crash,
            Status::Timeout,
            Status::Skipped,
        ]
        .into_iter()
        .find(|s| s.name() == name)
    }
}

/// A failed step in a child: its result and text.
#[derive(Debug, Clone)]
struct Fail {
    status: Status,
    message: String,
}

impl Fail {
    fn refused(message: impl Into<String>) -> Fail {
        Fail {
            status: Status::Refused,
            message: message.into(),
        }
    }

    fn skipped(message: impl Into<String>) -> Fail {
        Fail {
            status: Status::Skipped,
            message: message.into(),
        }
    }
}

/// What one run measured (`None`: not measured).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Measured {
    read_ms: Option<f64>,
    unpack_ms: Option<f64>,
    develop_ms: Option<f64>,
    wall_ms: Option<f64>,
    max_gap_ms: Option<f64>,
    stop_demosaic_ms: Option<f64>,
    stop_colour_ms: Option<f64>,
    cpu_ms: Option<f64>,
    peak_ws: Option<f64>,
    out_w: Option<f64>,
    out_h: Option<f64>,
}

impl Measured {
    /// The fields in the order of the child's result line and the CSV.
    fn fields(&self) -> [Option<f64>; 11] {
        [
            self.read_ms,
            self.unpack_ms,
            self.develop_ms,
            self.wall_ms,
            self.max_gap_ms,
            self.stop_demosaic_ms,
            self.stop_colour_ms,
            self.cpu_ms,
            self.peak_ws,
            self.out_w,
            self.out_h,
        ]
    }

    fn from_fields(f: [Option<f64>; 11]) -> Measured {
        let [
            read_ms,
            unpack_ms,
            develop_ms,
            wall_ms,
            max_gap_ms,
            stop_demosaic_ms,
            stop_colour_ms,
            cpu_ms,
            peak_ws,
            out_w,
            out_h,
        ] = f;
        Measured {
            read_ms,
            unpack_ms,
            develop_ms,
            wall_ms,
            max_gap_ms,
            stop_demosaic_ms,
            stop_colour_ms,
            cpu_ms,
            peak_ws,
            out_w,
            out_h,
        }
    }
}

#[derive(Debug, Clone)]
struct RunResult {
    measured: Measured,
    status: Status,
    message: String,
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// One line: tabs and line breaks become spaces, so the text fits in one field of a line.
fn one_line(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "a panic without a text".to_string()
    }
}

/// Runs a `rawler` call with its panics caught (`rawler` catches them only inside
/// `rawler::decode`). An error becomes `refused`, a panic `panic`; `rawler::decode`'s own
/// caught panic also counts as `panic`.
fn guarded<T>(what: &str, f: impl FnOnce() -> Result<T, String>) -> Result<T, Fail> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(e)) if e.contains(RAWLER_PANIC_TEXT) => Err(Fail {
            status: Status::Panic,
            message: format!("{what}: {e}"),
        }),
        Ok(Err(e)) => Err(Fail::refused(format!("{what}: {e}"))),
        Err(payload) => Err(Fail {
            status: Status::Panic,
            message: format!("{what}: {}", panic_text(payload.as_ref())),
        }),
    }
}

// ---------- process metrics (Windows) ----------

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;
    use std::time::Duration;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct MemCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set: usize,
        working_set: usize,
        quota_peak_paged_pool: usize,
        quota_paged_pool: usize,
        quota_peak_non_paged_pool: usize,
        quota_non_paged_pool: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn GetProcessTimes(
            p: *mut c_void,
            c: *mut FileTime,
            e: *mut FileTime,
            k: *mut FileTime,
            u: *mut FileTime,
        ) -> i32;
        fn K32GetProcessMemoryInfo(p: *mut c_void, m: *mut MemCounters, cb: u32) -> i32;
    }

    /// The CPU time of this process so far (all threads, kernel and user).
    pub fn cpu_time() -> Duration {
        let (mut c, mut e, mut k, mut u) = (
            FileTime::default(),
            FileTime::default(),
            FileTime::default(),
            FileTime::default(),
        );
        // SAFETY: a pseudo-handle and valid out-pointers.
        let ok = unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) };
        if ok == 0 {
            return Duration::ZERO;
        }
        let t = |f: FileTime| (u64::from(f.high) << 32) | u64::from(f.low);
        Duration::from_nanos(t(k).saturating_add(t(u)).saturating_mul(100))
    }

    /// The peak working set of this process in bytes, 0 if it cannot be read.
    pub fn peak_working_set() -> u64 {
        let mut m = MemCounters {
            cb: std::mem::size_of::<MemCounters>() as u32,
            ..Default::default()
        };
        // SAFETY: `m` is sized and initialised as the call requires.
        let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, m.cb) };
        if ok == 0 {
            0
        } else {
            m.peak_working_set as u64
        }
    }
}

#[cfg(not(windows))]
mod sys {
    use std::time::Duration;

    pub fn cpu_time() -> Duration {
        Duration::ZERO
    }

    pub fn peak_working_set() -> u64 {
        0
    }
}

// ---------- the child: one run ----------

/// Reads the file into memory and unpacks it with `rawler` (not memory-mapped: a map can end
/// the process when the file changes, T405 point 4). Records `read_ms` and `unpack_ms`.
fn rawler_unpack(file: &Path, m: &mut Measured) -> Result<RawImage, Fail> {
    let t = Instant::now();
    let bytes = std::fs::read(file).map_err(|e| Fail::refused(format!("read: {e}")))?;
    m.read_ms = Some(ms(t.elapsed()));
    let t = Instant::now();
    let source = RawSource::new_from_shared_vec(Arc::new(bytes));
    let raw = guarded("rawler::decode", || {
        rawler::decode(&source, &RawDecodeParams::default()).map_err(|e| e.to_string())
    })?;
    drop(source);
    m.unpack_ms = Some(ms(t.elapsed()));
    Ok(raw)
}

/// `rawler`'s development with the given steps.
fn rawler_develop(raw: &RawImage, steps: &[ProcessingStep]) -> Result<Intermediate, Fail> {
    guarded("rawler development", || {
        RawDevelop::new_with(steps)
            .develop_intermediate(raw)
            .map_err(|e| e.to_string())
    })
}

/// The development's `f32` values (0–1, sRGB curve) as 8-bit RGB: × 255, rounded, clamped.
fn to_image8(inter: Intermediate) -> Result<Image8, Fail> {
    match inter {
        Intermediate::ThreeColor(px) => {
            let to8 = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
            let data: Vec<u8> = px.data.iter().flat_map(|p| p.map(to8)).collect();
            Image8::new(px.width, px.height, data).map_err(Fail::refused)
        }
        Intermediate::Monochrome(_) => Err(Fail::refused(
            "the development gave one channel, not three (a monochrome image)",
        )),
        Intermediate::FourColor(_) => Err(Fail::refused(
            "the development gave four channels, not three",
        )),
    }
}

/// The scaled mosaic (black and white levels applied, as the development does before its
/// demosaic), its colour filter layout and the active area. Not timed.
fn rawler_mosaic(raw: RawImage) -> Result<(PixF32, CFAConfig, rawler::imgop::Rect), Fail> {
    guarded("rawler scaling", move || {
        let mut raw = raw;
        let cfa = match &raw.photometric {
            RawPhotometricInterpretation::Cfa(c) if raw.cpp == 1 => c.clone(),
            _ => return Err("not a one-sample colour mosaic".to_string()),
        };
        raw.apply_scaling().map_err(|e| e.to_string())?;
        let pixels = PixF32::new_with(raw.data.as_f32().into_owned(), raw.width, raw.height);
        let active = raw.active_area.unwrap_or(pixels.rect());
        Ok((pixels, cfa, active))
    })
}

/// The region of `REGION_W × REGION_H` at the centre of an area of `w × h` (its offset), or a
/// refusal when the area is smaller.
fn centred_region(w: usize, h: usize) -> Result<(usize, usize), Fail> {
    if w < REGION_W || h < REGION_H {
        return Err(Fail::refused(format!(
            "the image ({w} x {h}) is smaller than the region {REGION_W} x {REGION_H}"
        )));
    }
    Ok(((w - REGION_W) / 2, (h - REGION_H) / 2))
}

fn child_rawler(c: Config, file: &Path, m: &mut Measured) -> Result<(), Fail> {
    let cpu0 = sys::cpu_time();
    let t0 = Instant::now();
    let raw = rawler_unpack(file, m)?;
    match c {
        Config::RawlerUnpack => {
            m.wall_ms = Some(ms(t0.elapsed()));
            m.cpu_ms = Some(ms(sys::cpu_time().saturating_sub(cpu0)));
            m.max_gap_ms = m.read_ms.zip(m.unpack_ms).map(|(a, b)| a.max(b));
            m.out_w = Some(raw.width as f64);
            m.out_h = Some(raw.height as f64);
            Ok(())
        }
        Config::RawlerFull => {
            let t = Instant::now();
            let inter = rawler_develop(&raw, &FULL_STEPS)?;
            let rawler_ms = ms(t.elapsed());
            let image = to_image8(inter)?;
            m.develop_ms = Some(ms(t.elapsed()));
            m.wall_ms = Some(ms(t0.elapsed()));
            m.cpu_ms = Some(ms(sys::cpu_time().saturating_sub(cpu0)));
            m.out_w = Some(image.width as f64);
            m.out_h = Some(image.height as f64);
            drop(image);
            // The stop points (ADR 0033 Q-R8): the development again up to the demosaic's end;
            // the colour step is the rest of the full development. Not in the times above.
            let t = Instant::now();
            let partial = rawler_develop(&raw, &DEMOSAIC_STEPS)?;
            let demosaic = ms(t.elapsed());
            drop(partial);
            let colour = (rawler_ms - demosaic).max(0.0);
            m.stop_demosaic_ms = Some(demosaic);
            m.stop_colour_ms = Some(colour);
            m.max_gap_ms = [m.read_ms, m.unpack_ms, Some(demosaic), Some(colour)]
                .into_iter()
                .flatten()
                .reduce(f64::max);
            Ok(())
        }
        Config::RawlerHalfStep
        | Config::RawlerRegionStep
        | Config::RawlerMarkesteijn1Step
        | Config::RawlerMarkesteijn3Step => {
            let cpu_unpack = sys::cpu_time().saturating_sub(cpu0);
            let sensor = sensor_of(&raw);
            if let Some(why) = skip_reason(c, sensor, "") {
                return Err(Fail::skipped(why));
            }
            let (pixels, cfa, active) = rawler_mosaic(raw)?;
            let roi = match c {
                Config::RawlerRegionStep => {
                    let (dx, dy) = centred_region(active.width(), active.height())?;
                    rawler::imgop::Rect::new(
                        Point::new(active.x() + dx, active.y() + dy),
                        Dim2::new(REGION_W, REGION_H),
                    )
                }
                _ => active,
            };
            let cpu1 = sys::cpu_time();
            let t = Instant::now();
            let out = guarded("rawler demosaic step", || {
                let rgb = match c {
                    Config::RawlerHalfStep => {
                        Superpixel3Channel::new().demosaic(&pixels, &cfa.cfa, &cfa.colors, roi)
                    }
                    Config::RawlerRegionStep => {
                        PPGDemosaic::new().demosaic(&pixels, &cfa.cfa, &cfa.colors, roi)
                    }
                    Config::RawlerMarkesteijn1Step => XTransMarkesteijnDemosaic::new_pass_1()
                        .demosaic(&pixels, &cfa.cfa, &cfa.colors, roi),
                    _ => XTransMarkesteijnDemosaic::new_pass_3().demosaic(
                        &pixels,
                        &cfa.cfa,
                        &cfa.colors,
                        roi,
                    ),
                };
                Ok((rgb.width, rgb.height))
            })?;
            let step = ms(t.elapsed());
            let cpu_step = sys::cpu_time().saturating_sub(cpu1);
            m.develop_ms = Some(step);
            // The timed spans only: the scaling before the step is not part of its cost.
            m.wall_ms = [m.read_ms, m.unpack_ms, Some(step)]
                .into_iter()
                .flatten()
                .reduce(|a, b| a + b);
            m.cpu_ms = Some(ms(cpu_unpack + cpu_step));
            m.out_w = Some(out.0 as f64);
            m.out_h = Some(out.1 as f64);
            Ok(())
        }
        _ => Err(Fail::refused("not a rawler configuration")),
    }
}

fn child_libraw(c: Config, file: &Path, m: &mut Measured) -> Result<(), Fail> {
    let cpu0 = sys::cpu_time();
    let t0 = Instant::now();
    let mut s = rawstride_libraw::Session::open(file).map_err(|e| Fail::refused(e.to_string()))?;
    m.unpack_ms = Some(ms(t0.elapsed()));
    let t = Instant::now();
    let image = match c {
        Config::LibrawFullAhd => s.render_full_with(rawstride_libraw::Demosaic::Ahd),
        Config::LibrawFullPpg => s.render_full_with(rawstride_libraw::Demosaic::Ppg),
        Config::LibrawHalf => s.render_half(),
        Config::LibrawRegion => {
            let (w, h) = (s.width() as usize, s.height() as usize);
            let (x, y) = centred_region(w, h)?;
            let to_u32 = |v: usize| u32::try_from(v).map_err(|_| Fail::refused("region too large"));
            let r = rawstride_libraw::Rect::new(
                to_u32(x)?,
                to_u32(y)?,
                to_u32(REGION_W)?,
                to_u32(REGION_H)?,
            );
            s.render_region_with(r, LIBRAW_REGION_MARGIN, rawstride_libraw::Demosaic::Ppg)
        }
        _ => return Err(Fail::refused("not a LibRaw configuration")),
    }
    .map_err(|e| Fail::refused(e.to_string()))?;
    m.develop_ms = Some(ms(t.elapsed()));
    m.wall_ms = Some(ms(t0.elapsed()));
    m.cpu_ms = Some(ms(sys::cpu_time().saturating_sub(cpu0)));
    m.out_w = Some(f64::from(image.width));
    m.out_h = Some(f64::from(image.height));
    Ok(())
}

/// `--child-run <config> <file>`: one run, one result line.
fn child_run(config: &str, file: &Path) -> Result<(), String> {
    let c = Config::from_name(config).ok_or_else(|| format!("unknown configuration {config}"))?;
    let mut m = Measured::default();
    let outcome = match c.engine() {
        Engine::Rawler => child_rawler(c, file, &mut m),
        Engine::Libraw => child_libraw(c, file, &mut m),
    };
    m.peak_ws = Some(sys::peak_working_set() as f64);
    let (status, message) = match outcome {
        Ok(()) => (Status::Ok, String::new()),
        Err(f) => (f.status, f.message),
    };
    let mut line = format!("RESULT\t{}", status.name());
    for v in m.fields() {
        line.push('\t');
        line.push_str(&v.map(|v| format!("{v:.3}")).unwrap_or_default());
    }
    line.push('\t');
    line.push_str(&one_line(&message));
    println!("{line}");
    Ok(())
}

/// `--child-probe <file>`: the sensor as `rawler` reads it.
fn child_probe(file: &Path) -> Result<(), String> {
    let mut m = Measured::default();
    let (sensor, message) = match rawler_unpack(file, &mut m) {
        Ok(raw) => (sensor_of(&raw), String::new()),
        Err(f) => (
            Sensor::Unknown,
            format!("{}: {}", f.status.name(), f.message),
        ),
    };
    println!("PROBE\t{}\t{}", sensor.name(), one_line(&message));
    Ok(())
}

fn parse_result(stdout: &str) -> Option<RunResult> {
    let line = stdout.lines().find(|l| l.starts_with("RESULT\t"))?;
    let mut parts = line.split('\t').skip(1);
    let status = Status::from_name(parts.next()?)?;
    let mut fields = [None; 11];
    for f in &mut fields {
        let v = parts.next()?;
        *f = if v.is_empty() { None } else { v.parse().ok() };
    }
    let message = parts.next().unwrap_or_default().to_string();
    Some(RunResult {
        measured: Measured::from_fields(fields),
        status,
        message,
    })
}

// ---------- the parent: child processes with a timeout ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Threads {
    One,
    All,
}

impl Threads {
    fn count(self) -> usize {
        match self {
            Threads::One => 1,
            Threads::All => std::thread::available_parallelism().map_or(1, |n| n.get()),
        }
    }
}

enum ChildEnd {
    Exited {
        code: Option<i32>,
        stdout: String,
        stderr: String,
    },
    TimedOut {
        stderr: String,
    },
}

fn read_pipe(pipe: Option<impl Read + Send + 'static>) -> Option<std::thread::JoinHandle<Vec<u8>>> {
    pipe.map(|mut p| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            // A read error leaves what was read; the result line decides.
            let _ = p.read_to_end(&mut buf);
            buf
        })
    })
}

fn joined(h: Option<std::thread::JoinHandle<Vec<u8>>>) -> String {
    h.and_then(|h| h.join().ok())
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

/// Starts this program as a child with `args`, with one thread (`RAYON_NUM_THREADS=1` and
/// `OMP_NUM_THREADS=1`) or all (both removed). Its output is read on threads of their own so
/// it never blocks on a full pipe; it is killed after `timeout`.
fn run_child(args: &[OsString], threads: Threads, timeout: Duration) -> Result<ChildEnd, String> {
    let exe = std::env::current_exe().map_err(|e| format!("the tool's own path: {e}"))?;
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    match threads {
        Threads::One => cmd
            .env("RAYON_NUM_THREADS", "1")
            .env("OMP_NUM_THREADS", "1"),
        Threads::All => cmd
            .env_remove("RAYON_NUM_THREADS")
            .env_remove("OMP_NUM_THREADS"),
    };
    let mut child = cmd.spawn().map_err(|e| format!("starting a child: {e}"))?;
    let out = read_pipe(child.stdout.take());
    let err = read_pipe(child.stderr.take());
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if start.elapsed() >= timeout => {
                // The child may have ended meanwhile; either way it is gone after `wait`.
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("waiting for a child: {e}"));
            }
        }
    };
    let stdout = joined(out);
    let stderr = joined(err);
    Ok(match status {
        Some(s) => ChildEnd::Exited {
            code: s.code(),
            stdout,
            stderr,
        },
        None => ChildEnd::TimedOut { stderr },
    })
}

fn last_line(s: &str) -> String {
    one_line(s.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(""))
}

fn crash_text(code: Option<i32>, stderr: &str) -> String {
    let code = match code {
        Some(c) => format!("exit code {c} ({:#010x})", c as u32),
        None => "no exit code".to_string(),
    };
    let tail = last_line(stderr);
    if tail.is_empty() {
        format!("the child ended without a result: {code}")
    } else {
        format!("the child ended without a result: {code}; {tail}")
    }
}

fn measure_once(
    c: Config,
    file: &Path,
    threads: Threads,
    timeout: Duration,
) -> Result<RunResult, String> {
    let args = [
        OsString::from("--child-run"),
        OsString::from(c.name()),
        file.as_os_str().to_os_string(),
    ];
    Ok(match run_child(&args, threads, timeout)? {
        ChildEnd::Exited {
            code: Some(0),
            stdout,
            stderr,
        } => parse_result(&stdout).unwrap_or_else(|| RunResult {
            measured: Measured::default(),
            status: Status::Crash,
            message: crash_text(Some(0), &stderr),
        }),
        ChildEnd::Exited { code, stderr, .. } => RunResult {
            measured: Measured::default(),
            status: Status::Crash,
            message: crash_text(code, &stderr),
        },
        ChildEnd::TimedOut { stderr } => RunResult {
            measured: Measured::default(),
            status: Status::Timeout,
            message: timeout_text(timeout, &stderr),
        },
    })
}

fn timeout_text(timeout: Duration, stderr: &str) -> String {
    let tail = last_line(stderr);
    let text = format!(
        "no result after {} s; the child was stopped",
        timeout.as_secs()
    );
    if tail.is_empty() {
        text
    } else {
        format!("{text}; {tail}")
    }
}

fn probe(file: &Path, timeout: Duration) -> Result<(Sensor, String), String> {
    let args = [
        OsString::from("--child-probe"),
        file.as_os_str().to_os_string(),
    ];
    Ok(match run_child(&args, Threads::All, timeout)? {
        ChildEnd::Exited {
            code: Some(0),
            stdout,
            stderr,
        } => match stdout.lines().find(|l| l.starts_with("PROBE\t")) {
            Some(line) => {
                let mut p = line.split('\t').skip(1);
                let sensor = Sensor::from_name(p.next().unwrap_or_default());
                (sensor, p.next().unwrap_or_default().to_string())
            }
            None => (
                Sensor::Unknown,
                format!("crash: {}", crash_text(Some(0), &stderr)),
            ),
        },
        ChildEnd::Exited { code, stderr, .. } => (
            Sensor::Unknown,
            format!("crash: {}", crash_text(code, &stderr)),
        ),
        ChildEnd::TimedOut { stderr } => (
            Sensor::Unknown,
            format!("timeout: {}", timeout_text(timeout, &stderr)),
        ),
    })
}

// ---------- CSV ----------

/// A CSV field: quoted when it holds a comma, a quote or a line break.
fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn num(v: Option<f64>, decimals: usize) -> String {
    match v {
        Some(v) if v.is_finite() => format!("{v:.decimals$}"),
        _ => String::new(),
    }
}

const RUN_COLUMNS: &str = "file,engine,config,step_only,threads,run,read_ms,unpack_ms,develop_ms,wall_ms,max_gap_ms,stop_demosaic_ms,stop_colour_ms,cpu_ms,cpu_wall_ratio,peak_ws_mb,out_w,out_h,result,message";

fn mb(bytes: Option<f64>) -> Option<f64> {
    bytes.map(|b| b / (1024.0 * 1024.0))
}

/// One row of `runs.csv` or `summary.csv`.
fn run_row(
    file: &str,
    c: Config,
    threads: &str,
    run: &str,
    m: &Measured,
    result: &str,
    message: &str,
) -> String {
    let ratio = m
        .cpu_ms
        .zip(m.wall_ms)
        .and_then(|(c, w)| (w > 0.0).then(|| c / w));
    [
        csv_field(file),
        c.engine().name().to_string(),
        c.name().to_string(),
        if c.step_only() { "yes" } else { "no" }.to_string(),
        threads.to_string(),
        run.to_string(),
        num(m.read_ms, 1),
        num(m.unpack_ms, 1),
        num(m.develop_ms, 1),
        num(m.wall_ms, 1),
        num(m.max_gap_ms, 1),
        num(m.stop_demosaic_ms, 1),
        num(m.stop_colour_ms, 1),
        num(m.cpu_ms, 1),
        num(ratio, 2),
        num(mb(m.peak_ws), 1),
        num(m.out_w, 0),
        num(m.out_h, 0),
        result.to_string(),
        csv_field(message),
    ]
    .join(",")
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    v.retain(|x| x.is_finite());
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n == 0 {
        return None;
    }
    let m = n / 2;
    if n % 2 == 1 {
        v.get(m).copied()
    } else {
        Some((v.get(m - 1)? + v.get(m)?) / 2.0)
    }
}

/// The medians of the `ok` runs, and the summary's result and text.
fn summarise(results: &[RunResult]) -> (Measured, String, String) {
    let ok: Vec<&RunResult> = results.iter().filter(|r| r.status == Status::Ok).collect();
    let mut fields = [None; 11];
    for (i, f) in fields.iter_mut().enumerate() {
        *f = median(
            ok.iter()
                .filter_map(|r| r.measured.fields().get(i).copied().flatten())
                .collect(),
        );
    }
    let first = results.first().map(|r| r.status);
    let same = results.iter().all(|r| Some(r.status) == first);
    let result = match first {
        Some(s) if same => s.name().to_string(),
        _ => "mixed".to_string(),
    };
    let mut counts: Vec<(Status, usize)> = Vec::new();
    for r in results {
        match counts.iter_mut().find(|(s, _)| *s == r.status) {
            Some((_, n)) => *n += 1,
            None => counts.push((r.status, 1)),
        }
    }
    let mut message = counts
        .iter()
        .map(|(s, n)| format!("{} {n}/{}", s.name(), results.len()))
        .collect::<Vec<_>>()
        .join(", ");
    if let Some(r) = results.iter().find(|r| r.status != Status::Ok) {
        message.push_str("; ");
        message.push_str(&r.message);
    }
    (Measured::from_fields(fields), result, message)
}

// ---------- measure ----------

struct Csv {
    path: PathBuf,
    w: std::io::BufWriter<std::fs::File>,
}

impl Csv {
    fn create(path: PathBuf, header: &str) -> Result<Csv, String> {
        let f = std::fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut csv = Csv {
            path,
            w: std::io::BufWriter::new(f),
        };
        csv.line(header)?;
        Ok(csv)
    }

    /// Writes one line and flushes it, so a long run that is stopped keeps its rows.
    fn line(&mut self, line: &str) -> Result<(), String> {
        writeln!(self.w, "{line}")
            .and_then(|()| self.w.flush())
            .map_err(|e| format!("{}: {e}", self.path.display()))
    }
}

fn file_name(f: &Path) -> String {
    f.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| f.display().to_string())
}

fn parent_measure(
    files: &[PathBuf],
    reps: usize,
    timeout: Duration,
    out: &Path,
) -> Result<(), String> {
    let mut runs = Csv::create(out.join("runs.csv"), RUN_COLUMNS)?;
    let mut summary = Csv::create(out.join("summary.csv"), RUN_COLUMNS)?;
    println!(
        "\n{:<16} {:<38} {:>3} {:>8} {:>8} {:>9} {:>9} {:>8} {:>6} {:>8}  result",
        "file", "config", "thr", "read", "unpack", "develop", "wall", "max gap", "cpu/w", "peak WS"
    );
    for f in files {
        let name = file_name(f);
        // Warm the file cache: every run then reads from memory, not from the disk.
        if let Err(e) = std::fs::read(f) {
            let text = format!("cannot read the file: {e}");
            for c in CONFIGS {
                let row = run_row(&name, c, "", "", &Measured::default(), "refused", &text);
                runs.line(&row)?;
                summary.line(&row)?;
            }
            println!("{name:<16} {text}");
            continue;
        }
        let (sensor, probe_text) = probe(f, timeout)?;
        for c in CONFIGS {
            if let Some(why) = skip_reason(c, sensor, &probe_text) {
                let row = run_row(&name, c, "", "", &Measured::default(), "skipped", &why);
                runs.line(&row)?;
                summary.line(&row)?;
                println!("{name:<16} {:<38} skipped", c.name());
                continue;
            }
            for threads in [Threads::One, Threads::All] {
                let n = threads.count().to_string();
                let mut results = Vec::with_capacity(reps);
                for run in 0..reps {
                    let r = measure_once(c, f, threads, timeout)?;
                    runs.line(&run_row(
                        &name,
                        c,
                        &n,
                        &run.to_string(),
                        &r.measured,
                        r.status.name(),
                        &r.message,
                    ))?;
                    results.push(r);
                }
                let (m, result, message) = summarise(&results);
                summary.line(&run_row(&name, c, &n, "median", &m, &result, &message))?;
                let ratio = m
                    .cpu_ms
                    .zip(m.wall_ms)
                    .and_then(|(c, w)| (w > 0.0).then(|| c / w));
                let cell = |v: Option<f64>| num(v, 1);
                println!(
                    "{name:<16} {:<38} {n:>3} {:>8} {:>8} {:>9} {:>9} {:>8} {:>6} {:>8}  {result}",
                    c.name(),
                    cell(m.read_ms),
                    cell(m.unpack_ms),
                    cell(m.develop_ms),
                    cell(m.wall_ms),
                    cell(m.max_gap_ms),
                    num(ratio, 2),
                    num(mb(m.peak_ws), 0),
                );
                if result != "ok" {
                    println!("{:<16} {}", "", one_line(&message));
                }
            }
        }
    }
    Ok(())
}

// ---------- compare ----------

const COMPARE_COLUMNS: &str = "file,pair,mode,dx,dy,offset_at_edge,a_w,a_h,b_w,b_h,common_w,common_h,mean_abs_r,mean_abs_g,mean_abs_b,max_abs_r,max_abs_g,max_abs_b,share_over_8,psnr_db,mean_ratio_r,mean_ratio_g,mean_ratio_b,rawler_crop,rawler_active_area,rawler_black,rawler_white,rawler_wb,rawler_wb_norm,libraw_wb,libraw_wb_norm,libraw_levels,libraw_crop,result,message";

/// The number of columns of [`COMPARE_COLUMNS`].
fn compare_width() -> usize {
    COMPARE_COLUMNS.split(',').count()
}

/// What `compare` reports about the two engines' own values, the same on every row of a file.
#[derive(Debug, Clone, Default)]
struct EngineValues {
    rawler_crop: String,
    rawler_active_area: String,
    rawler_black: String,
    rawler_white: String,
    rawler_wb: String,
    rawler_wb_norm: String,
    libraw_wb: String,
    libraw_wb_norm: String,
}

fn join_values(v: impl IntoIterator<Item = f64>, decimals: usize) -> String {
    v.into_iter()
        .map(|x| {
            if x.is_finite() {
                num(Some(x), decimals)
            } else {
                "NaN".to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// At most `max` values, then the count of the rest.
fn join_capped(v: &[f64], max: usize, decimals: usize) -> String {
    let mut s = join_values(v.iter().copied().take(max), decimals);
    if v.len() > max {
        s.push_str(&format!(" (+{} more)", v.len() - max));
    }
    s
}

/// R, G, B normalised to green = 1 (the first three values; green is the second).
fn normalised(v: &[f64]) -> String {
    match v {
        [r, g, b, ..] if *g > 0.0 && g.is_finite() => join_values([r / g, 1.0, b / g], 4),
        _ => String::new(),
    }
}

fn rect_text(r: Option<rawler::imgop::Rect>) -> String {
    match r {
        Some(r) => format!("x {} y {} w {} h {}", r.x(), r.y(), r.width(), r.height()),
        None => "none".to_string(),
    }
}

fn rawler_values(raw: &RawImage, v: &mut EngineValues) {
    v.rawler_crop = rect_text(raw.crop_area);
    v.rawler_active_area = rect_text(raw.active_area);
    let black: Vec<f64> = raw.blacklevel.as_vec().into_iter().map(f64::from).collect();
    v.rawler_black = join_capped(&black, 8, 1);
    let white: Vec<f64> = raw.whitelevel.0.iter().map(|&w| f64::from(w)).collect();
    v.rawler_white = join_capped(&white, 8, 0);
    let wb: Vec<f64> = raw.wb_coeffs.iter().map(|&w| f64::from(w)).collect();
    v.rawler_wb = join_values(wb.iter().copied(), 4);
    v.rawler_wb_norm = normalised(&wb);
}

/// The fields of one comparison (from `dx` to `mean_ratio_b`).
fn stats_fields(
    a: &Image8,
    b: &Image8,
    offset: Offset,
    ov: compare::Overlap,
    s: &Stats,
) -> Vec<String> {
    let mut f = vec![
        offset.dx.to_string(),
        offset.dy.to_string(),
        if offset.at_edge() { "yes" } else { "no" }.to_string(),
        a.width.to_string(),
        a.height.to_string(),
        b.width.to_string(),
        b.height.to_string(),
        ov.w.to_string(),
        ov.h.to_string(),
    ];
    f.extend(s.mean_abs.iter().map(|&v| num(Some(v), 3)));
    f.extend(s.max_abs.iter().map(|&v| num(Some(v), 3)));
    f.push(num(Some(s.share_over * 100.0), 4));
    f.push(num(Some(s.psnr_db), 2));
    f.extend(s.mean_ratio.iter().map(|&v| num(Some(v), 4)));
    f
}

/// A row of `compare.csv`: the file, pair and mode, the comparison's fields (or empty ones),
/// the engines' values, the result and the text.
fn compare_row(
    file: &str,
    pair: &str,
    mode: &str,
    stats: Option<Vec<String>>,
    v: &EngineValues,
    result: &str,
    message: &str,
) -> String {
    let mut f = vec![csv_field(file), pair.to_string(), mode.to_string()];
    let stats_len = compare_width() - 3 - 10 - 2;
    let stats = stats.unwrap_or_default();
    f.extend(
        stats
            .into_iter()
            .chain(std::iter::repeat(String::new()))
            .take(stats_len),
    );
    for s in [
        &v.rawler_crop,
        &v.rawler_active_area,
        &v.rawler_black,
        &v.rawler_white,
        &v.rawler_wb,
        &v.rawler_wb_norm,
        &v.libraw_wb,
        &v.libraw_wb_norm,
    ] {
        f.push(csv_field(s));
    }
    f.push("n/a".to_string());
    f.push("n/a".to_string());
    f.push(result.to_string());
    f.push(csv_field(message));
    f.join(",")
}

/// One side of a pair: its image, or why there is none.
type Side = Result<Image8, Fail>;

/// The images of `compare` and `save`: `rawler-full`, `libraw-full-ahd` and (if asked)
/// `libraw-full-ppg`, and the engines' values.
fn compare_images(file: &Path, with_ppg: bool) -> (Side, Side, Side, EngineValues) {
    let mut values = EngineValues::default();
    let mut m = Measured::default();
    let rawler = rawler_unpack(file, &mut m).and_then(|raw| {
        rawler_values(&raw, &mut values);
        let inter = rawler_develop(&raw, &FULL_STEPS)?;
        drop(raw);
        to_image8(inter)
    });
    let (ahd, ppg) = match rawstride_libraw::Session::open(file) {
        Ok(mut s) => {
            let d = s.white_balance_diagnostics();
            let wb: Vec<f64> = d.cam_mul.iter().map(|&w| f64::from(w)).collect();
            values.libraw_wb = join_values(wb.iter().copied(), 4);
            values.libraw_wb_norm = normalised(&wb);
            let mut render = |d: rawstride_libraw::Demosaic| -> Side {
                let img = s
                    .render_full_with(d)
                    .map_err(|e| Fail::refused(e.to_string()))?;
                Image8::new(img.width as usize, img.height as usize, img.data)
                    .map_err(Fail::refused)
            };
            let ahd = render(rawstride_libraw::Demosaic::Ahd);
            let ppg = if with_ppg {
                render(rawstride_libraw::Demosaic::Ppg)
            } else {
                Err(Fail::skipped("not asked for"))
            };
            (ahd, ppg)
        }
        Err(e) => {
            let f = Fail::refused(e.to_string());
            (Err(f.clone()), Err(f))
        }
    };
    (rawler, ahd, ppg, values)
}

/// `--child-compare <file>`: prints the rows of `compare.csv` for one file, each after `CMP `.
fn child_compare(file: &Path) -> Result<(), String> {
    let name = file_name(file);
    let (rawler, ahd, ppg, values) = compare_images(file, true);
    let srgb = compare::linear_lut(compare::srgb_decode);
    let curve = ToeCurve::libraw_default().ok_or("LibRaw's output curve has no solution")?;
    let libraw_curve = compare::linear_lut(|v| curve.decode(v));
    let identity = compare::identity_lut();
    let pairs: [(&str, &Side, &Side, &[f64; 256]); 3] = [
        ("rawler-full/libraw-full-ahd", &rawler, &ahd, &srgb),
        ("rawler-full/libraw-full-ppg", &rawler, &ppg, &srgb),
        ("libraw-full-ppg/libraw-full-ahd", &ppg, &ahd, &libraw_curve),
    ];
    for (pair, a, b, lut_a) in pairs {
        let (a, b) = match (a, b) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(f), _) | (_, Err(f)) => {
                println!(
                    "CMP {}",
                    compare_row(&name, pair, "", None, &values, f.status.name(), &f.message)
                );
                continue;
            }
        };
        let Some(offset) = compare::find_offset(a, b) else {
            println!(
                "CMP {}",
                compare_row(
                    &name,
                    pair,
                    "",
                    None,
                    &values,
                    "refused",
                    "the images do not overlap"
                )
            );
            continue;
        };
        let Some(ov) = compare::overlap(a, b, offset) else {
            continue;
        };
        for (mode, la, lb) in [
            ("8bit", &identity, &identity),
            ("linear", lut_a, &libraw_curve),
        ] {
            let row = match compare::compare(a, b, ov, la, lb, DIFF_THRESHOLD) {
                Some(s) => compare_row(
                    &name,
                    pair,
                    mode,
                    Some(stats_fields(a, b, offset, ov, &s)),
                    &values,
                    "ok",
                    "",
                ),
                None => compare_row(
                    &name,
                    pair,
                    mode,
                    None,
                    &values,
                    "refused",
                    "no common area",
                ),
            };
            println!("CMP {row}");
        }
    }
    Ok(())
}

fn parent_compare(files: &[PathBuf], timeout: Duration, out: &Path) -> Result<(), String> {
    let mut csv = Csv::create(out.join("compare.csv"), COMPARE_COLUMNS)?;
    let empty = EngineValues::default();
    for f in files {
        let name = file_name(f);
        let args = [
            OsString::from("--child-compare"),
            f.as_os_str().to_os_string(),
        ];
        let failed = match run_child(&args, Threads::All, timeout)? {
            ChildEnd::Exited {
                code: Some(0),
                stdout,
                stderr,
            } => {
                let rows: Vec<&str> = stdout
                    .lines()
                    .filter_map(|l| l.strip_prefix("CMP "))
                    .collect();
                for row in &rows {
                    csv.line(row)?;
                }
                println!("{name}: {} comparison rows", rows.len());
                rows.is_empty()
                    .then(|| ("crash", crash_text(Some(0), &stderr)))
            }
            ChildEnd::Exited { code, stderr, .. } => Some(("crash", crash_text(code, &stderr))),
            ChildEnd::TimedOut { stderr } => Some(("timeout", timeout_text(timeout, &stderr))),
        };
        if let Some((result, text)) = failed {
            csv.line(&compare_row(&name, "", "", None, &empty, result, &text))?;
            println!("{name}: {result}: {text}");
        }
    }
    Ok(())
}

// ---------- save ----------

fn parent_save(file: &Path, out: &Path) -> Result<(), String> {
    let stem = file
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".to_string());
    let (rawler, ahd, _, _) = compare_images(file, false);
    let side =
        |s: Side, what: &str| s.map_err(|f| format!("{what}: {}: {}", f.status.name(), f.message));
    let a = side(rawler, "rawler-full")?;
    let b = side(ahd, "libraw-full-ahd")?;
    let save = |img: &Image8, suffix: &str| -> Result<(), String> {
        let path = out.join(format!("{stem}-{suffix}.tif"));
        let w = u32::try_from(img.width).map_err(|_| "image too wide")?;
        let h = u32::try_from(img.height).map_err(|_| "image too tall")?;
        tiff_out::save_rgb8(&path, w, h, &img.data)?;
        println!("{}", path.display());
        Ok(())
    };
    save(&a, "rawler-full")?;
    save(&b, "libraw-full-ahd")?;
    let offset = compare::find_offset(&a, &b).ok_or("the images do not overlap")?;
    let ov = compare::overlap(&a, &b, offset).ok_or("the images do not overlap")?;
    let (cw, ch) = (SAVE_CROP.min(ov.w), SAVE_CROP.min(ov.h));
    let (cx, cy) = ((ov.w - cw) / 2, (ov.h - ch) / 2);
    let crop_a = a
        .crop(ov.ax + cx, ov.ay + cy, cw, ch)
        .ok_or("the crop lies outside rawler's image")?;
    let crop_b = b
        .crop(ov.bx + cx, ov.by + cy, cw, ch)
        .ok_or("the crop lies outside LibRaw's image")?;
    save(&crop_a, &format!("rawler-full-crop{cw}x{ch}"))?;
    save(&crop_b, &format!("libraw-full-ahd-crop{cw}x{ch}"))?;
    println!(
        "offset dx {} dy {}{}; the crop starts at ({}, {}) in rawler's image and ({}, {}) in LibRaw's",
        offset.dx,
        offset.dy,
        if offset.at_edge() {
            " (at the edge of the search)"
        } else {
            ""
        },
        ov.ax + cx,
        ov.ay + cy,
        ov.bx + cx,
        ov.by + cy
    );
    Ok(())
}

// ---------- arguments ----------

const USAGE: &str = "usage: raw-engine-bench measure|compare|save <file>... --out <folder> [--reps N] [--timeout-secs S]";

#[derive(Debug)]
struct Args {
    mode: String,
    files: Vec<PathBuf>,
    out: PathBuf,
    reps: usize,
    timeout: Duration,
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut it = args.iter();
    let mode = it.next().ok_or(USAGE)?.clone();
    let (mut files, mut out, mut reps, mut timeout_secs) = (Vec::new(), None, 3usize, 120u64);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--reps" => {
                reps = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|&n| n > 0)
                    .ok_or("--reps needs a number above 0")?
            }
            "--timeout-secs" => {
                timeout_secs = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|&n| n > 0)
                    .ok_or("--timeout-secs needs a number above 0")?
            }
            "--out" => out = Some(PathBuf::from(it.next().ok_or("--out needs a folder")?)),
            f => files.push(PathBuf::from(f)),
        }
    }
    if files.is_empty() {
        return Err(USAGE.to_string());
    }
    Ok(Args {
        mode,
        files,
        out: out.ok_or("--out <folder> is needed")?,
        reps,
        timeout: Duration::from_secs(timeout_secs),
    })
}

/// Creates the output folder and refuses one inside a git repository (the results and images
/// are never written into the repository).
fn output_folder(dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let full = dir
        .canonicalize()
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    if let Some(repo) = full.ancestors().find(|a| a.join(".git").exists()) {
        return Err(format!(
            "the output folder {} is inside the git repository {}; choose a folder outside it",
            dir.display(),
            repo.display()
        ));
    }
    // The folder as given: Windows' canonical form starts with `\\?\`, which reads badly.
    Ok(dir.to_path_buf())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).ok_or_else(|| USAGE.to_string());
    match args.first().map(String::as_str) {
        Some("--child-run") => return child_run(arg(1)?, Path::new(arg(2)?)),
        Some("--child-probe") => return child_probe(Path::new(arg(1)?)),
        Some("--child-compare") => return child_compare(Path::new(arg(1)?)),
        _ => {}
    }
    let a = parse_args(&args)?;
    let out = output_folder(&a.out)?;
    let cpus = Threads::All.count();
    let info = format!(
        "raw-engine-bench {} (ADR 0033 Y0)\nrawler {RAWLER_VERSION} (no features), LibRaw {} through rawstride-libraw\nlogical CPUs {cpus}\nmode {}, reps {}, timeout {} s\nfiles:\n{}\n",
        env!("CARGO_PKG_VERSION"),
        rawstride_libraw::version(),
        a.mode,
        a.reps,
        a.timeout.as_secs(),
        a.files
            .iter()
            .map(|f| format!("  {}", f.display()))
            .collect::<Vec<_>>()
            .join("\n")
    );
    print!("{info}");
    let started = Instant::now();
    match a.mode.as_str() {
        "measure" => {
            std::fs::write(out.join("measure-info.txt"), &info).map_err(|e| e.to_string())?;
            parent_measure(&a.files, a.reps, a.timeout, &out)?
        }
        "compare" => {
            std::fs::write(out.join("compare-info.txt"), &info).map_err(|e| e.to_string())?;
            parent_compare(&a.files, a.timeout, &out)?
        }
        "save" => match a.files.as_slice() {
            [file] => parent_save(file, &out)?,
            _ => return Err("save takes one file".to_string()),
        },
        _ => return Err(USAGE.to_string()),
    }
    println!(
        "\nresults in {} ({:.0} s)",
        out.display(),
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_csv_row_has_the_header_s_columns() {
        let a = Image8::new(4, 3, vec![10; 36]).expect("a");
        let offset = Offset { dx: 0, dy: 0 };
        let ov = compare::overlap(&a, &a, offset).expect("overlap");
        let lut = compare::identity_lut();
        let s = compare::compare(&a, &a, ov, &lut, &lut, DIFF_THRESHOLD).expect("stats");
        let v = EngineValues::default();
        let full = compare_row(
            "x.ARW",
            "p",
            "8bit",
            Some(stats_fields(&a, &a, offset, ov, &s)),
            &v,
            "ok",
            "",
        );
        let empty = compare_row("x,y.ARW", "", "", None, &v, "crash", "a, \"quoted\" text");
        // Count the fields of a CSV line, respecting quotes.
        let fields = |line: &str| {
            let (mut n, mut quoted) = (1, false);
            for ch in line.chars() {
                match ch {
                    '"' => quoted = !quoted,
                    ',' if !quoted => n += 1,
                    _ => {}
                }
            }
            n
        };
        assert_eq!(fields(&full), compare_width());
        assert_eq!(fields(&empty), compare_width());
        let row = run_row(
            "f.RAF",
            Config::RawlerFull,
            "1",
            "0",
            &Measured::default(),
            "ok",
            "x, y",
        );
        assert_eq!(fields(&row), RUN_COLUMNS.split(',').count());
    }

    #[test]
    fn a_result_line_is_read_back_as_written() {
        let line =
            "RESULT\tpanic\t1.500\t\t3.000\t4.000\t\t\t\t8.000\t9.000\t10.000\t11.000\ta text";
        let r = parse_result(&format!("noise\n{line}\n")).expect("result");
        assert_eq!(r.status, Status::Panic);
        assert_eq!(r.measured.read_ms, Some(1.5));
        assert_eq!(r.measured.unpack_ms, None);
        assert_eq!(r.measured.out_h, Some(11.0));
        assert_eq!(r.message, "a text");
        assert!(parse_result("RESULT\tok\t1").is_none());
    }

    #[test]
    fn a_step_applies_only_to_its_sensor() {
        assert!(skip_reason(Config::RawlerFull, Sensor::Xtrans, "").is_none());
        assert!(skip_reason(Config::RawlerHalfStep, Sensor::Bayer, "").is_none());
        assert!(skip_reason(Config::RawlerHalfStep, Sensor::Xtrans, "").is_some());
        assert!(skip_reason(Config::RawlerMarkesteijn3Step, Sensor::Bayer, "").is_some());
        assert!(skip_reason(Config::RawlerMarkesteijn1Step, Sensor::Xtrans, "").is_none());
        assert!(skip_reason(Config::RawlerRegionStep, Sensor::Unknown, "x").is_some());
        assert!(centred_region(2559, 2000).is_err());
        assert_eq!(centred_region(2600, 1500).ok(), Some((20, 30)));
    }
}
