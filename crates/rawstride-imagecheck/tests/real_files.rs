//! The real image check on camera files in `PW_TESTDATA`, copied to temporary folders.
//! All tests are ignored by default. Run them with
//! `$env:PW_TESTDATA = "<folder>"; cargo test --workspace -- --ignored`.
//!
//! The write test needs ExifTool (`exiftool` on PATH, or `PW_EXIFTOOL_PL=/path/to/exiftool` run
//! through `perl`) and fails with an explanation when it is missing (docs/TESTING.md §4.5). The
//! safe write uses Windows file operations (`ReplaceFileW`), so the file is built on Windows only.
//! The time of each `check_copy` (and `check_copy_with`) is printed (`-- --nocapture`).
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rawstride_imagecheck::RawImageCheck;
use rawstride_libraw::DAMAGED;
use rawstride_metadata::date::{IptcDate, shift_local};
use rawstride_metadata::edit::EditOptions;
use rawstride_metadata::iim::CodedCharset;
use rawstride_metadata::journal::Journal;
use rawstride_metadata::reconcile::{FileKind, IimDigest};
use rawstride_metadata::safe_write::{DataHash, ImageCheck, WriteReport};
use rawstride_metadata::value::{Metadata, Value};
use rawstride_metadata::write_plan::{ExifPresent, FileState, WriteSettings, XmpPresent, plan};
use rawstride_metadata::{CaptureTimeChange, CaptureTimeReport, DateCreatedChange, ExifTool};

fn testdata() -> PathBuf {
    let Some(dir) = std::env::var_os("PW_TESTDATA") else {
        panic!("PW_TESTDATA is not set; set it to the real camera test-data folder");
    };
    let dir = PathBuf::from(dir);
    assert!(
        dir.is_dir(),
        "PW_TESTDATA folder does not exist: {}",
        dir.display()
    );
    dir
}

/// Every DNG in `PW_TESTDATA`, sorted by name.
fn dngs() -> Vec<PathBuf> {
    let dir = testdata();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot read PW_TESTDATA {}: {e}", dir.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("dng"))
        })
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no DNG in PW_TESTDATA {}", dir.display());
    files
}

/// A new, empty temporary folder for one test.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rawstride-imagecheck-real-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

/// A copy of `source` in `dir` with only the first `keep` bytes.
fn cut(source: &Path, keep: u64, target: &Path) {
    let data = std::fs::read(source).unwrap();
    std::fs::write(target, &data[..(keep as usize).min(data.len())]).unwrap();
}

/// Starts ExifTool and checks that it answers. Panics (fails the test) if it is unavailable.
fn exiftool() -> ExifTool {
    let (started, source) = match std::env::var("PW_EXIFTOOL_PL") {
        Ok(pl) => (
            ExifTool::start_with("perl", &[&pl]),
            format!("perl {pl} (PW_EXIFTOOL_PL)"),
        ),
        Err(_) => (ExifTool::start(), "exiftool on PATH".to_string()),
    };
    let mut et = match started {
        Ok(et) => et,
        Err(e) => panic!(
            "ExifTool is required for this test but could not be started from {source}: {e}. \
             Install ExifTool or set PW_EXIFTOOL_PL (docs/TESTING.md §4.5)."
        ),
    };
    if let Err(e) = et.execute(&["-ver".to_string()]) {
        panic!("ExifTool from {source} does not answer: {e} (docs/TESTING.md §4.5)");
    }
    et
}

