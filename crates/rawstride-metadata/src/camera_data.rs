//! Reading the tags of one image file through ExifTool (ADR 0023 A1).
//! JSON numbers use `serde_json`'s representation, so `1.10` is shown as `1.1`.

use std::path::Path;

use serde_json::{Map, Value as Json};

use crate::cr3_layout::{WITHOUT_IMAGE_DATA, ends_with_image_data};
use crate::{ExifTool, Result};

/// Every tag ExifTool reads in one image file, grouped (ADR 0023 §2.2, §2.3, A1-Q1–A2-Q1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CameraData {
    /// The groups in the order of ADR 0023 A2-Q1.
    pub groups: Vec<CameraGroup>,
}

/// One group: ExifTool's group 1 name and its tags in ExifTool's order.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraGroup {
    pub name: String,
    pub tags: Vec<CameraTag>,
}

/// One tag: ExifTool's English tag name and its value.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraTag {
    pub name: String,
    pub value: CameraValue,
}

/// A value as ExifTool gives it with print conversion (A1-Q3). The shown text is made in
/// `rawstride` (T370), so another language can change it.
#[derive(Clone, Debug, PartialEq)]
pub enum CameraValue {
    /// A text, or a number in `serde_json`'s own form.
    Text(String),
    /// A list (a JSON array), each part as `Text` would hold it.
    List(Vec<String>),
    /// Binary data ExifTool did not extract: its size in bytes (A-Q6).
    Binary(u64),
}

impl ExifTool {
    /// Reads the image file's tags with print conversion and preserves repeated tags.
    pub fn read_camera_data(&mut self, image: &Path) -> Result<CameraData> {
        let args: Vec<String> = ends_with_image_data(image)
            .then_some(WITHOUT_IMAGE_DATA)
            .into_iter()
            .chain(["-j", "-a", "-G0:1:4"])
            .map(str::to_owned)
            .chain([image.to_string_lossy().into_owned()])
            .collect();
        let object = self.read_json(&args, image)?;
        Ok(camera_data_from(&object))
    }
}

fn ascii_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn tag_key(key: &str) -> Option<(&str, &str, &str)> {
    let mut parts = key.split(':');
    let family = parts.next()?;
    let name = parts.next_back()?;
    if family.is_empty() || name.is_empty() {
        return None;
    }

    let mut group = None;
    let mut has_copy = false;
    for part in parts {
        if part.is_empty() {
            return None;
        }
        if part.strip_prefix("Copy").is_some_and(ascii_digits) {
            if has_copy {
                return None;
            }
            has_copy = true;
        } else if group.replace(part).is_some() {
            return None;
        }
    }
    Some((family, group.unwrap_or(family), name))
}

fn binary_size(text: &str) -> Option<u64> {
    if let Some(encoded) = text.strip_prefix("base64:") {
        let len = encoded.len() as u64;
        let padding = len - encoded.trim_end_matches('=').len() as u64;
        let decoded = len / 4 * 3 + len % 4 * 3 / 4;
        return Some(decoded.saturating_sub(padding));
    }
    let digits = text
        .strip_prefix("(Binary data ")?
        .strip_suffix(" bytes, use -b option to extract)")?;
    if !ascii_digits(digits) {
        return None;
    }
    digits.parse().ok()
}

fn camera_value(value: &Json) -> CameraValue {
    match value {
        Json::String(text) => match binary_size(text) {
            Some(size) => CameraValue::Binary(size),
            None => CameraValue::Text(text.clone()),
        },
        Json::Array(parts) => CameraValue::List(
            parts
                .iter()
                .map(|part| match part {
                    Json::String(text) => text.clone(),
                    _ => part.to_string(),
                })
                .collect(),
        ),
        Json::Null => CameraValue::Text(String::new()),
        _ => CameraValue::Text(value.to_string()),
    }
}

fn group_rank(group: &str, family: &str) -> u8 {
    match group {
        "ExifTool" => 0,
        "System" => 1,
        "File" => 2,
        "IFD0" => 3,
        "ExifIFD" => 4,
        "Composite" => 6,
        _ if family == "MakerNotes" => 5,
        _ => 7,
    }
}

