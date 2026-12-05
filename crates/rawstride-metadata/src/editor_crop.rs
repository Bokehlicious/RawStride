//! Read-only crop settings from an editor's adjacent DOP file (ADR 0027 W10).

use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

const TOLERANCE: f64 = 1e-9;
const RECT_AREA_ERROR: &str = "CropRect must have positive area and stay within the image envelope";

/// A saved editor crop in sensor orientation, before Exif orientation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorCrop {
    /// Left, top, width and height from the top-left, as fractions of the image
    /// envelope after any horizon rotation.
    pub rect: [f64; 4],
    /// Signed forward rotation in screen coordinates, or zero when inactive.
    pub horizon_degrees: f64,
}

pub(crate) fn read_editor_crop(image: &Path) -> Result<Option<EditorCrop>, String> {
    let name = image.file_name().ok_or("The image path has no file name")?;
    let mut sibling = name.to_os_string();
    sibling.push(".dop");
    let text = match fs::read_to_string(image.with_file_name(sibling)) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Could not read the crop sidecar: {error}")),
    };
    parse_editor_crop(&text, name)
}

fn parse_editor_crop(text: &str, name: &OsStr) -> Result<Option<EditorCrop>, String> {
    let document = parse_document(text)?;
    let items = document
        .first()
        .and_then(|root| block_field(&document, root, "Sidecar"))
        .and_then(|sidecar| block_field(&document, sidecar, "Source"))
        .and_then(|source| block_field(&document, source, "Items"))
        .ok_or("Expected Sidecar, Source and Items blocks")?;
    if items
        .iter()
        .any(|entry| entry.key.is_none() && !matches!(entry.value, Value::Block(_)))
    {
        return Err("Expected an unnamed block for each sidecar item".into());
    }
    let Some(item) = items
        .iter()
        .filter(|entry| entry.key.is_none())
        .filter_map(|entry| block(&document, &entry.value))
        .find(|item| matches!(field(item, "Name"), Some(Value::Quoted(value)) if OsStr::new(value) == name))
    else {
        return Ok(None);
    };
    let settings = optional_block(&document, item, "Settings")?;
    let base = optional_block(&document, settings, "Base")?;
    let overrides = optional_block(&document, settings, "Overrides")?;
    let effective = |key| field(overrides, key).or_else(|| field(base, key));

    let active = flag(effective("CropActive"), "CropActive")?;
    let rect = effective("CropRect");
    if active == Some(false) || (active.is_none() && rect.is_none()) {
        return Ok(None);
    }
    let [left, top, mut width, mut height] = read_rect(&document, rect)?;
    if left.abs() <= TOLERANCE
        && top.abs() <= TOLERANCE
        && (width - 1.0).abs() <= TOLERANCE
        && (height - 1.0).abs() <= TOLERANCE
    {
        return Ok(None);
    }
    let left = left.clamp(0.0, 1.0);
    let top = top.clamp(0.0, 1.0);
    if left + width > 1.0 {
        width = 1.0 - left;
    }
    if top + height > 1.0 {
        height = 1.0 - top;
    }
    if width <= TOLERANCE || height <= TOLERANCE {
        return Err(RECT_AREA_ERROR.into());
    }
    if active.is_none() {
        return Err("Missing CropActive for a saved rectangle".into());
    }
    let horizon_degrees = if flag(
        effective("KeystoningHorizonActive"),
        "KeystoningHorizonActive",
    )? == Some(true)
    {
        effective("KeystoningHorizon")
            .and_then(number)
            .ok_or("Expected a finite KeystoningHorizon")?
    } else {
        0.0
    };
    Ok(Some(EditorCrop {
        rect: [left, top, width, height],
        horizon_degrees,
    }))
}

fn read_rect(document: &Document<'_>, value: Option<&Value<'_>>) -> Result<[f64; 4], String> {
    let Some([left, top, width, height]) = value.and_then(|value| block(document, value)) else {
        return Err("Expected four CropRect numbers".into());
    };
    let fraction = |entry: &Entry<'_>| {
        let value = match entry {
            Entry { key: None, value } => number(value),
            _ => None,
        };
        value
            .filter(|value| (-TOLERANCE..=1.0 + TOLERANCE).contains(value))
            .ok_or("Expected a CropRect number between 0 and 1")
    };
    let (left, top, width, height) = (
        fraction(left)?,
        fraction(top)?,
        fraction(width)?,
        fraction(height)?,
    );
    if width <= TOLERANCE
        || height <= TOLERANCE
        || left + width > 1.0 + TOLERANCE
        || top + height > 1.0 + TOLERANCE
    {
        return Err(RECT_AREA_ERROR.into());
    }
    Ok([left, top, width, height])
}