fn tag(et: &mut ExifTool, file: &Path, name: &str) -> Option<String> {
    let response = et
        .execute(&[
            "-s3".into(),
            format!("-{name}"),
            file.to_string_lossy().into_owned(),
        ])
        .unwrap();
    let text = response.split("--- stderr ---").next().unwrap().trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn local_date(text: &str) -> String {
    let mut date = IptcDate::parse_exiftool(text).unwrap_or_else(|error| panic!("{text}: {error}"));
    if let Some(time) = date.time.as_mut() {
        time.fraction = None;
        time.zone = None;
    }
    date.to_xmp()
}

fn iim_date_created(et: &mut ExifTool, file: &Path) -> Option<String> {
    let date = tag(et, file, "IPTC:DateCreated")?;
    let text = match tag(et, file, "IPTC:TimeCreated") {
        Some(time) => format!("{date} {time}"),
        None => date,
    };
    Some(local_date(&text))
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn real_capture_time_shifts_round_trip_with_the_same_image_data() {
    let mut et = exiftool();
    let dir = temp_dir("capture-time");
    let journal = Journal::open(&dir.join("journal")).unwrap();
    let checks = RawImageCheck::without_release();
    let data = testdata();
    let mut failures = Vec::new();
    for sample in [
        "level-c/xiaomi_dng.dng",
        "level-c/TN002363.DNG",
        "level-c/PM-jpg.JPG",
        "level-c/xiaomi_jpg.jpg",
        "handtest/TN005701_DxO.jpg",
        "TN002683.tif",
    ] {
        let source = data.join(sample);
        let file = dir.join(name(&source));
        std::fs::copy(source, &file).unwrap();
        let mut perms = std::fs::metadata(&file).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)] // This test only runs on Windows.
        perms.set_readonly(false);
        std::fs::set_permissions(&file, perms).unwrap();
        if let Err(error) = capture_time_round_trip(&mut et, &file, sample, &checks, &journal) {
            failures.push(format!("{sample}: {error}"));
        }
        std::fs::remove_file(&file).unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{failures:#?}");
}

fn capture_time_round_trip(
    et: &mut ExifTool,
    file: &Path,
    sample: &str,
    checks: &dyn ImageCheck,
    journal: &Journal,
) -> Result<(), String> {
    let embedded = rawstride_raw::inspect(file)
        .unwrap()
        .date_time_original
        .unwrap();
    let old = et
        .read_folder_values(&[file.to_owned()])
        .unwrap()
        .capture_times
        .remove(file)
        .unwrap_or_else(|| embedded.clone());
    let new = shift_local(&old, 3600).unwrap();
    let hash = et.image_data_hash(file).unwrap();
    assert!(hash.is_some(), "{sample}");
    let other_dates = [
        "ExifIFD:CreateDate",
        "XMP-exif:DateTimeDigitized",
        "XMP-xmp:CreateDate",
        "XMP-photoshop:DateCreated",
    ]
    .map(|name| (name, tag(et, file, name).as_deref().map(local_date)));
    let iim_created = iim_date_created(et, file);
    let tiff_create = (sample == "TN002683.tif").then(|| {
        let text = tag(et, file, "XMP-xmp:CreateDate").expect("the TIFF has xmp:CreateDate");
        IptcDate::parse_exiftool(&text)
            .unwrap()
            .time
            .unwrap()
            .fraction
            .expect("the TIFF has fractional seconds")
    });
    let options = EditOptions::default();
    let report = et
        .write_capture_time_safely(
            file,
            &CaptureTimeChange {
                expected: old.clone(),
                shift_seconds: 3600,
                zone_minutes: Some(120),
            },
            &options,
            checks,
            journal,
        )
        .map_err(|error| format!("forward write: {error}"))?;
    let CaptureTimeReport::Written {
        old: reported_old,
        new: reported_new,
        date_created,
        ..
    } = report
    else {
        return Err(format!("forward write: {report:?}"));
    };
    assert_eq!((&reported_old, &reported_new), (&old, &new), "{sample}");
    assert_eq!(et.image_data_hash(file).unwrap(), hash, "{sample}");
    assert_eq!(
        rawstride_raw::inspect(file)
            .unwrap()
            .date_time_original
            .as_deref(),
        Some(new.as_str()),
        "{sample}"
    );
    if sample == "level-c/PM-jpg.JPG" {
        assert_eq!(date_created, DateCreatedChange::Left);
    }
    if let Some(fraction) = &tiff_create {
        assert_eq!(date_created, DateCreatedChange::Moved);
        let text = tag(et, file, "XMP-xmp:CreateDate").unwrap();
        assert_eq!(text, format!("{new}.{fraction}+02:00"));
        assert_eq!(
            tag(et, file, "ExifIFD:OffsetTimeDigitized").as_deref(),
            Some("+02:00")
        );
    }
    let xmp_written = tag(et, file, "XMP-exif:DateTimeOriginal");
    let exif_zone = tag(et, file, "ExifIFD:OffsetTimeOriginal");
    assert!(
        exif_zone.as_deref() == Some("+02:00")
            || xmp_written
                .as_deref()
                .is_some_and(|text| text.ends_with("+02:00")),
        "{sample}"
    );

    let report = et
        .write_capture_time_safely(
            file,
            &CaptureTimeChange {
                expected: new.clone(),
                shift_seconds: -3600,
                zone_minutes: None,
            },
            &options,
            checks,
            journal,
        )
        .map_err(|error| format!("reverse write: {error}"))?;
    let CaptureTimeReport::Written {
        old: reported_old,
        new: reported_new,
        ..
    } = report
    else {
        return Err(format!("reverse write: {report:?}"));
    };
    assert_eq!((&reported_old, &reported_new), (&new, &old), "{sample}");
    assert_eq!(et.image_data_hash(file).unwrap(), hash, "{sample}");
    assert_eq!(
        rawstride_raw::inspect(file)
            .unwrap()
            .date_time_original
            .as_deref(),
        Some(embedded.as_str()),
        "{sample}"
    );
    assert_eq!(
        tag(et, file, "ExifIFD:OffsetTimeOriginal"),
        exif_zone,
        "{sample}"
    );
    if let Some(xmp) = xmp_written {
        let suffix = xmp.strip_prefix(&new).unwrap();
        assert_eq!(
            tag(et, file, "XMP-exif:DateTimeOriginal"),
            Some(format!("{old}{suffix}")),
            "{sample}"
        );
        assert_eq!(
            et.read_folder_values(&[file.to_owned()])
                .unwrap()
                .capture_times
                .get(file),
            Some(&old),
            "{sample}"
        );
    }
    if let Some(fraction) = tiff_create {
        let text = tag(et, file, "XMP-xmp:CreateDate").unwrap();
        assert_eq!(text, format!("{old}.{fraction}+02:00"));
        assert_eq!(
            tag(et, file, "ExifIFD:OffsetTimeDigitized").as_deref(),
            Some("+02:00")
        );
    }
    for (name, before) in other_dates {
        if let Some(before) = before {
            assert_eq!(
                tag(et, file, name).as_deref().map(local_date).as_ref(),
                Some(&before),
                "{sample}: {name}"
            );
        }
    }
    if let Some(before) = iim_created {
        assert_eq!(
            iim_date_created(et, file).as_ref(),
            Some(&before),
            "{sample}: IPTC Date Created"
        );
    }
    Ok(())
}

/// [`RawImageCheck`] that records how long each `check_copy` took.
struct Timed {
    check: RawImageCheck,
    times: Mutex<Vec<Duration>>,
}

impl ImageCheck for Timed {
    fn release(&self, image: &Path) {
        self.check.release(image);
    }

    fn release_for_move(&self, image: &Path) {
        self.check.release_for_move(image);
    }

    fn check_copy(&self, original: &Path, copy: &Path, kind: FileKind) -> Result<(), String> {
        let start = Instant::now();
        let result = self.check.check_copy(original, copy, kind);
        self.times.lock().unwrap().push(start.elapsed());
        result
    }

    fn check_copy_with(
        &self,
        original: &Path,
        copy: &Path,
        kind: FileKind,
        hash: DataHash,
    ) -> Result<(), String> {
        let start = Instant::now();
        let result = self.check.check_copy_with(original, copy, kind, hash);
        self.times.lock().unwrap().push(start.elapsed());
        result
    }
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn every_dng_is_written_safely_with_the_real_check() {
    let mut metadata = Metadata::new();
    metadata
        .set("photoshop:City", Value::Text("Malmö".to_string()))
        .unwrap();
    let state = FileState {
        kind: FileKind::Dng,
        iim_present: false,
        iim_charset: CodedCharset::Absent,
        iim_values: Vec::new(),
        digest: IimDigest::Missing,
        exif_present: ExifPresent::default(),
        xmp_present: XmpPresent::default(),
    };
    let plan = plan(&metadata, &state, WriteSettings::default()).unwrap();

    let mut et = exiftool();
    let dir = temp_dir("write");
    let journal_dir = temp_dir("write-journal");
    let journal = Journal::open(&journal_dir).unwrap();
    let mut failures = Vec::new();
    for source in dngs() {
        let file = dir.join(name(&source));
        std::fs::copy(&source, &file).unwrap();
        let check = Timed {
            check: RawImageCheck::without_release(),
            times: Mutex::new(Vec::new()),
        };
        let result = et.write_safely(&file, &plan, &check, &journal);
        let times = check.times.lock().unwrap().clone();
        println!(
            "{}: {:?}; check_copy {}",
            name(&source),
            result,
            times
                .iter()
                .map(|t| format!("{} ms", t.as_millis()))
                .collect::<Vec<_>>()
                .join(", ")
        );
        match result {
            Ok(WriteReport::Written { target }) if target == file && times.len() == 1 => {}
            other => failures.push(format!(
                "{}: {other:?}, check_copy called {} times",
                name(&source),
                times.len()
            )),
        }
        std::fs::remove_file(&file).unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&journal_dir);
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn a_dng_copy_cut_inside_its_raw_data_is_refused_as_damaged() {
    let dir = temp_dir("cut");
    let check = RawImageCheck::without_release();
    let mut failures = Vec::new();
    for source in dngs() {
        // Cut in the middle, inside the RAW data (as `rawstride-libraw/tests/damaged.rs` cuts a DNG).
        let len = std::fs::metadata(&source).unwrap().len();
        let original = dir.join(name(&source));
        std::fs::copy(&source, &original).unwrap();
        let copy = dir.join(format!("cut-{}", name(&source)));
        cut(&source, len / 2, &copy);

        let start = Instant::now();
        let result = check.check_copy(&original, &copy, FileKind::Dng);
        println!(
            "{} cut to {} bytes: {:?} ({} ms)",
            name(&source),
            len / 2,
            result,
            start.elapsed().as_millis()
        );
        match &result {
            Err(error) if error.starts_with("LibRaw: ") && error.contains(DAMAGED) => {}
            other => failures.push(format!("{}: {other:?}", name(&source))),
        }

        // The cut copy against a cut original: the write did not make it worse.
        let cut_original = dir.join(format!("cut-original-{}", name(&source)));
        cut(&source, len / 2, &cut_original);
        let result = check.check_copy(&cut_original, &copy, FileKind::Dng);
        println!("{} cut against cut: {:?}", name(&source), result);
        if result.is_err() {
            failures.push(format!("{} cut against cut: {result:?}", name(&source)));
        }
        for file in [&original, &copy, &cut_original] {
            std::fs::remove_file(file).unwrap();
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{failures:#?}");
}

/// ADR 0007 §9.7 point 4 (Q23, T275): with a compared image data hash, LibRaw does not open the
/// copy. The same cut copies as in `a_dng_copy_cut_inside_its_raw_data_is_refused_as_damaged`,
/// where every one gives LibRaw's error, give none here: any `Ok` or any `Err` not starting with
/// `LibRaw: ` passes.
#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn a_dng_copy_cut_inside_its_raw_data_is_not_opened_by_libraw_when_the_hash_was_compared() {
    let dir = temp_dir("cut-compared");
    let check = RawImageCheck::without_release();
    let mut failures = Vec::new();
    for source in dngs() {
        let len = std::fs::metadata(&source).unwrap().len();
        let original = dir.join(name(&source));
        std::fs::copy(&source, &original).unwrap();
        let copy = dir.join(format!("cut-{}", name(&source)));
        cut(&source, len / 2, &copy);

        let start = Instant::now();
        let with = check.check_copy_with(&original, &copy, FileKind::Dng, DataHash::Compared);
        let with_time = start.elapsed();
        let start = Instant::now();
        let whole = check.check_copy(&original, &copy, FileKind::Dng);
        let whole_time = start.elapsed();
        println!(
            "{} cut to {} bytes: Compared {:?} ({} ms); check_copy {:?} ({} ms)",
            name(&source),
            len / 2,
            with,
            with_time.as_millis(),
            whole,
            whole_time.as_millis()
        );
        if let Err(error) = &with
            && error.starts_with("LibRaw: ")
        {
            failures.push(format!("{}: {error}", name(&source)));
        }
        std::fs::remove_file(&original).unwrap();
        std::fs::remove_file(&copy).unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn a_dng_copy_with_one_byte_changed_in_its_largest_preview_is_refused() {
    let dir = temp_dir("preview");
    let check = RawImageCheck::without_release();
    let mut failures = Vec::new();
    for source in dngs() {
        let original = dir.join(name(&source));
        std::fs::copy(&source, &original).unwrap();
        let info = rawstride_raw::inspect(&original).unwrap();
        let count = info.previews.len();
        let Some(largest) = info.previews.last() else {
            failures.push(format!("{}: no preview", name(&source)));
            continue;
        };
        let mut bytes = std::fs::read(&original).unwrap();
        // A byte in the middle of the preview's entropy-coded data.
        let at = (largest.offset + largest.length / 2) as usize;
        bytes[at] ^= 0x01;
        let copy = dir.join(format!("changed-{}", name(&source)));
        std::fs::write(&copy, &bytes).unwrap();

        let result = check.check_copy(&original, &copy, FileKind::Dng);
        println!(
            "{}: preview {count} of {count} ({} × {}) changed: {:?}",
            name(&source),
            largest.width,
            largest.height,
            result
        );
        let expected = format!("preview {count} differs");
        if result != Err(expected) {
            failures.push(format!("{}: {result:?}", name(&source)));
        }
        std::fs::remove_file(&original).unwrap();
        std::fs::remove_file(&copy).unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{failures:#?}");
}
