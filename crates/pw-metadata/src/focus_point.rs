//! Reading the camera's focus point from Sony ARW and JPEG files through ExifTool (ADR 0027
//! W9a).

use std::path::Path;

use serde_json::{Map, Value as Json};

use crate::{ExifTool, Result};

/// The camera's focus point of one image (ADR 0027 §3.9, W9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusPoint {
    /// The width and height of the image the point is given in, in the sensor's
    /// orientation (Sony: `FocusLocation`'s first two values).
    pub image: [u32; 2],
    /// The point, x and y from the image's top left, in the same pixels.
    pub at: [u32; 2],
    /// The camera's frame, width and height, centred on `at`, when the file gives a valid
    /// one; `None` for a point without a size (W9-Q4: a small square of a fixed size is drawn).
    pub size: Option<[u32; 2]>,
}

/// Whether the file extension supports a focus point read (ADR 0027 W9a): ARW, and the
/// camera's own JPEG files (W9-Q7, changed at W9a's hand check, 2026-11-29); a JPEG from
/// another maker is read too and gives no point.
pub fn reads_focus_point(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        ["arw", "jpg", "jpeg"]
            .iter()
            .any(|supported| extension.eq_ignore_ascii_case(supported))
    })
}

impl ExifTool {
    /// Reads the focus point of a supported image. Other extensions need no ExifTool call.
    pub fn read_focus_point(&mut self, image: &Path) -> Result<Option<FocusPoint>> {
        if !reads_focus_point(image) {
            return Ok(None);
        }

        let image_arg = image.to_string_lossy();
        let args = [
            "-j",
            "-G1",
            "-Sony:FocusLocation#",
            "-Sony:FocusFrameSize#",
            "-Sony:FlexibleSpotPosition#",
            "-Sony:FocusMode#",
            "-Sony:AFAreaModeSetting",
            image_arg.as_ref(),
        ]
        .map(str::to_owned);
        let object = self.read_json(&args, image)?;
        Ok(focus_point_from(&object))
    }
}

