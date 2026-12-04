use std::path::PathBuf;

/// A relative name pattern for an editor output (ADR 0029 §2.1.1, T409).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamePattern {
    /// Literal subfolder names, outermost first (ADR 0029 §2.1.1, T409).
    pub folders: Vec<String>,
    /// The file name template as parsed (ADR 0029 §2.1.1, T409).
    pub template: String,
}

/// The first validation error in a name pattern (ADR 0029 §2.1.1, T409).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternError {
    /// The trimmed pattern is empty (ADR 0029 §2.1.1, T409).
    Empty,
    /// A path component is empty (ADR 0029 §2.1.1, T409).
    EmptyPart,
    /// A component has a forbidden character or ending (ADR 0029 §2.1.1, T409).
    ForbiddenCharacter,
    /// A subfolder uses a dot component or a brace (ADR 0029 §2.1.1, T409).
    BadFolderName,
    /// The pattern directly names the image (ADR 0029 §2.1.1, T409).
    NamesTheImage,
    /// A placeholder is unknown or a brace is unmatched (ADR 0029 §2.1.1, T409).
    BadPlaceholder,
    /// The template lacks both file and base placeholders (ADR 0029 §2.1.1, T409).
    NoFileOrBase,
}

impl NamePattern {
    /// Validates a pattern in error precedence order (ADR 0029 §2.1.1, T409).
    pub fn parse(text: &str) -> Result<Self, PatternError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(PatternError::Empty);
        }
        let parts: Vec<_> = text.split(['\\', '/']).collect();
        if parts.contains(&"") {
            return Err(PatternError::EmptyPart);
        }
        if parts.iter().any(|part| {
            part.chars().any(|ch| ch < '\u{20}')
                || part.contains(['<', '>', ':', '"', '|', '?', '*'])
                || part.starts_with(' ')
                || part.ends_with(' ')
                || (part.ends_with('.') && !matches!(*part, "." | ".."))
        }) {
            return Err(PatternError::ForbiddenCharacter);
        }
        let Some((&template, folders)) = parts.split_last() else {
            return Err(PatternError::Empty);
        };
        if folders
            .iter()
            .any(|folder| matches!(*folder, "." | "..") || folder.contains(['{', '}']))
        {
            return Err(PatternError::BadFolderName);
        }
        if folders.is_empty()
            && (template.eq_ignore_ascii_case("{file}")
                || template.eq_ignore_ascii_case("{base}.{ext}"))
        {
            return Err(PatternError::NamesTheImage);
        }

        let mut has_file_or_base = false;
        // Each chunk is literal text followed by one placeholder, or the final literal text.
        for chunk in template.split_inclusive('}') {
            match chunk.split_once('{') {
                Some((_, "file}" | "base}")) => has_file_or_base = true,
                Some((_, "ext}")) => {}
                None if !chunk.ends_with('}') => {}
                _ => return Err(PatternError::BadPlaceholder),
            }
        }
        if !has_file_or_base {
            return Err(PatternError::NoFileOrBase);
        }
        Ok(Self {
            folders: folders.iter().map(|name| (*name).to_owned()).collect(),
            template: template.to_owned(),
        })
    }

    /// Writes the pattern with backslash separators (ADR 0029 §2.1.1, T409).
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for folder in &self.folders {
            text.push_str(folder);
            text.push('\\');
        }
        text.push_str(&self.template);
        text
    }

    /// Fills the template from an image file name (ADR 0029 §2.1.1, T409).
    pub fn fill(&self, image_name: &str) -> PathBuf {
        let (base, ext) = image_name.rsplit_once('.').unwrap_or((image_name, ""));
        let mut name = String::new();
        for chunk in self.template.split_inclusive('}') {
            let (literal, value) = match chunk.split_once('{') {
                Some((literal, "file}")) => (literal, image_name),
                Some((literal, "base}")) => (literal, base),
                Some((literal, "ext}")) => (literal, ext),
                _ => (chunk, ""),
            };
            name.push_str(literal);
            name.push_str(value);
        }
        let mut path: PathBuf = self.folders.iter().collect();
        path.push(name);
        path
    }

    /// Returns a simple companion suffix in lower case (ADR 0029 §2.1.1, T409).
    pub fn companion_suffix(&self) -> Option<String> {
        if !self.folders.is_empty() {
            return None;
        }
        let suffix = self
            .template
            .strip_prefix("{file}.")
            .or_else(|| self.template.strip_prefix("{base}."))?;
        if suffix.is_empty() || suffix.contains(['{', '}', '.', ',', '/', '\\', ':', ' ']) {
            return None;
        }
        Some(suffix.to_lowercase())
    }
}

/// An editing program's optional output patterns (ADR 0029 §2.1.1, T409).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorProfile {
    /// The edit file rule (ADR 0029 §2.1.1, T409).
    pub edit_file: Option<NamePattern>,
    /// The export rule (ADR 0029 §2.1.1, T409).
    pub export: Option<NamePattern>,
}