fn flag(value: Option<&Value<'_>>, key: &str) -> Result<Option<bool>, String> {
    match value {
        None => Ok(None),
        Some(Value::Atom("true")) => Ok(Some(true)),
        Some(Value::Atom("false")) => Ok(Some(false)),
        Some(_) => Err(format!("Expected true or false for {key}")),
    }
}

fn number(value: &Value<'_>) -> Option<f64> {
    match value {
        Value::Atom(text) => text.parse::<f64>().ok().filter(|value| value.is_finite()),
        _ => None,
    }
}

type Document<'text> = Vec<Vec<Entry<'text>>>;

struct Entry<'text> {
    key: Option<&'text str>,
    value: Value<'text>,
}

enum Value<'text> {
    Atom(&'text str),
    Quoted(String),
    Block(usize),
}

fn field<'a, 'text>(entries: &'a [Entry<'text>], key: &str) -> Option<&'a Value<'text>> {
    entries
        .iter()
        .find(|entry| entry.key == Some(key))
        .map(|entry| &entry.value)
}

fn block<'a, 'text>(
    document: &'a Document<'text>,
    value: &Value<'_>,
) -> Option<&'a [Entry<'text>]> {
    match value {
        Value::Block(index) => document.get(*index).map(Vec::as_slice),
        _ => None,
    }
}

fn block_field<'a, 'text>(
    document: &'a Document<'text>,
    entries: &[Entry<'text>],
    key: &str,
) -> Option<&'a [Entry<'text>]> {
    block(document, field(entries, key)?)
}

fn optional_block<'a, 'text>(
    document: &'a Document<'text>,
    entries: &[Entry<'text>],
    key: &str,
) -> Result<&'a [Entry<'text>], String> {
    match field(entries, key) {
        None => Ok(&[]),
        Some(value) => block(document, value).ok_or_else(|| format!("Expected a {key} block")),
    }
}

// Keep blocks flat so even deeply nested unrelated settings can be read and dropped
// without recursion. Block zero holds the entries outside braces.
fn parse_document(mut text: &str) -> Result<Document<'_>, String> {
    let mut document = vec![Vec::new()];
    let mut open_blocks = vec![0];
    let mut needs_separator = false;
    while let Some(&current) = open_blocks.last() {
        text = text.trim_start();
        if text.is_empty() && current == 0 {
            return Ok(document);
        }
        if let Some(rest) = text.strip_prefix('}') {
            open_blocks.pop();
            text = rest;
            needs_separator = true;
            continue;
        }
        if needs_separator {
            text = text
                .strip_prefix(',')
                .ok_or("Expected a comma or closing brace")?;
            needs_separator = false;
            continue;
        }

        let mut key = None;
        let atom = take_atom(&mut text);
        let value = if !atom.is_empty() {
            if let Some(rest) = text.trim_start().strip_prefix('=') {
                key = Some(atom);
                text = rest.trim_start();
                None
            } else {
                Some(Value::Atom(atom))
            }
        } else {
            None
        };
        let value = if let Some(value) = value {
            value
        } else if let Some(rest) = text.strip_prefix('{') {
            let index = document.len();
            document.push(Vec::new());
            open_blocks.push(index);
            text = rest;
            Value::Block(index)
        } else if let Some(body) = text.strip_prefix('"') {
            Value::Quoted(take_quoted(body, &mut text)?)
        } else {
            let atom = take_atom(&mut text);
            if atom.is_empty() {
                return Err("Expected a sidecar value".into());
            }
            Value::Atom(atom)
        };
        let entries = document.get_mut(current).ok_or("Invalid sidecar nesting")?;
        needs_separator = !matches!(value, Value::Block(_));
        entries.push(Entry { key, value });
    }
    Err("Unexpected closing brace".into())
}