fn camera_data_from(object: &Map<String, Json>) -> CameraData {
    let mut groups: Vec<(u8, CameraGroup)> = Vec::new();
    for (key, value) in object {
        let Some((family, group, name)) = tag_key(key) else {
            continue;
        };
        if (family, group, name) == ("ExifTool", "ExifTool", "ExifToolVersion") {
            continue;
        }

        let tag = CameraTag {
            name: name.to_owned(),
            value: camera_value(value),
        };
        if let Some((_, existing)) = groups
            .iter_mut()
            .find(|(_, existing)| existing.name == group)
        {
            existing.tags.push(tag);
        } else {
            groups.push((
                group_rank(group, family),
                CameraGroup {
                    name: group.to_owned(),
                    tags: vec![tag],
                },
            ));
        }
    }
    // Stable sorting keeps the order of first appearance within each rank.
    groups.sort_by_key(|(rank, _)| *rank);
    CameraData {
        groups: groups.into_iter().map(|(_, group)| group).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parse(object: Json) -> CameraData {
        camera_data_from(object.as_object().expect("test object"))
    }

    fn text_tag(name: &str, value: &str) -> CameraTag {
        CameraTag {
            name: name.to_owned(),
            value: CameraValue::Text(value.to_owned()),
        }
    }

    #[test]
    fn keeps_repeated_tags_and_skips_invalid_keys_and_exiftool_version() {
        let data = parse(json!({
            "SourceFile": "image.jpg",
            "ExifTool:ExifToolVersion": 13.64,
            "ExifTool:Error": "File format error",
            "EXIF:IFD0:Make": "First",
            "EXIF:IFD0:Copy1:Make": "Second",
            "Composite:ImageSize": "100x100",
            "File:Copy1:FileSize": "300 bytes",
            "A::B": "skip",
            "A:B:C:D": "skip",
            ":B": "skip",
            "A:B:": "skip",
            "A:Copy1:Copy2:B": "skip"
        }));
        let rows: Vec<_> = data
            .groups
            .iter()
            .map(|g| (g.name.as_str(), g.tags.as_slice()))
            .collect();
        assert_eq!(
            rows,
            [
                ("ExifTool", &[text_tag("Error", "File format error")][..]),
                ("File", &[text_tag("FileSize", "300 bytes")][..]),
                (
                    "IFD0",
                    &[text_tag("Make", "First"), text_tag("Make", "Second")][..]
                ),
                ("Composite", &[text_tag("ImageSize", "100x100")][..]),
            ]
        );
    }

    #[test]
    fn converts_json_values() {
        let data = parse(json!({
            "Test:Preview": "(Binary data 578292 bytes, use -b option to extract)",
            "Test:Similar": "(Binary data many bytes, …)",
            "Test:Overflow": "(Binary data 18446744073709551616 bytes, use -b option to extract)",
            "Test:Encoded": "base64:AAECAw==",
            "Test:Integer": 350,
            "Test:Decimal": 13.64,
            "Test:History": ["derived", "saved", 3],
            "Test:True": true,
            "Test:False": false,
            "Test:Null": null,
            "Test:Object": {"field": 1},
            "Test:OtherList": [false, null, {"field": 1}]
        }));
        let values: Vec<_> = data.groups[0]
            .tags
            .iter()
            .map(|tag| tag.value.clone())
            .collect();
        use CameraValue::{Binary, List, Text};
        assert_eq!(
            values,
            [
                Binary(578292),
                Text("(Binary data many bytes, …)".into()),
                Text("(Binary data 18446744073709551616 bytes, use -b option to extract)".into()),
                Binary(4),
                Text("350".into()),
                Text("13.64".into()),
                List(["derived", "saved", "3"].map(str::to_owned).to_vec()),
                Text("true".into()),
                Text("false".into()),
                Text(String::new()),
                Text(r#"{"field":1}"#.into()),
                List(
                    ["false", "null", r#"{"field":1}"#]
                        .map(str::to_owned)
                        .to_vec()
                ),
            ]
        );
    }

    #[test]
    fn orders_groups_and_uses_the_first_family_of_a_shared_group() {
        let data = parse(json!({
            "ExifTool:Error": "example",
            "EXIF:SubIFD:Width": 100,
            "File:System:FileName": "image.raf",
            "XMP:XMP-xmp:Rating": 3,
            "MakerNotes:Sony:FocusMode": "Manual",
            "EXIF:ExifIFD:ISO": 350,
            "Composite:ImageSize": "100x100",
            "File:FileType": "RAF",
            "MakerNotes:SR2:Rating": 2,
            "EXIF:IFD0:Make": "Example",
            "RAF:RawImageFullSize": "100x100",
            "MakerNotes:RAF:RawImageWidth": 100
        }));
        let names: Vec<_> = data.groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "ExifTool",
                "System",
                "File",
                "IFD0",
                "ExifIFD",
                "Sony",
                "SR2",
                "Composite",
                "SubIFD",
                "XMP-xmp",
                "RAF",
            ]
        );
        assert_eq!(
            data.groups.last().expect("RAF group").tags,
            [
                text_tag("RawImageFullSize", "100x100"),
                text_tag("RawImageWidth", "100"),
            ]
        );
    }

    #[test]
    fn source_file_alone_produces_no_groups() {
        assert!(parse(json!({"SourceFile": "image.jpg"})).groups.is_empty());
    }
}
