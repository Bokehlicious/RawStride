//! Real Sony ARW focus point reads through ExifTool (ADR 0027 W9a, T365).
#![cfg(windows)]

use std::path::PathBuf;

use rawstride_metadata::{ExifTool, reads_focus_point};

fn exiftool() -> ExifTool {
    let (started, source) = match std::env::var("PW_EXIFTOOL_PL") {
        Ok(pl) => (
            ExifTool::start_with("perl", &[&pl]),
            format!("perl {pl} (PW_EXIFTOOL_PL)"),
        ),
        Err(_) => (ExifTool::start(), "exiftool on PATH".to_string()),
    };
    let mut tool = started.unwrap_or_else(|error| {
        panic!(
            "ExifTool is required for this test but could not be started from {source}: {error}. \
             Install ExifTool or set PW_EXIFTOOL_PL (docs/TESTING.md §4.5)."
        )
    });
    if let Err(error) = tool.execute(&["-ver".to_string()]) {
        panic!("ExifTool from {source} does not answer: {error} (docs/TESTING.md §4.5)");
    }
    tool
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn reads_focus_points_from_real_sony_arw_files() {
    let folder = PathBuf::from(std::env::var_os("PW_TESTDATA").expect("set PW_TESTDATA"));
    let mut images = Vec::new();
    for entry in std::fs::read_dir(&folder).expect("read PW_TESTDATA") {
        let path = entry.expect("read an entry in PW_TESTDATA").path();
        // Only ARW: a JPEG is read too, but one from another maker has no point.
        let arw = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("arw"));
        if arw && reads_focus_point(&path) && path.is_file() {
            images.push(path);
        }
    }
    assert!(!images.is_empty(), "no ARW files in {}", folder.display());
    images.sort();

    let mut tool = exiftool();
    for image in images {
        let name = image.file_name().expect("file name").to_string_lossy();
        let point = tool
            .read_focus_point(&image)
            .unwrap_or_else(|error| panic!("{name}: {error}"))
            .unwrap_or_else(|| panic!("{name}: no focus point"));
        println!(
            "{name}: image {:?}, point {:?}, size {:?}",
            point.image, point.at, point.size
        );

        let [width, height] = point.image;
        let [x, y] = point.at;
        assert!(x <= width && y <= height, "{name}: point outside image");
        let relative_ratio = (2.0 * f64::from(width)) / (3.0 * f64::from(height));
        assert!(
            (relative_ratio - 1.0).abs() <= 0.01,
            "{name}: image dimensions {width} × {height} differ from 3:2 by more than 1%"
        );
        if let Some([w, h]) = point.size {
            assert!(w <= width && h <= height, "{name}: frame larger than image");
        }
    }
}