fn take_atom<'a>(text: &mut &'a str) -> &'a str {
    let end = text
        .find(|ch: char| ch.is_whitespace() || matches!(ch, '{' | '}' | ',' | '=' | '"'))
        .unwrap_or(text.len());
    let Some((atom, rest)) = text.split_at_checked(end) else {
        return "";
    };
    *text = rest;
    atom
}

fn take_quoted<'a>(body: &'a str, text: &mut &'a str) -> Result<String, String> {
    let mut value = String::new();
    let mut escaped = false;
    for (offset, ch) in body.char_indices() {
        if escaped {
            if !matches!(ch, '"' | '\\') {
                value.push('\\');
            }
            value.push(ch);
            escaped = false;
        } else {
            match ch {
                '"' => {
                    *text = body.get(offset + 1..).ok_or("Invalid quoted string")?;
                    return Ok(value);
                }
                '\\' => escaped = true,
                _ => value.push(ch),
            }
        }
    }
    Err("Unclosed quoted string".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(name: &str, settings: &str) -> String {
        format!(
            r#"Sidecar = {{ Source = {{ Items = {{
                {{ Name = "{name}", Settings = {{ {settings} }} }},
            }} }} }}"#
        )
    }

    fn parse_settings(settings: &str) -> Result<Option<EditorCrop>, String> {
        let text = document("Photo.tif", settings);
        parse_editor_crop(&text, OsStr::new("Photo.tif"))
    }

    #[test]
    fn first_exact_item_resolves_each_field_independently() {
        let text = r#"
            Sidecar = {
                Items = { { Name = "Photo.tif" } },
                Source = {
                    Settings = { Base = { CropActive = false } },
                    Items = {
                        {
                            Name = "photo.tif",
                            Other = { Name = "Photo.tif" },
                            Settings = { Base = { CropActive = false } },
                        },
                        {
                            Name = "Photo.tif",
                            Note = "Braces }, { and an escaped quote \" and comma,",
                            Settings = {
                                Base = {
                                    CropActive = true,
                                    CropRect = "replaced",
                                    KeystoningHorizonActive = true,
                                    KeystoningHorizon = -11.5,
                                    Other = { CropActive = false },
                                }
                                ,
                                Overrides = {
                                    CropRect = {
                                        0.1,
                                        0.2,
                                        0.5,
                                        0.6,
                                    }
                                    ,
                                    KeystoningHorizon = -3.25,
                                },
                            },
                        },
                        {
                            Name = "Photo.tif",
                            Settings = { Base = { CropActive = false } },
                        },
                    },
                },
            },
        "#;
        let expected = Ok(Some(EditorCrop {
            rect: [0.1, 0.2, 0.5, 0.6],
            horizon_degrees: -3.25,
        }));
        let name = OsStr::new("Photo.tif");
        assert_eq!(parse_editor_crop(text, name), expected);
        assert_eq!(
            parse_editor_crop(&text.replace('\n', "\r\n"), name),
            expected
        );
        assert_eq!(parse_editor_crop(text, OsStr::new("Other.tif")), Ok(None));
    }

    #[test]
    fn no_saved_crop_skips_inapplicable_values() {
        for settings in [
            "",
            "Base = { CropActive = false, CropRect = wrong }",
            "Base = { CropRect = { 0, 0, 1, 1 } }",
            "Base = { CropActive = true, CropRect = { 0, 0, 1, 1 },
                      KeystoningHorizonActive = wrong }",
            "Base = { CropActive = wrong }, Overrides = { CropActive = false }",
        ] {
            assert_eq!(parse_settings(settings), Ok(None), "{settings}");
        }
    }

    #[test]
    fn crop_can_touch_both_boundaries_and_inactive_horizon_is_zero() {
        for horizon in [
            "",
            ", KeystoningHorizonActive = false, KeystoningHorizon = wrong",
        ] {
            let settings = format!(
                "Base = {{ CropActive = true, CropRect = {{ 0.25, 0.5, 0.75, 0.5 }} {horizon} }}"
            );
            assert_eq!(
                parse_settings(&settings),
                Ok(Some(EditorCrop {
                    rect: [0.25, 0.5, 0.75, 0.5],
                    horizon_degrees: 0.0,
                }))
            );
        }
    }

    #[test]
    fn malformed_structure_is_reported_even_after_a_matching_item() {
        let valid = document("Photo.tif", "Base = { CropActive = false }");
        for text in [
            format!("{valid}, Other = {{"),
            format!("{valid} }}"),
            format!("{valid}, Other = \"unterminated"),
            "Sidecar = { Source = { Items = { { Name = } } } }".into(),
        ] {
            assert!(parse_editor_crop(&text, OsStr::new("Photo.tif")).is_err());
            assert!(parse_editor_crop(&text, OsStr::new("Other.tif")).is_err());
        }
    }

    #[test]
    fn unnamed_scalars_in_items_are_malformed_even_after_a_matching_item() {
        for text in [
            "Sidecar = { Source = { Items = { 42 } } }",
            r#"Sidecar = { Source = { Items = {
                { Name = "Photo.tif", Settings = { Base = { CropActive = false } } },
                "not an item",
            } } }"#,
        ] {
            assert!(parse_editor_crop(text, OsStr::new("Photo.tif")).is_err());
        }
    }

    #[test]
    fn malformed_effective_flags_and_missing_values_are_errors() {
        for values in [
            "CropActive = wrong",
            "CropActive = wrong, CropRect = { 0, 0, 1, 1 }",
            "CropActive = \"true\", CropRect = { 0, 0, 0.5, 0.5 }",
            "CropRect = { 0, 0, 0.5, 0.5 }",
            "CropActive = true",
            "CropActive = true, CropRect = { 0, 0, 0.5, 0.5 }, KeystoningHorizonActive = wrong",
            "CropActive = true, CropRect = { 0, 0, 0.5, 0.5 }, KeystoningHorizonActive = true",
            "CropActive = true, CropRect = { 0, 0, 0.5, 0.5 }, KeystoningHorizonActive = true,
             KeystoningHorizon = NaN",
            "CropActive = true, CropRect = { 0, 0, 0.5, 0.5 }, KeystoningHorizonActive = true,
             KeystoningHorizon = \"-2.5\"",
        ] {
            assert!(
                parse_settings(&format!("Base = {{ {values} }}")).is_err(),
                "{values}"
            );
        }
        assert!(
            parse_settings(
                "Base = { CropActive = true, CropRect = { 0, 0, 0.5, 0.5 } },
             Overrides = { CropActive = invalid }"
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_rectangles_are_errors() {
        for rect in [
            "0.5",
            "{ 0, 0, 0.5 }",
            "{ 0, 0, 0.5, 0.5, 1 }",
            "{ 0, 0, 0.5, \"0.5\" }",
            "{ 0, 0, 0.5, height = 0.5 }",
            "{ 0, 0, NaN, 0.5 }",
            "{ 0, 0, 0.5, 1e999 }",
            "{ -0.1, 0, 0.5, 0.5 }",
            "{ 0, 0, 0.5, 1.1 }",
            "{ 0, 0, 0, 0.5 }",
            "{ 0, 0, 0.5, 0 }",
            "{ 0.8, 0, 0.5, 0.5 }",
            "{ 0, 0.8, 0.5, 0.5 }",
        ] {
            let settings = format!("Base = {{ CropActive = true, CropRect = {rect} }}");
            assert!(parse_settings(&settings).is_err(), "{rect}");
        }
    }

    #[test]
    fn rounding_is_accepted_and_exact_boundaries_are_preserved() {
        for (start, size, expected_start, expected_size) in [
            ("0.5", "0.5000000000000001", 0.5, 0.5000000000000001),
            ("0.5", "0.500000000001", 0.5, 0.5),
            ("1e-20", "1", 1e-20, 1.0),
            ("-1e-12", "0.5", 0.0, 0.5),
            ("0", "1", 0.0, 1.0),
        ] {
            for (rect, expected) in [
                (
                    format!("{{ {start}, 0, {size}, 0.5 }}"),
                    [expected_start, 0.0, expected_size, 0.5],
                ),
                (
                    format!("{{ 0, {start}, 0.5, {size} }}"),
                    [0.0, expected_start, 0.5, expected_size],
                ),
            ] {
                let settings = format!("Base = {{ CropActive = true, CropRect = {rect} }}");
                let crop = parse_settings(&settings).unwrap().unwrap();
                let [left, top, width, height] = crop.rect;
                assert!(left >= 0.0 && left + width <= 1.0, "{rect}");
                assert!(top >= 0.0 && top + height <= 1.0, "{rect}");
                assert_eq!(
                    crop.rect.map(f64::to_bits),
                    expected.map(f64::to_bits),
                    "{rect}"
                );
            }
        }
        for (rect, expected) in [
            ("{ 0.1, 0.8, 0.9, 0.2 }", [0.1, 0.8, 0.9, 0.2]),
            ("{ +01e-1, 8E-1, .90, 2e-1 }", [0.1, 0.8, 0.9, 0.2]),
            ("{ 0.8, 0.1, 0.2, 0.9 }", [0.8, 0.1, 0.2, 0.9]),
            ("{ 8E-1, +01e-1, 2e-1, .90 }", [0.8, 0.1, 0.2, 0.9]),
        ] {
            let settings = format!("Base = {{ CropActive = true, CropRect = {rect} }}");
            let crop = parse_settings(&settings).unwrap().unwrap();
            assert_eq!(
                crop.rect.map(f64::to_bits),
                expected.map(f64::to_bits),
                "{rect}"
            );
        }
    }

    #[test]
    fn rejects_rectangles_outside_tolerance_or_without_area_after_clamping() {
        for (start, size, error) in [
            ("1", "1.00000001e-9", RECT_AREA_ERROR),
            ("0.5", "0.500001", RECT_AREA_ERROR),
            ("-1e-6", "0.5", "Expected a CropRect number between 0 and 1"),
            ("0", "1e-12", RECT_AREA_ERROR),
        ] {
            for rect in [
                format!("{{ {start}, 0, {size}, 0.5 }}"),
                format!("{{ 0, {start}, 0.5, {size} }}"),
            ] {
                let settings = format!("Base = {{ CropActive = true, CropRect = {rect} }}");
                assert_eq!(parse_settings(&settings), Err(error.into()), "{rect}");
            }
        }
    }

    #[test]
    fn full_frame_within_tolerance_skips_an_active_horizon() {
        let settings = |rect| {
            format!(
                "Base = {{ CropActive = true, CropRect = {rect},
                           KeystoningHorizonActive = true, KeystoningHorizon = -3.25 }}"
            )
        };
        for rect in [
            "{ 0, 0, 1, 1 }",
            "{ -0, 0.0, 10e-1, 1.00 }",
            "{ 0.0, -0, 1.00, 10e-1 }",
            "{ 0, 0, 0.99999999999999999, 1 }",
            "{ 0, 0, 1, 0.99999999999999999 }",
            "{ 1e-12, 0, 1, 1 }",
            "{ 0, 1e-12, 1, 1 }",
        ] {
            assert_eq!(parse_settings(&settings(rect)), Ok(None), "{rect}");
        }
        for (rect, expected) in [
            ("{ 0, 0, 0.999999, 1 }", [0.0, 0.0, 0.999999, 1.0]),
            ("{ 0, 0, 1, 0.999999 }", [0.0, 0.0, 1.0, 0.999999]),
        ] {
            assert_eq!(
                parse_settings(&settings(rect)),
                Ok(Some(EditorCrop {
                    rect: expected,
                    horizon_degrees: -3.25,
                })),
                "{rect}"
            );
        }
    }

    #[test]
    fn reads_only_the_full_name_sibling_and_reports_read_errors() {
        struct TempDir(std::path::PathBuf);
        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let folder = TempDir(std::env::temp_dir().join(format!(
            "rawstride-metadata-editor-crop-{}",
            std::process::id()
        )));
        fs::create_dir(&folder.0).unwrap();
        let image = folder.0.join("Blå fågel.tif");
        let sidecar = folder.0.join("Blå fågel.tif.dop");
        let text = document(
            "Blå fågel.tif",
            "Base = { CropActive = true, CropRect = { 0, 0, 0.5, 0.5 } }",
        );
        fs::write(image.with_extension("dop"), &text).unwrap();
        assert_eq!(read_editor_crop(&image), Ok(None));
        fs::write(&sidecar, &text).unwrap();
        assert_eq!(
            read_editor_crop(&image),
            Ok(Some(EditorCrop {
                rect: [0.0, 0.0, 0.5, 0.5],
                horizon_degrees: 0.0,
            }))
        );
        fs::write(&sidecar, [0xff]).unwrap();
        assert!(read_editor_crop(&image).is_err());
        fs::remove_file(&sidecar).unwrap();
        fs::create_dir(&sidecar).unwrap();
        assert!(read_editor_crop(&image).is_err());
    }
}