impl EditorProfile {
    /// Reports whether either rule is present (ADR 0029 §2.1.1, T409).
    pub fn is_active(&self) -> bool {
        self.edit_file.is_some() || self.export.is_some()
    }

    /// Returns the edit file rule's companion suffix (ADR 0029 §2.1.1, T409).
    pub fn companion_suffix(&self) -> Option<String> {
        self.edit_file.as_ref()?.companion_suffix()
    }
}

/// Supplies the patterns for DxO PhotoLab output files (ADR 0029 §2.1.1, T409).
pub fn dxo_photolab_profile() -> EditorProfile {
    EditorProfile {
        edit_file: NamePattern::parse("{file}.dop").ok(),
        export: NamePattern::parse("{base}_DxO.jpg").ok(),
    }
}

/// The two editor profile fields as typed in Settings (ADR 0029 §2.1.2, T411).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileTexts {
    /// The Edit File field (ADR 0029 §2.1.2, T411).
    pub edit_file: String,
    /// The Export field (ADR 0029 §2.1.2, T411).
    pub export: String,
}

impl ProfileTexts {
    /// Shows each rule in its canonical form (ADR 0029 §2.1.2, T411).
    pub fn from_profile(profile: &EditorProfile) -> Self {
        Self {
            edit_file: profile
                .edit_file
                .as_ref()
                .map_or_else(String::new, NamePattern::to_text),
            export: profile
                .export
                .as_ref()
                .map_or_else(String::new, NamePattern::to_text),
        }
    }

    /// Supplies the fields for the DxO PhotoLab profile (ADR 0029 §2.1.2, T411).
    pub fn dxo_photolab() -> Self {
        Self::from_profile(&dxo_photolab_profile())
    }

    /// Parses one field, treating blank text as an absent rule (ADR 0029 §2.1.2, T411).
    pub fn check(text: &str) -> Result<Option<NamePattern>, PatternError> {
        if text.trim().is_empty() {
            Ok(None)
        } else {
            NamePattern::parse(text).map(Some)
        }
    }

    /// Parses the Edit File field before the Export field (ADR 0029 §2.1.2, T411).
    pub fn profile(&self) -> Result<EditorProfile, PatternError> {
        Ok(EditorProfile {
            edit_file: Self::check(&self.edit_file)?,
            export: Self::check(&self.export)?,
        })
    }