fn numbers<const N: usize>(value: &Json) -> Option<[u32; N]> {
    let mut parts = value.as_str()?.split_ascii_whitespace();
    let mut numbers = [0; N];
    for number in &mut numbers {
        let part = parts.next()?;
        if !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        *number = part.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}

fn focus_point_from(object: &Map<String, Json>) -> Option<FocusPoint> {
    let [width, height, x, y] = numbers(object.get("Sony:FocusLocation")?)?;
    if width == 0 || height == 0 || x > width || y > height {
        return None;
    }
    if object
        .get("Sony:FocusMode")
        .is_some_and(|mode| mode.as_f64() == Some(0.0) || mode.as_str() == Some("0"))
    {
        return None;
    }

    let size = object
        .get("Sony:FocusFrameSize")
        .and_then(numbers)
        .and_then(|[w, h, flag]| (w > 0 && h > 0 && flag != 0).then_some([w, h]));
    if size.is_none()
        && 2 * u64::from(x) == u64::from(width)
        && 2 * u64::from(y) == u64::from(height)
    {
        // ExifTool can report the centre when no focus location is available.
        let flexible_spot = object
            .get("Sony:AFAreaModeSetting")
            .and_then(Json::as_str)
            .is_some_and(|mode| mode.contains("Flexible Spot"));
        let spot = object.get("Sony:FlexibleSpotPosition").and_then(numbers);
        if !flexible_spot || spot != Some([320, 240]) {
            return None;
        }
    }

    Some(FocusPoint {
        image: [width, height],
        at: [x, y],
        size,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn point(object: Json) -> Option<FocusPoint> {
        focus_point_from(object.as_object().expect("ExifTool answer object"))
    }

    #[test]
    fn ilce_1_wide_has_a_frame() {
        assert_eq!(
            point(json!({
                "SourceFile": "TN005701.ARW",
                "Sony:FocusLocation": "8640 5760 4698 2460",
                "Sony:FocusFrameSize": "513 516 257",
                "Sony:FlexibleSpotPosition": "0 0",
                "Sony:FocusMode": 3,
                "Sony:AFAreaModeSetting": "Wide"
            })),
            Some(FocusPoint {
                image: [8640, 5760],
                at: [4698, 2460],
                size: Some([513, 516]),
            })
        );
    }

    #[test]
    fn ilce_1_flexible_spot_has_an_invalid_frame() {
        assert_eq!(
            point(json!({
                "SourceFile": "TN006331.ARW",
                "Sony:FocusLocation": "8640 5760 4725 2400",
                "Sony:FocusFrameSize": "1323 996 0",
                "Sony:FlexibleSpotPosition": "350 200",
                "Sony:FocusMode": 3,
                "Sony:AFAreaModeSetting": "Flexible Spot"
            })),
            Some(FocusPoint {
                image: [8640, 5760],
                at: [4725, 2400],
                size: None,
            })
        );
    }

    #[test]
    fn ilce_7rm4a_has_no_frame_size() {
        assert_eq!(
            point(json!({
                "SourceFile": "TN100423.ARW",
                "Sony:FocusLocation": "9504 6336 5197 3168",
                "Sony:FlexibleSpotPosition": "350 240",
                "Sony:FocusMode": 3,
                "Sony:AFAreaModeSetting": "Expanded Flexible Spot"
            })),
            Some(FocusPoint {
                image: [9504, 6336],
                at: [5197, 3168],
                size: None,
            })
        );
    }

    #[test]
    fn manual_focus_has_no_point() {
        for mode in [json!(0), json!("0")] {
            assert_eq!(
                point(json!({
                    "Sony:FocusLocation": "8640 5760 4698 2460",
                    "Sony:FocusMode": mode
                })),
                None
            );
        }
    }

    #[test]
    fn missing_location_has_no_point() {
        assert_eq!(point(json!({"SourceFile": "bild.arw"})), None);
    }

    #[test]
    fn invalid_locations_have_no_point() {
        for location in [
            json!("0 0 0 0"),
            json!("8640 0 4698 0"),
            json!("8640 5760 4698"),
            json!("8640 5760 4698 2460 1"),
            json!("n/a"),
            json!(8640),
            json!("8640 5760 +5 2460"),
            json!("8640 5760 -5 2460"),
            json!("8640 5760 4.5 2460"),
            json!("8640 5760 ５ 2460"),
            json!("8640\u{a0}5760 5 2460"),
            json!("4294967296 5760 4698 2460"),
            json!("8640 5760 8641 2460"),
            json!("8640 5760 4698 5761"),
        ] {
            assert_eq!(
                point(json!({"Sony:FocusLocation": location})),
                None,
                "{location}"
            );
        }
    }

    #[test]
    fn point_on_image_edge_is_kept() {
        assert_eq!(
            point(json!({"Sony:FocusLocation": "4294967295\t5760 4294967295 5760"})),
            Some(FocusPoint {
                image: [u32::MAX, 5760],
                at: [u32::MAX, 5760],
                size: None,
            })
        );
    }

    #[test]
    fn invalid_frame_size_leaves_the_point() {
        for frame in ["0 516 257", "513 0 257", "513 516", "n/a"] {
            assert_eq!(
                point(json!({
                    "Sony:FocusLocation": "8640 5760 4698 2460",
                    "Sony:FocusFrameSize": frame
                })),
                Some(FocusPoint {
                    image: [8640, 5760],
                    at: [4698, 2460],
                    size: None,
                }),
                "{frame}"
            );
        }
    }

    #[test]
    fn centre_without_a_frame_requires_a_centred_flexible_spot() {
        let centre = FocusPoint {
            image: [8640, 5760],
            at: [4320, 2880],
            size: None,
        };
        for (mode, spot, expected) in [
            ("Wide", "320 240", None),
            ("Flexible Spot", "350 200", None),
            ("flexible spot", "320 240", None),
            ("Flexible Spot", "320\t240", Some(centre)),
            ("Expanded Flexible Spot", "320 240", Some(centre)),
        ] {
            assert_eq!(
                point(json!({
                    "Sony:FocusLocation": "8640 5760 4320 2880",
                    "Sony:FocusFrameSize": "513 516 0",
                    "Sony:AFAreaModeSetting": mode,
                    "Sony:FlexibleSpotPosition": spot
                })),
                expected,
                "{mode}: {spot}"
            );
        }
    }

    #[test]
    fn centre_with_a_valid_frame_is_kept() {
        assert_eq!(
            point(json!({
                "Sony:FocusLocation": "8640 5760 4320 2880",
                "Sony:FocusFrameSize": "513 516 257",
                "Sony:AFAreaModeSetting": "Wide"
            })),
            Some(FocusPoint {
                image: [8640, 5760],
                at: [4320, 2880],
                size: Some([513, 516]),
            })
        );
    }

    #[test]
    fn only_arw_and_jpeg_extensions_support_focus_point_reads() {
        for path in [
            "a.ARW", "a.arw", "a.ArW", "a.jpg", "a.JPG", "a.jpeg", "a.JPEG",
        ] {
            assert!(reads_focus_point(Path::new(path)), "{path}");
        }
        for path in ["a.RW2", "a.arw.xmp", "a.jpg.xmp", "a.png", "a"] {
            assert!(!reads_focus_point(Path::new(path)), "{path}");
        }
    }
}
