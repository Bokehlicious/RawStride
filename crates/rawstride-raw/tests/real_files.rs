//! Checks `rawstride-raw` against the project's RAW test set. The expected values come from the
//! ExifTool survey (docs/analyses/2026-11-03-pw-raw-embedded-previews.md).
//!
//! These tests are ignored by default. Run them with
//! `$env:PW_TESTDATA = "<folder>"; .\tools\check.ps1 -Ignored`.

use std::path::PathBuf;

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

fn test_file(name: &str) -> PathBuf {
    let dir = testdata();
    let file = dir.join(name);
    assert!(
        file.is_file(),
        "required test file {name} was not found in PW_TESTDATA folder {}",
        dir.display()
    );
    file
}

fn widths(info: &rawstride_raw::ImageInfo) -> Vec<u32> {
    info.previews.iter().map(|p| p.width).collect()
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn canon_r6_mark_ii_cr3() {
    let path = test_file("246A3164.CR3");
    let info = rawstride_raw::inspect(&path).unwrap();
    assert_eq!(info.make.as_deref(), Some("Canon"));
    assert_eq!(info.model.as_deref(), Some("Canon EOS R6m2"));
    assert_eq!(info.lens.as_deref(), Some("RF70-200mm F2.8 L IS USM"));
    assert_eq!(
        info.date_time_original.as_deref(),
        Some("2026:03:29 08:48:04")
    );
    assert_eq!(info.exposure_time.unwrap().to_string(), "1/1600 s");
    assert!((info.f_number.unwrap() - 2.8).abs() < 0.01);
    assert!((info.focal_length.unwrap() - 79.0).abs() < 0.01);
    assert_eq!(info.iso, Some(8000));
    assert_eq!(info.orientation, 8);
    assert_eq!(info.serial_number.as_deref(), Some("212021000766"));
    assert_eq!((info.width, info.height), (Some(6000), Some(4000)));
    assert_eq!(widths(&info), [160, 1620, 6000]);
    let ranges = info
        .previews
        .iter()
        .map(|p| (p.offset, p.length))
        .collect::<Vec<_>>();
    assert_eq!(
        ranges,
        [(41_840, 18_398), (128_120, 326_717), (455_168, 2_285_390)]
    );
    for preview in &info.previews {
        let bytes = rawstride_raw::read_preview(&path, preview).unwrap();
        assert!(bytes.starts_with(&[0xff, 0xd8]));
        assert_eq!(bytes.len() as u64, preview.length);
    }
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn canon_r6_mark_ii_second_cr3() {
    let info = rawstride_raw::inspect(&test_file("246A3245.CR3")).unwrap();
    assert_eq!(
        info.date_time_original.as_deref(),
        Some("2026:03:29 08:57:03")
    );
    assert_eq!(info.exposure_time.unwrap().to_string(), "1/2000 s");
    assert!((info.focal_length.unwrap() - 89.0).abs() < 0.01);
    assert_eq!(info.orientation, 1);
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn every_cr3_in_folder() {
    let mut count = 0;
    for entry in testdata().read_dir().unwrap() {
        let path = entry.unwrap().path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("cr3"))
            && path.is_file()
        {
            let info = rawstride_raw::inspect(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            assert_eq!(info.format, Some(rawstride_raw::Format::Cr3), "{path:?}");
            assert_eq!(info.previews.len(), 3, "{path:?}");
            assert_eq!(
                Some(info.previews.last().unwrap().width),
                info.width,
                "{path:?}"
            );
            count += 1;
        }
    }
    assert!(count > 0, "no CR3 files in PW_TESTDATA");
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn sony_a1() {
    let p = test_file("TN005956.ARW");
    let i = rawstride_raw::inspect(&p).unwrap();
    assert_eq!(i.model.as_deref(), Some("ILCE-1"));
    assert_eq!(i.serial_number, None);
    assert_eq!((i.width, i.height), (Some(8672), Some(5784)));
    assert_eq!(widths(&i), vec![160, 1616, 8640]);
    let big = i.pick(rawstride_raw::PreviewSize::Large).unwrap();
    assert_eq!(
        (big.offset, big.length, big.height),
        (544_768, 6_630_855, 5760)
    );
    assert_eq!(i.orientation, 1);
    let bytes = rawstride_raw::read_preview(&p, big).unwrap();
    assert_eq!(&bytes[..2], &[0xFF, 0xD8]);
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn olympus_om_1_orf() {
    let p = test_file("P7310404.ORF");
    let i = rawstride_raw::inspect(&p).unwrap();
    assert_eq!(i.format, Some(rawstride_raw::Format::Olympus));
    assert_eq!(i.make.as_deref(), Some("OM Digital Solutions"));
    assert_eq!(i.model.as_deref(), Some("OM-1"));
    assert_eq!((i.width, i.height), (Some(5220), Some(3912)));
    assert_eq!(widths(&i), vec![3200]);
    let big = i.pick(rawstride_raw::PreviewSize::Large).unwrap();
    assert_eq!((big.offset, big.length), (52_224, 1_251_338));
    assert_eq!(i.orientation, 1);
    let bytes = rawstride_raw::read_preview(&p, big).unwrap();
    assert_eq!(&bytes[..2], &[0xFF, 0xD8]);
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn olympus_e_m1_mark_ii_orf() {
    let p = test_file("_6TN1202.ORF");
    let i = rawstride_raw::inspect(&p).unwrap();
    assert_eq!(i.format, Some(rawstride_raw::Format::Olympus));
    assert_eq!(i.make.as_deref(), Some("OLYMPUS CORPORATION"));
    assert_eq!(i.model.as_deref(), Some("E-M1MarkII"));
    assert_eq!((i.width, i.height), (Some(5240), Some(3912)));
    assert_eq!(widths(&i), vec![3200]);
    let big = i.pick(rawstride_raw::PreviewSize::Large).unwrap();
    assert_eq!((big.offset, big.length), (52_224, 1_132_254));
    assert_eq!(i.orientation, 1);
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn canon_1d_x_mark_ii_cr2() {
    let p = test_file("TN_180311_2336.CR2");
    let i = rawstride_raw::inspect(&p).unwrap();
    assert_eq!(i.format, Some(rawstride_raw::Format::Tiff));
    assert_eq!(i.make.as_deref(), Some("Canon"));
    assert_eq!(i.model.as_deref(), Some("Canon EOS-1D X Mark II"));
    assert_eq!((i.width, i.height), (Some(5472), Some(3648)));
    assert_eq!(widths(&i), vec![160, 5472]);
    let big = i.pick(rawstride_raw::PreviewSize::Large).unwrap();
    assert_eq!((big.offset, big.length), (67_272, 1_306_960));
    assert_eq!(i.orientation, 8);
    let bytes = rawstride_raw::read_preview(&p, big).unwrap();
    assert_eq!(&bytes[..2], &[0xFF, 0xD8]);
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn sony_a7r_iva_orientation_8() {
    let p = test_file("TN100423.ARW");
    let i = rawstride_raw::inspect(&p).unwrap();
    assert_eq!(i.model.as_deref(), Some("ILCE-7RM4A"));
    assert_eq!((i.width, i.height), (Some(9600), Some(6376)));
    assert_eq!(widths(&i), vec![160, 1616]);
    assert_eq!(i.orientation, 8);
    // The embedded preview has no EXIF orientation of its own.
    let mut bytes =
        rawstride_raw::read_preview(&p, i.pick(rawstride_raw::PreviewSize::Medium).unwrap())
            .unwrap();
    assert!(!rawstride_raw::neutralize_orientation(&mut bytes));
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn panasonic_rw2() {
    let p = test_file("P1240231.RW2");
    let i = rawstride_raw::inspect(&p).unwrap();
    assert_eq!(i.format, Some(rawstride_raw::Format::Panasonic));
    assert_eq!(i.model.as_deref(), Some("DMC-GM1"));
    assert_eq!(i.serial_number, None);
    assert_eq!((i.width, i.height), (Some(4592), Some(3448)));
    assert_eq!(widths(&i), vec![1920]);
    assert!(
        i.exposure_time.is_some(),
        "EXIF read from the embedded JPEG"
    );
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn dng_preview_orientation_is_neutralized() {
    let p = test_file("IMG_20261026_062851.dng");
    let i = rawstride_raw::inspect(&p).unwrap();
    assert_eq!((i.width, i.height), (Some(4096), Some(3072)));
    assert_eq!(widths(&i), vec![4096]);
    assert_eq!(i.orientation, 6);
    // This preview carries its own Orientation=6; WebView2 would rotate it a second time.
    let mut bytes = rawstride_raw::read_preview(&p, &i.previews[0]).unwrap();
    assert!(rawstride_raw::neutralize_orientation(&mut bytes));
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn xiaomi_dng_capture_time_comes_from_ifd0() {
    for (file, expected) in [
        ("IMG_20261026_084628.dng", "2026:10:26 08:46:28"),
        ("IMG_20261026_091722.dng", "2026:10:26 09:17:22"),
    ] {
        let info = rawstride_raw::inspect(&test_file(file)).unwrap();
        assert_eq!(info.date_time_original.as_deref(), Some(expected), "{file}");
    }
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn fujifilm_raf() {
    let p = test_file("_DSF4243.RAF");
    let i = rawstride_raw::inspect(&p).unwrap();
    assert_eq!(i.format, Some(rawstride_raw::Format::Raf));
    assert_eq!(i.make.as_deref(), Some("FUJIFILM"));
    assert_eq!(i.model.as_deref(), Some("X-T30"));
    assert_eq!(i.serial_number.as_deref(), Some("9BQ04387"));
    assert_eq!(i.date_time_original.as_deref(), Some("2020:05:30 20:57:18"));
    assert_eq!(i.exposure_time.unwrap().to_string(), "1/350 s");
    assert!((i.f_number.unwrap() - 7.1).abs() < 0.01);
    assert_eq!(i.iso, Some(800));
    assert_eq!(i.orientation, 1);
    assert_eq!((i.width, i.height), (Some(6240), Some(4160)));
    assert_eq!(widths(&i), vec![160, 4416]);
    let big = i.pick(rawstride_raw::PreviewSize::Large).unwrap();
    let bytes = rawstride_raw::read_preview(&p, big).unwrap();
    assert_eq!(&bytes[..2], &[0xFF, 0xD8]);
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn fujifilm_raf_second_file() {
    let p = test_file("_DSF4271.RAF");
    let i = rawstride_raw::inspect(&p).unwrap();
    assert_eq!(i.format, Some(rawstride_raw::Format::Raf));
    assert_eq!(i.serial_number.as_deref(), Some("9BQ04387"));
    assert_eq!(i.date_time_original.as_deref(), Some("2020:05:31 06:16:09"));
    assert_eq!(i.exposure_time.unwrap().to_string(), "1/75 s");
    assert!((i.f_number.unwrap() - 6.4).abs() < 0.01);
}