    /// Compares the parsed rules with the DxO PhotoLab profile (ADR 0029 §2.1.2, T411).
    pub fn is_dxo_photolab(&self) -> bool {
        self.profile() == Ok(dxo_photolab_profile())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn profile_fields_show_canonical_rules() {
        let fields = ProfileTexts::from_profile(&dxo_photolab_profile());
        assert_eq!(fields.edit_file, "{file}.dop");
        assert_eq!(fields.export, "{base}_DxO.jpg");
        assert_eq!(
            ProfileTexts::from_profile(&EditorProfile::default()),
            ProfileTexts::default()
        );
    }

    #[test]
    fn profile_field_check_accepts_blanks_and_normalizes_paths() {
        assert_eq!(ProfileTexts::check(""), Ok(None));
        assert_eq!(ProfileTexts::check("   "), Ok(None));
        assert_eq!(
            ProfileTexts::check("{name}.dop"),
            Err(PatternError::BadPlaceholder)
        );
        assert_eq!(
            ProfileTexts::check("Exports/{base}.jpg")
                .unwrap()
                .unwrap()
                .to_text(),
            r"Exports\{base}.jpg"
        );
    }

    #[test]
    fn profile_fields_parse_optional_rules_in_field_order() {
        assert_eq!(
            ProfileTexts::default().profile(),
            Ok(EditorProfile::default())
        );
        assert_eq!(
            ProfileTexts {
                edit_file: String::new(),
                export: "{base}.jpg".into()
            }
            .profile(),
            Ok(EditorProfile {
                edit_file: None,
                export: Some(NamePattern::parse("{base}.jpg").unwrap())
            }),
        );
        assert_eq!(
            ProfileTexts {
                edit_file: "{name}.dop".into(),
                export: "_DxO.jpg".into()
            }
            .profile(),
            Err(PatternError::BadPlaceholder),
        );
    }

    #[test]
    fn dxo_profile_matching_uses_both_parsed_fields() {
        let dxo = ProfileTexts::dxo_photolab();
        assert!(dxo.is_dxo_photolab());
        assert!(
            ProfileTexts {
                edit_file: " {file}.dop ".into(),
                ..dxo.clone()
            }
            .is_dxo_photolab()
        );
        for edit_file in ["{file}.xmp", ""] {
            assert!(
                !ProfileTexts {
                    edit_file: edit_file.into(),
                    ..dxo.clone()
                }
                .is_dxo_photolab()
            );
        }
        for export in ["{base}.jpg", ""] {
            assert!(
                !ProfileTexts {
                    export: export.into(),
                    ..dxo.clone()
                }
                .is_dxo_photolab()
            );
        }
    }

    #[test]
    fn profile_fields_round_trip() {
        for profile in [
            dxo_photolab_profile(),
            EditorProfile {
                edit_file: None,
                export: Some(NamePattern::parse("Exports/{base}.jpg").unwrap()),
            },
            EditorProfile::default(),
        ] {
            assert_eq!(ProfileTexts::from_profile(&profile).profile(), Ok(profile));
        }
    }

    #[test]
    fn accepted_patterns_round_trip() {
        for (text, canonical) in [
            ("{file}.dop", "{file}.dop"),
            ("{base}_DxO.jpg", "{base}_DxO.jpg"),
            ("{base}.{ext}.xmp", "{base}.{ext}.xmp"),
            (r"Exports\{base}.jpg", r"Exports\{base}.jpg"),
            ("Exports/Web/{base}.jpg", r"Exports\Web\{base}.jpg"),
            ("  {file}.dop  ", "{file}.dop"),
            (r"Exports\{file}", r"Exports\{file}"),
        ] {
            let pattern = NamePattern::parse(text).unwrap();
            assert_eq!(pattern.to_text(), canonical);
            assert_eq!(NamePattern::parse(&pattern.to_text()), Ok(pattern));
        }
    }

    #[test]
    fn invalid_patterns_report_the_first_error() {
        use PatternError::*;
        for (text, error) in [
            ("", Empty),
            ("   ", Empty),
            (r"a\\{file}.x", EmptyPart),
            (r"\{file}.x", EmptyPart),
            (r"Exports\", EmptyPart),
            (r"C:\x\{file}.dop", ForbiddenCharacter),
            ("{file}.d?p", ForbiddenCharacter),
            ("{file}.dop\nmore", ForbiddenCharacter),
            (r"Exports \{file}.dop", ForbiddenCharacter),
            ("{file}.", ForbiddenCharacter),
            (r"..\{file}.dop", BadFolderName),
            (r".\{file}.dop", BadFolderName),
            (r"a{b\{file}.dop", BadFolderName),
            ("{file}", NamesTheImage),
            ("{base}.{ext}", NamesTheImage),
            ("{BASE}.{EXT}", NamesTheImage),
            ("{name}.dop", BadPlaceholder),
            ("{file.dop", BadPlaceholder),
            ("{file}}.dop", BadPlaceholder),
            ("{FILE}.dop", BadPlaceholder),
            ("_DxO.jpg", NoFileOrBase),
            ("{ext}.jpg", NoFileOrBase),
            ("C://{name}", EmptyPart),
            ("../{file}.?", ForbiddenCharacter),
            ("../{name}", BadFolderName),
            ("{ext}{name}", BadPlaceholder),
        ] {
            assert_eq!(NamePattern::parse(text), Err(error), "{text:?}");
        }
    }

    #[test]
    fn fills_from_the_last_dot_and_keeps_inserted_text_literal() {
        let edit = NamePattern::parse("{file}.dop").unwrap();
        assert_eq!(edit.fill("IMG_1.ARW"), Path::new("IMG_1.ARW.dop"));
        let export = NamePattern::parse("{base}_{ext}.jpg").unwrap();
        for (image, name) in [
            ("a.b.NEF", "a.b_NEF.jpg"),
            ("README", "README_.jpg"),
            (".hidden", "_hidden.jpg"),
            ("a.", "a_.jpg"),
            ("a{ext}.ARW", "a{ext}_ARW.jpg"),
        ] {
            assert_eq!(export.fill(image), Path::new(name));
        }
        let in_folder = NamePattern::parse(r"Exports\{base}.jpg").unwrap();
        assert_eq!(
            in_folder.fill("IMG_1.ARW"),
            Path::new("Exports").join("IMG_1.jpg")
        );
    }

    #[test]
    fn only_simple_adjacent_patterns_give_companion_suffixes() {
        for (text, expected) in [
            ("{file}.dop", Some("dop")),
            ("{base}.DOP", Some("dop")),
            ("{base}_DxO.jpg", None),
            (r"Edits\{file}.dop", None),
            ("{file}.dop.bak", None),
            ("{file}.a,b", None),
            ("{file}.{ext}", None),
            ("{file}.a b", None),
        ] {
            let pattern = NamePattern::parse(text).unwrap();
            assert_eq!(pattern.companion_suffix().as_deref(), expected, "{text}");
        }
    }

    #[test]
    fn profile_uses_either_rule_for_activity_and_only_edit_for_suffix() {
        let empty = EditorProfile::default();
        assert!(!empty.is_active());
        assert_eq!(empty.companion_suffix(), None);
        let export_only = EditorProfile {
            export: Some(NamePattern::parse("{base}.jpg").unwrap()),
            ..EditorProfile::default()
        };
        assert!(export_only.is_active());
        assert_eq!(export_only.companion_suffix(), None);
        let shipped = dxo_photolab_profile();
        assert!(shipped.is_active());
        assert_eq!(shipped.companion_suffix().as_deref(), Some("dop"));
        assert_eq!(
            shipped.edit_file,
            Some(NamePattern::parse("{file}.dop").unwrap())
        );
        assert_eq!(
            shipped.export,
            Some(NamePattern::parse("{base}_DxO.jpg").unwrap())
        );
    }
}
