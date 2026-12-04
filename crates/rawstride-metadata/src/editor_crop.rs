//! Read-only crop settings from an editor's adjacent DOP file (ADR 0027 W10).

use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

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
    let [left, top, width, height] = read_rect(&document, rect)?;
    if left.is_zero() && top.is_zero() && width.is_one() && height.is_one() {
        return Ok(None);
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
        rect: [left.value, top.value, width.value, height.value],
        horizon_degrees,
    }))
}

fn read_rect<'text>(
    document: &Document<'text>,
    value: Option<&Value<'text>>,
) -> Result<[CropFraction<'text>; 4], String> {
    let Some([left, top, width, height]) = value.and_then(|value| block(document, value)) else {
        return Err("Expected four CropRect numbers".into());
    };
    let fraction = |entry: &Entry<'text>| {
        match entry {
            Entry {
                key: None,
                value: Value::Atom(text),
            } => CropFraction::parse(text),
            _ => None,
        }
        .ok_or("Expected a CropRect number between 0 and 1")
    };
    let (left, top, width, height) = (
        fraction(left)?,
        fraction(top)?,
        fraction(width)?,
        fraction(height)?,
    );
    if !left.fits_with(&width) || !top.fits_with(&height) {
        return Err("CropRect must have positive area and stay within the image envelope".into());
    }
    Ok([left, top, width, height])
}

struct CropFraction<'text> {
    value: f64,
    significant_digits: &'text str,
    integer_places: i128,
}

impl<'text> CropFraction<'text> {
    fn parse(text: &'text str) -> Option<Self> {
        let value = text.parse::<f64>().ok()?;
        if !(0.0..=1.0).contains(&value) {
            return None;
        }
        let unsigned = text.trim_start_matches(['+', '-']);
        let (mantissa, exponent) = unsigned.split_once(['e', 'E']).unwrap_or((unsigned, "0"));
        let significant_digits = mantissa.trim_start_matches(['0', '.']);
        if significant_digits.is_empty() {
            return Some(Self {
                value,
                significant_digits,
                integer_places: 0,
            });
        }
        if text.starts_with('-') {
            return None;
        }
        // An exponent outside i64 cannot be brought back into range by the mantissa's length.
        let exponent = exponent.parse::<i64>().unwrap_or_else(|_| {
            if exponent.starts_with('-') {
                i64::MIN
            } else {
                i64::MAX
            }
        });
        let point = mantissa.find('.').unwrap_or(mantissa.len());
        let leading_zeros = mantissa
            .bytes()
            .filter(|&byte| byte != b'.')
            .take_while(|&byte| byte == b'0')
            .count();
        let integer_places = point as i128 - leading_zeros as i128 + i128::from(exponent);
        if integer_places > 0
            && (integer_places != 1 || significant_digits.trim_end_matches(['0', '.']) != "1")
        {
            return None;
        }
        Some(Self {
            value,
            significant_digits,
            integer_places,
        })
    }

    fn fractional_digits(&self) -> impl Iterator<Item = u8> + '_ {
        let padding = usize::try_from(-self.integer_places).unwrap_or(usize::MAX);
        std::iter::repeat_n(0, padding).chain(
            self.significant_digits
                .bytes()
                .filter(|&byte| byte != b'.')
                .map(|byte| byte - b'0'),
        )
    }

    fn is_zero(&self) -> bool {
        self.significant_digits.is_empty()
    }

    fn is_one(&self) -> bool {
        self.integer_places == 1
    }

    fn fits_with(&self, size: &Self) -> bool {
        if size.value == 0.0 || self.is_one() {
            return false;
        }
        if size.is_one() {
            return self.is_zero();
        }

        // Use the decimal digits from the file. A float sum can round an overrun
        // to 1, and an exact decimal boundary such as 0.1 + 0.9 must still fit.
        let mut start = self.fractional_digits();
        let mut extent = size.fractional_digits();
        // A sum of 9 keeps the edge undecided. At the first other digit, 10
        // reaches the edge exactly if every remaining digit is zero.
        while let Some(extent_digit) = extent.next() {
            match start.next().unwrap_or(0) + extent_digit {
                0..=8 => return true,
                9 => (),
                10 => return start.all(|digit| digit == 0) && extent.all(|digit| digit == 0),
                _ => return false,
            }
        }
        true
    }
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
    fn a_full_axis_cannot_start_at_a_positive_offset() {
        for rect in ["{ 1e-20, 0, 1, 0.5 }", "{ 0, 1e-20, 0.5, 1 }"] {
            let settings = format!("Base = {{ CropActive = true, CropRect = {rect} }}");
            assert!(parse_settings(&settings).is_err(), "{rect}");
        }
        assert_eq!(
            parse_settings("Base = { CropActive = true, CropRect = { 0, 0, 1, 0.5 } }"),
            Ok(Some(EditorCrop {
                rect: [0.0, 0.0, 1.0, 0.5],
                horizon_degrees: 0.0,
            }))
        );
    }

    #[test]
    fn a_partial_axis_cannot_overrun_by_an_amount_that_rounds_away() {
        for rect in [
            "{ 0.5, 0, 0.5000000000000001, 0.5 }",
            "{ 0, 0.5, 0.5, 0.5000000000000001 }",
            "{ 0.5, 0, 0.50000000000000001, 0.5 }",
        ] {
            let settings = format!("Base = {{ CropActive = true, CropRect = {rect} }}");
            assert!(parse_settings(&settings).is_err(), "{rect}");
        }
        for rect in [
            "{ 0.1, 0.8, 0.9, 0.2 }",
            "{ +01e-1, 8E-1, .90, 2e-1 }",
            "{ 0.1, 0.80, 0.90, 0.20 }",
        ] {
            let settings = format!("Base = {{ CropActive = true, CropRect = {rect} }}");
            assert_eq!(
                parse_settings(&settings),
                Ok(Some(EditorCrop {
                    rect: [0.1, 0.8, 0.9, 0.2],
                    horizon_degrees: 0.0
                })),
                "{rect}"
            );
        }
    }

    #[test]
    fn only_an_exact_full_frame_skips_an_active_horizon() {
        let settings = |rect| {
            format!(
                "Base = {{ CropActive = true, CropRect = {rect},
                           KeystoningHorizonActive = true, KeystoningHorizon = -3.25 }}"
            )
        };
        assert_eq!(parse_settings(&settings("{ 0, 0, 1, 1 }")), Ok(None));
        assert_eq!(
            parse_settings(&settings("{ -0, 0.0, 10e-1, 1.00 }")),
            Ok(None)
        );
        for rect in [
            "{ 0, 0, 0.99999999999999999, 1 }",
            "{ 0, 0, 1, 0.99999999999999999 }",
        ] {
            assert_eq!(
                parse_settings(&settings(rect)),
                Ok(Some(EditorCrop {
                    rect: [0.0, 0.0, 1.0, 1.0],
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
