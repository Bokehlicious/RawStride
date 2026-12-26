//! Smart collections beside settings.txt (ADR 0030 §5.10, K-Q184, K-Q187, K-Q208).
//!
//! The root holds last_id (including removed collections), collections and any future
//! data such as groups. IDs and numeric bounds are strings. Rules are tagged arrays
//! with exact lengths so an extra operand cannot silently lose its meaning.

use crate::catalog_volumes::moved_path;
use rawstride_catalog::Change;
use rawstride_core::{
    filter::{Condition, Field, Row},
    normalized_text,
    rating_filter::{LABEL_CHOICES, LabelChoice, LabelFilter, StarCondition, StarFilter},
    smart_collection::{Match, Rule, RuleSet},
};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const FILE: &str = "smart-collections.json";

pub fn smart_collections_path() -> Option<PathBuf> {
    crate::settings_path().map(|path| path.with_file_name(FILE))
}

#[derive(Debug)]
pub enum CollectionError {
    NoLocalAppData,
    Read(io::Error),
    EmptyFile,
    Json(serde_json::Error),
    InvalidFile,
    InvalidId,
    DuplicateId,
    InvalidName,
    EmptyName,
    NameInUse,
    UnknownId,
    Unavailable,
    InvalidStars,
    IdExhausted,
    FileChanged,
    CannotCompare(io::Error),
    Save(io::Error),
    Closed,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct CollectionId(u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmartCollection {
    id: CollectionId,
    name: String,
    // Keep an unreadable collection whole, including fields beside its rules.
    rules: Result<RuleSet, Value>,
}

impl SmartCollection {
    pub fn id(&self) -> CollectionId {
        self.id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn rules(&self) -> Option<&RuleSet> {
        self.rules.as_ref().ok()
    }

    /// Moves the collection's Folder rules as `followed_place` says; whether one was moved.
    pub fn follow(&mut self, change: &Change) -> bool {
        let Ok(set) = &self.rules else {
            return false;
        };
        let mut moved = false;
        let rules = set
            .rules()
            .iter()
            .map(|rule| {
                let followed = followed_rule(rule, change);
                moved |= followed.is_some();
                followed.unwrap_or_else(|| rule.clone())
            })
            .collect();
        match RuleSet::new(set.mode(), rules) {
            Ok(rules) if moved => self.rules = Ok(rules),
            _ => return false,
        }
        true
    }

    fn encode(&self) -> Value {
        let set = match &self.rules {
            Ok(set) => set,
            Err(raw) => return raw.clone(),
        };
        let mode = match set.mode() {
            Match::All => "all",
            Match::Any => "any",
            Match::None => "none",
        };
        let rules: Vec<_> = set.rules().iter().map(encode_rule).collect();
        json!({"id": self.id.0.to_string(), "name": self.name, "mode": mode, "rules": rules})
    }
}

/// The disk and folder of a Folder rule once the catalog has made `change`; `None` when that does
/// not move the folder (ADR 0030 K-Q207, K-Q211).
pub fn followed_place(volume_key: &str, folder: &str, change: &Change) -> Option<(String, String)> {
    let (key, path) = match change {
        Change::FollowFolderMove {
            volume_key: on,
            from,
            to,
        }
        | Change::MoveFolder {
            volume_key: on,
            from,
            to,
        } if on == volume_key => (on, moved_path(folder, from, to)?),
        Change::MoveVolume { from, to, .. } if from == volume_key => (to, folder.to_owned()),
        _ => return None,
    };
    ((key.as_str(), path.as_str()) != (volume_key, folder)).then(|| (key.clone(), path))
}

/// `followed_place` of a rule; `None` for a rule it does not move.
pub fn followed_rule(rule: &Rule, change: &Change) -> Option<Rule> {
    let Rule::Folder { volume_key, folder } = rule else {
        return None;
    };
    let (volume_key, folder) = followed_place(volume_key, folder, change)?;
    Some(Rule::Folder { volume_key, folder })
}

#[derive(Debug)]
pub struct SmartCollections {
    path: PathBuf,
    previous: Option<Vec<u8>>,
    extra: Map<String, Value>,
    last_id: u64,
    entries: Vec<SmartCollection>,
    /// The collections whose folders have moved since the file was written, as it has them.
    unsaved: HashMap<CollectionId, SmartCollection>,
    closed: bool,
}

impl SmartCollections {
    /// An unsuccessful read yields no writable handle. Only a fresh open can retry.
    pub fn open(path: Option<PathBuf>) -> Result<Self, CollectionError> {
        let path = path.ok_or(CollectionError::NoLocalAppData)?;
        let previous = read(&path).map_err(CollectionError::Read)?;
        let mut list = Self {
            path,
            previous,
            extra: Map::new(),
            last_id: 0,
            entries: Vec::new(),
            unsaved: HashMap::new(),
            closed: false,
        };
        let Some(bytes) = &list.previous else {
            return Ok(list);
        };
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        if bytes.is_empty() {
            return Err(CollectionError::EmptyFile);
        }
        let Value::Object(mut root) = parse_file(bytes)? else {
            return Err(CollectionError::InvalidFile);
        };
        list.last_id = number(root.get("last_id")).ok_or(CollectionError::InvalidFile)?;
        root.remove("last_id");
        let Some(Value::Array(entries)) = root.remove("collections") else {
            return Err(CollectionError::InvalidFile);
        };
        list.extra = root;
        let mut ids = HashSet::new();
        for entry in entries {
            let id = number(entry.get("id"))
                .filter(|id| (1..=list.last_id).contains(id))
                .ok_or(CollectionError::InvalidId)?;
            if !ids.insert(id) {
                return Err(CollectionError::DuplicateId);
            }
            let name = entry
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or(CollectionError::InvalidName)?
                .to_owned();
            list.entries.push(SmartCollection {
                id: CollectionId(id),
                name,
                rules: decode_set(&entry).ok_or(entry),
            });
        }
        Ok(list)
    }

    pub fn collections(&self) -> &[SmartCollection] {
        &self.entries
    }

    pub fn close(&mut self) {
        self.closed = true;
        self.entries.clear();
        self.unsaved.clear();
        self.previous = None;
        self.extra.clear();
    }

    /// Moves the Folder rules of every collection as the catalog has made `change`, in memory only,
    /// and gives the names of the collections it moved. The next save writes the new places too.
    pub fn follow(&mut self, change: &Change) -> Vec<String> {
        let mut names = Vec::new();
        for entry in &mut self.entries {
            let before = entry.clone();
            if !entry.follow(change) {
                continue;
            }
            names.push(entry.name.clone());
            let id = entry.id;
            if self.unsaved.entry(id).or_insert(before) == entry {
                // Back where the file has it.
                self.unsaved.remove(&id);
            }
        }
        names
    }

    /// The names of the collections whose folders' new places are not in the file.
    pub fn unsaved_names(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|entry| self.unsaved.contains_key(&entry.id))
            .map(|entry| entry.name.clone())
            .collect()
    }

    /// Writes the places that `follow` gave; nothing when the file has them all.
    pub fn save_followed(&mut self) -> Result<(), CollectionError> {
        if self.unsaved.is_empty() {
            return Ok(());
        }
        self.save(self.entries.clone(), self.last_id)
    }

    fn check_open(&self) -> Result<(), CollectionError> {
        if self.closed {
            Err(CollectionError::Closed)
        } else {
            Ok(())
        }
    }

    fn checked(
        &self,
        id: CollectionId,
        name: &str,
        rules: RuleSet,
    ) -> Result<SmartCollection, CollectionError> {
        let name = checked_name(&self.entries, Some(id), name)?;
        if rules.rules().iter().any(
            |rule| matches!(rule, Rule::Rating(StarFilter::Stars(n), _) if !(1..=5).contains(n)),
        ) {
            return Err(CollectionError::InvalidStars);
        }
        Ok(SmartCollection {
            id,
            name: name.to_owned(),
            rules: Ok(rules),
        })
    }

    pub fn add(&mut self, name: &str, rules: RuleSet) -> Result<CollectionId, CollectionError> {
        self.check_open()?;
        let next = self
            .last_id
            .checked_add(1)
            .ok_or(CollectionError::IdExhausted)?;
        let id = CollectionId(next);
        let mut entries = self.entries.clone();
        entries.push(self.checked(id, name, rules)?);
        self.save(entries, next)?;
        Ok(id)
    }

    pub fn change(
        &mut self,
        id: CollectionId,
        name: &str,
        rules: RuleSet,
    ) -> Result<(), CollectionError> {
        self.check_open()?;
        let mut entries = self.entries.clone();
        let entry = entries
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(CollectionError::UnknownId)?;
        if entry.rules.is_err() {
            return Err(CollectionError::Unavailable);
        }
        *entry = self.checked(id, name, rules)?;
        self.save(entries, self.last_id)
    }

    pub fn remove(&mut self, id: CollectionId) -> Result<(), CollectionError> {
        self.check_open()?;
        let mut entries = self.entries.clone();
        entries.retain(|e| e.id != id);
        if entries.len() == self.entries.len() {
            return Err(CollectionError::UnknownId);
        }
        self.save(entries, self.last_id)
    }

    fn save(&mut self, entries: Vec<SmartCollection>, last_id: u64) -> Result<(), CollectionError> {
        let mut root = self.extra.clone();
        root.insert("last_id".into(), Value::String(last_id.to_string()));
        root.insert(
            "collections".into(),
            Value::Array(entries.iter().map(SmartCollection::encode).collect()),
        );
        let bytes = serde_json::to_vec_pretty(&root).map_err(CollectionError::Json)?;
        let path = &self.path;
        let mut temp = path.as_os_str().to_owned();
        temp.push(".tmp");
        let temp = PathBuf::from(temp);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(CollectionError::Save)?;
        }
        // Never truncate through a stale link to the original.
        if let Err(e) = fs::remove_file(&temp)
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(CollectionError::Save(e));
        }
        let mut file = fs::File::create_new(&temp).map_err(CollectionError::Save)?;
        let replace = || {
            file.write_all(&bytes)
                .and_then(|()| file.sync_all())
                .map_err(CollectionError::Save)?;
            drop(file);
            if let Some(current) = read(path).map_err(CollectionError::CannotCompare)?
                && Some(&current) != self.previous.as_ref()
            {
                return Err(CollectionError::FileChanged);
            }
            fs::rename(&temp, path).map_err(CollectionError::Save)
        };
        if let Err(error) = replace() {
            let _ = fs::remove_file(temp);
            return Err(error);
        }
        self.previous = Some(bytes);
        self.unsaved.clear();
        self.entries = entries;
        self.last_id = last_id;
        Ok(())
    }
}

/// `name` as it is saved for the collection `id`, `None` for a new one, or why it cannot be.
pub(crate) fn checked_name<'a>(
    collections: &[SmartCollection],
    id: Option<CollectionId>,
    name: &'a str,
) -> Result<&'a str, CollectionError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CollectionError::EmptyName);
    }
    let own = |collection: &SmartCollection| Some(collection.id) == id;
    // A file may already contain equal names. Only check new spellings.
    if !collections.iter().any(|e| own(e) && e.name == name) {
        let key = normalized_text(name);
        if collections
            .iter()
            .any(|e| !own(e) && normalized_text(&e.name) == key)
        {
            return Err(CollectionError::NameInUse);
        }
    }
    Ok(name)
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn number(value: Option<&Value>) -> Option<u64> {
    let text = value?.as_str()?;
    let n: u64 = text.parse().ok()?;
    (n.to_string() == text).then_some(n)
}

// Value keeps only the last occurrence of a repeated key. Count object members
// before and after decoding to reject ambiguous files, even in future fields.
fn parse_file(bytes: &[u8]) -> Result<Value, CollectionError> {
    let value: Value = serde_json::from_slice(bytes).map_err(CollectionError::Json)?;
    let mut quoted = false;
    let mut escaped = false;
    let mut members = 0;
    for byte in bytes {
        if escaped {
            escaped = false;
            continue;
        }
        match byte {
            b'\\' => escaped = true,
            b'"' => quoted = !quoted,
            b':' if !quoted => members += 1,
            _ => {}
        }
    }
    fn count(value: &Value) -> usize {
        match value {
            Value::Object(map) => map.len() + map.values().map(count).sum::<usize>(),
            Value::Array(array) => array.iter().map(count).sum(),
            _ => 0,
        }
    }
    if count(&value) != members {
        return Err(CollectionError::InvalidFile);
    }
    Ok(value)
}

fn field_key(field: Field) -> &'static str {
    match field {
        Field::FileName => "FileName",
        Field::Camera => "Camera",
        Field::Lens => "Lens",
        Field::FocalLength => "FocalLength",
        Field::Aperture => "Aperture",
        Field::ExposureTime => "ExposureTime",
        Field::Iso => "Iso",
        Field::CaptureDate => "CaptureDate",
        Field::FileType => "FileType",
        Field::Title => "Title",
        Field::Headline => "Headline",
        Field::Description => "Description",
        Field::Keywords => "Keywords",
        Field::PersonShown => "PersonShown",
        Field::Creator => "Creator",
        Field::CopyrightNotice => "CopyrightNotice",
        Field::City => "City",
        Field::Country => "Country",
        Field::Location => "Location",
    }
}

fn label(choice: LabelChoice) -> Option<&'static str> {
    match choice {
        LabelChoice::NoLabel => None,
        LabelChoice::Label(text) => Some(text),
    }
}

fn encode_rule(rule: &Rule) -> Value {
    match rule {
        Rule::AnyText(text) => json!(["text", text]),
        Rule::Folder { volume_key, folder } => json!(["folder", volume_key, folder]),
        Rule::Label(filter) => {
            let labels: Vec<_> = filter.choices().map(label).collect();
            json!(["label", labels])
        }
        Rule::Rating(stars, condition) => {
            let choice = match stars {
                StarFilter::Stars(n) => json!(n),
                StarFilter::Unrated => json!("unrated"),
                StarFilter::Rejected => json!("rejected"),
                StarFilter::NotRejected => json!("not_rejected"),
                StarFilter::All => json!("all"),
            };
            let condition = match condition {
                StarCondition::Exactly => "exactly",
                StarCondition::AtLeast => "at_least",
                StarCondition::AtMost => "at_most",
            };
            json!(["rating", choice, condition])
        }
        Rule::Row(row) => {
            let condition = match row.condition() {
                Condition::Contains(s) => json!(["contains", s]),
                Condition::Is(s) => json!(["is", s]),
                Condition::IsNot(s) => json!(["is_not", s]),
                Condition::OneOf(list) => json!(["one_of", list]),
                Condition::AtLeast(n) => json!(["at_least", n.to_string()]),
                Condition::AtMost(n) => json!(["at_most", n.to_string()]),
                Condition::Between(a, b) => json!(["between", a.to_string(), b.to_string()]),
                Condition::HasNo => json!(["empty"]),
            };
            json!(["row", field_key(row.field()), condition])
        }
    }
}

fn decode_set(entry: &Value) -> Option<RuleSet> {
    // id and name have already been checked. Extra fields may affect meaning.
    if entry.as_object()?.len() != 4 {
        return None;
    }
    let mode = match entry.get("mode")?.as_str()? {
        "all" => Match::All,
        "any" => Match::Any,
        "none" => Match::None,
        _ => return None,
    };
    let rules = entry
        .get("rules")?
        .as_array()?
        .iter()
        .map(decode_rule)
        .collect::<Option<_>>()?;
    RuleSet::new(mode, rules).ok()
}

fn decode_rule(value: &Value) -> Option<Rule> {
    let (tag, args) = value.as_array()?.split_first()?;
    Some(match (tag.as_str()?, args) {
        ("text", [text]) => Rule::AnyText(text.as_str()?.into()),
        ("folder", [volume, folder]) => Rule::Folder {
            volume_key: volume.as_str()?.into(),
            folder: folder.as_str()?.into(),
        },
        ("rating", [choice, condition]) => {
            let stars = match choice.as_str() {
                Some("unrated") => StarFilter::Unrated,
                Some("rejected") => StarFilter::Rejected,
                Some("not_rejected") => StarFilter::NotRejected,
                None => StarFilter::Stars(
                    u8::try_from(choice.as_u64().filter(|n| (1..=5).contains(n))?).ok()?,
                ),
                _ => return None,
            };
            let condition = match condition.as_str()? {
                "exactly" => StarCondition::Exactly,
                "at_least" => StarCondition::AtLeast,
                "at_most" => StarCondition::AtMost,
                _ => return None,
            };
            Rule::Rating(stars, condition)
        }
        ("label", [Value::Array(labels)]) => {
            let mut filter = LabelFilter::default();
            for value in labels {
                let choice = LABEL_CHOICES
                    .into_iter()
                    .find(|c| json!(label(*c)) == *value)?;
                if filter.contains(choice) {
                    return None;
                }
                filter.toggle(choice);
                // All six choices reset the filter, hiding later duplicates.
                if filter.is_all() {
                    return None;
                }
            }
            Rule::Label(filter)
        }
        ("row", [field, condition]) => {
            let key = field.as_str()?;
            let field = Field::ALL.into_iter().find(|f| field_key(*f) == key)?;
            Rule::Row(Row::new(field, decode_condition(condition)?).ok()?)
        }
        _ => return None,
    })
}

fn decode_condition(value: &Value) -> Option<Condition> {
    let (tag, args) = value.as_array()?.split_first()?;
    let bound = |v: &Value| {
        let s = v.as_str()?;
        let n: f64 = s.parse().ok()?;
        // Never turn a decimal overflowing f64 into an unbounded interval.
        (n.is_finite() || matches!(s, "inf" | "-inf")).then_some(n)
    };
    Some(match (tag.as_str()?, args) {
        ("contains", [s]) => Condition::Contains(s.as_str()?.into()),
        ("is", [s]) => Condition::Is(s.as_str()?.into()),
        ("is_not", [s]) => Condition::IsNot(s.as_str()?.into()),
        ("one_of", [Value::Array(texts)]) => Condition::OneOf(
            texts
                .iter()
                .map(|t| t.as_str().map(String::from))
                .collect::<Option<_>>()?,
        ),
        ("at_least", [n]) => Condition::AtLeast(bound(n)?),
        ("at_most", [n]) => Condition::AtMost(bound(n)?),
        ("between", [a, b]) => Condition::Between(bound(a)?, bound(b)?),
        ("empty", []) => Condition::HasNo,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rawstride_core::{
        filter::ConditionKind,
        rating_filter::{STAR_CONDITIONS, STAR_FILTERS},
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "rawstride-smart-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
        fn path(&self) -> PathBuf {
            self.0.join(FILE)
        }
        fn open(&self) -> SmartCollections {
            SmartCollections::open(Some(self.path())).unwrap()
        }
        fn bytes(&self) -> Vec<u8> {
            fs::read(self.path()).unwrap()
        }
        fn write(&self, value: &Value) {
            fs::write(self.path(), serde_json::to_vec(value).unwrap()).unwrap();
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    fn set(text: &str) -> RuleSet {
        RuleSet::new(Match::All, vec![Rule::AnyText(text.into())]).unwrap()
    }

    #[test]
    fn every_rule_and_mode_round_trips() {
        let dir = Temp::new();
        let text = "  Å:\"\\\nå  ";
        let mut rules = vec![Rule::AnyText(text.into())];
        for folder in ["", r"å\oak"] {
            rules.push(Rule::Folder {
                volume_key: "disk".into(),
                folder: folder.into(),
            });
        }
        for choice in LABEL_CHOICES {
            rules.push(Rule::Label(LabelFilter::only(choice)));
        }
        for stars in STAR_FILTERS.into_iter().filter(|s| *s != StarFilter::All) {
            for condition in STAR_CONDITIONS {
                rules.push(Rule::Rating(stars, condition));
            }
        }
        for field in Field::ALL {
            for kind in field.kinds() {
                let condition = match kind {
                    ConditionKind::Contains => Condition::Contains(text.into()),
                    ConditionKind::Is => Condition::Is(text.into()),
                    ConditionKind::IsNot => Condition::IsNot(text.into()),
                    ConditionKind::OneOf => {
                        Condition::OneOf(vec![text.into(), "".into(), "a".into(), text.into()])
                    }
                    ConditionKind::IsEmpty => Condition::HasNo,
                    ConditionKind::AtLeast => Condition::AtLeast(if field == Field::CaptureDate {
                        -86400.0
                    } else {
                        1.0 / 3.0
                    }),
                    ConditionKind::AtMost => Condition::AtMost(f64::from_bits(1)),
                    ConditionKind::Between => Condition::Between(f64::NEG_INFINITY, f64::INFINITY),
                };
                rules.push(Rule::Row(Row::new(field, condition).unwrap()));
            }
        }
        let mut list = dir.open();
        for mode in [Match::All, Match::Any, Match::None] {
            let set = RuleSet::new(mode, rules.clone()).unwrap();
            let id = list.add(&format!("{mode:?}"), set.clone()).unwrap();
            let fresh = dir.open();
            assert_eq!(
                fresh
                    .collections()
                    .iter()
                    .find(|e| e.id() == id)
                    .unwrap()
                    .rules(),
                Some(&set)
            );
        }
        assert!(
            String::from_utf8(dir.bytes())
                .unwrap()
                .contains("\"0.3333333333333333\"")
        );
    }

    #[test]
    fn names_are_trimmed_and_unique_only_on_edit() {
        let dir = Temp::new();
        let mut list = dir.open();
        for name in ["", "   "] {
            assert!(matches!(
                list.add(name, set("a")),
                Err(CollectionError::EmptyName)
            ));
        }
        let id = list.add("  Åsa  ", set("x")).unwrap();
        assert_eq!(list.collections()[0].name(), "Åsa");
        list.change(id, "Åsa", set("y")).unwrap();
        let other = list.add("Other", set("z")).unwrap();
        for name in ["Åsa", " åSA "] {
            assert!(matches!(
                list.add(name, set("a")),
                Err(CollectionError::NameInUse)
            ));
            assert!(matches!(
                list.change(other, name, set("a")),
                Err(CollectionError::NameInUse)
            ));
        }
        let mut file: Value = serde_json::from_slice(&dir.bytes()).unwrap();
        file["collections"][1]["name"] = json!("Åsa");
        dir.write(&file);
        let fresh = dir.open();
        assert_eq!(fresh.collections().len(), 2);
        assert!(
            fresh
                .collections()
                .iter()
                .all(|e| e.name() == "Åsa" && e.rules().is_some())
        );
    }

    #[test]
    fn equal_names_allow_rule_edits_but_not_new_name_conflicts() {
        let dir = Temp::new();
        let mut list = dir.open();
        let id = list.add("Åsa", set("first")).unwrap();
        list.add("Other", set("second")).unwrap();
        let mut file: Value = serde_json::from_slice(&dir.bytes()).unwrap();
        file["collections"][1]["name"] = json!("Åsa");
        dir.write(&file);

        let mut list = dir.open();
        let other = list.collections()[1].clone();
        list.change(id, "  Åsa  ", set("edited")).unwrap();
        let mut fresh = dir.open();
        assert_eq!(fresh.collections().len(), 2);
        let edited = &fresh.collections()[0];
        assert_eq!(edited.id(), id);
        assert_eq!(edited.name(), "Åsa");
        assert_eq!(edited.rules(), Some(&set("edited")));
        assert_eq!(fresh.collections()[1], other);
        let saved = dir.bytes();
        assert!(matches!(
            fresh.change(id, "åSA", set("different")),
            Err(CollectionError::NameInUse)
        ));
        assert!(matches!(
            fresh.add("Åsa", set("third")),
            Err(CollectionError::NameInUse)
        ));
        assert_eq!(dir.bytes(), saved);
    }

    #[test]
    fn identity_survives_edits_and_is_not_recycled_after_reopening() {
        let dir = Temp::new();
        let mut list = dir.open();
        let id = list.add("One", set("x")).unwrap();
        list.change(id, "Two", set("y")).unwrap();
        let mut fresh = dir.open();
        let e = &fresh.collections()[0];
        assert_eq!((e.id(), e.name(), e.rules()), (id, "Two", Some(&set("y"))));
        fresh.remove(id).unwrap();
        let next = dir.open().add("Two", set("y")).unwrap();
        assert_ne!(id, next);
    }

    #[test]
    fn missing_file_bom_and_leftover_temp() {
        let dir = Temp::new();
        assert_eq!(
            smart_collections_path(),
            crate::settings_path().map(|p| p.with_file_name("smart-collections.json"))
        );
        assert!(matches!(
            SmartCollections::open(None),
            Err(CollectionError::NoLocalAppData)
        ));
        let temp = dir.0.join("smart-collections.json.tmp");
        fs::write(&temp, b"broken").unwrap();
        let mut list = dir.open();
        assert!(list.collections().is_empty());
        assert!(!dir.path().exists());
        list.add("One", set("x")).unwrap();
        assert!(!temp.exists());
        fs::write(
            dir.path(),
            [b"\xef\xbb\xbf".as_slice(), &dir.bytes()].concat(),
        )
        .unwrap();
        assert_eq!(dir.open().collections(), list.collections());
    }

    #[test]
    fn damaged_files_never_give_a_writable_list() {
        for (input, reason) in [
            ("", CollectionError::EmptyFile),
            ("{}", CollectionError::InvalidFile),
            (
                r#"{"last_id":"1","collections":[],"collections":[]}"#,
                CollectionError::InvalidFile,
            ),
            (
                r#"{"last_id":"1","collections":[{"name":"a"}]}"#,
                CollectionError::InvalidId,
            ),
            (
                r#"{"last_id":"1","collections":[{"id":"1","name":" "}]}"#,
                CollectionError::InvalidName,
            ),
            (
                r#"{"last_id":"1","collections":[{"id":"1","name":2}]}"#,
                CollectionError::InvalidName,
            ),
            (
                r#"{"last_id":"1","collections":[{"id":"1","name":"a"},{"id":"1","name":"b"}]}"#,
                CollectionError::DuplicateId,
            ),
        ] {
            let dir = Temp::new();
            fs::write(dir.path(), input).unwrap();
            let error = SmartCollections::open(Some(dir.path()))
                .and_then(|mut list| list.add("new", set("x")))
                .unwrap_err();
            assert_eq!(
                std::mem::discriminant(&error),
                std::mem::discriminant(&reason)
            );
            assert_eq!(dir.bytes(), input.as_bytes());
        }
        let dir = Temp::new();
        fs::write(dir.path(), b"{").unwrap();
        assert!(matches!(
            SmartCollections::open(Some(dir.path())).and_then(|mut list| list.add("new", set("x"))),
            Err(CollectionError::Json(_))
        ));
        assert_eq!(dir.bytes(), b"{");
        fs::remove_file(dir.path()).unwrap();
        fs::create_dir(dir.path()).unwrap();
        assert!(matches!(
            SmartCollections::open(Some(dir.path())).and_then(|mut list| list.add("new", set("x"))),
            Err(CollectionError::Read(_))
        ));
        assert!(dir.path().is_dir());
    }

    #[test]
    fn unavailable_collections_survive_other_edits_and_can_be_removed() {
        for rule in [
            json!(["future", "1.234567890123456789"]),
            json!(["row", "Title", ["future"]]),
            json!(["row", "NewField", ["is", "a"]]),
            json!(["row", "Title", ["at_most", "3"]]),
            json!(["row", "Iso", ["at_most", "NaN"]]),
            json!(["rating", 9, "exactly"]),
            json!(["rating", 0, "at_least"]),
            json!(["label", ["Red", "Unknown"]]),
            json!(["label", ["Red", "Red", "Blue"]]),
            json!(["text", " "]),
            json!(["text", "ok", "future"]),
            json!(["text", "ok"]),
        ] {
            let dir = Temp::new();
            let mut list = dir.open();
            let id = list.add("Known", set("x")).unwrap();
            let bad = list.add("Future", set("y")).unwrap();
            let mut file: Value = serde_json::from_slice(&dir.bytes()).unwrap();
            file["groups"] = json!([{"id":"123456789012345678901","name":"å"}]);
            let entry = &mut file["collections"][1];
            entry["rules"] = json!([rule]);
            if rule == json!(["text", "ok"]) {
                entry["future"] = json!(true);
            }
            dir.write(&file);
            let mut fresh = dir.open();
            let e = &fresh.collections()[1];
            assert_eq!((e.id(), e.name(), e.rules()), (bad, "Future", None));
            assert!(matches!(
                fresh.change(bad, "B", set("z")),
                Err(CollectionError::Unavailable)
            ));
            assert!(matches!(
                fresh.add("future", set("z")),
                Err(CollectionError::NameInUse)
            ));
            fresh.change(id, "Changed", set("z")).unwrap();
            let saved: Value = serde_json::from_slice(&dir.bytes()).unwrap();
            assert_eq!(saved["groups"], file["groups"]);
            assert_eq!(saved["collections"][1], file["collections"][1]);
            fresh.remove(bad).unwrap();
            assert_eq!(dir.open().collections().len(), 1);
            assert_eq!(dir.open().collections()[0].id(), id);
        }
    }

    #[test]
    fn invalid_star_counts_cannot_be_saved() {
        let dir = Temp::new();
        let mut list = dir.open();
        for n in [0, 9] {
            let rules = RuleSet::new(
                Match::Any,
                vec![Rule::Rating(StarFilter::Stars(n), StarCondition::Exactly)],
            )
            .unwrap();
            assert!(matches!(
                list.add("bad", rules),
                Err(CollectionError::InvalidStars)
            ));
        }
        assert!(!dir.path().exists());
    }

    #[test]
    fn failed_saves_leave_memory_and_disk_alone() {
        let dir = Temp::new();
        let mut list = dir.open();
        let id = list.add("One", set("x")).unwrap();
        let before = list.collections().to_vec();
        let bytes = dir.bytes();
        fs::create_dir(dir.0.join("smart-collections.json.tmp")).unwrap();
        assert!(matches!(
            list.add("Two", set("a")),
            Err(CollectionError::Save(_))
        ));
        assert_eq!(list.collections(), before);
        assert_eq!(dir.bytes(), bytes);
        assert!(matches!(
            list.change(id, "Two", set("a")),
            Err(CollectionError::Save(_))
        ));
        assert_eq!(list.collections(), before);
        assert_eq!(dir.bytes(), bytes);
        assert!(matches!(list.remove(id), Err(CollectionError::Save(_))));
        assert_eq!(list.collections(), before);
        assert_eq!(dir.bytes(), bytes);
    }

    fn place(volume_key: &str, folder: &str) -> Rule {
        Rule::Folder {
            volume_key: volume_key.into(),
            folder: folder.into(),
        }
    }

    fn renamed(from: &str, to: &str) -> Change {
        Change::FollowFolderMove {
            volume_key: "disk".into(),
            from: from.into(),
            to: to.into(),
        }
    }

    #[test]
    fn a_folder_rule_follows_the_folder_a_folder_above_it_and_its_disk() {
        let located = Change::MoveFolder {
            volume_key: "disk".into(),
            from: "Sommar".into(),
            to: "Nytt".into(),
        };
        let volume = Change::MoveVolume {
            from: "disk".into(),
            to: "new disk".into(),
            label: None,
            letter: None,
        };
        let sommar = renamed("Sommar", "Nytt");
        for (change, disk, folder, expected) in [
            (&sommar, "disk", "Sommar", Some(("disk", "Nytt"))),
            (&sommar, "disk", r"Sommar\Dag", Some(("disk", r"Nytt\Dag"))),
            (&located, "disk", "Sommar", Some(("disk", "Nytt"))),
            (&located, "disk", r"Sommar\Dag", Some(("disk", r"Nytt\Dag"))),
            (&sommar, "disk", "Sommar 2", None),
            (&sommar, "disk", r"Sommar 2\Dag", None),
            (&sommar, "disk", r"Foto\Sommar", None),
            (&sommar, "other disk", "Sommar", None),
            (&located, "other disk", "Sommar", None),
            // A whole disk's rule: no folder on it moves it, only the disk's new identity.
            (&sommar, "disk", "", None),
            (&volume, "disk", "", Some(("new disk", ""))),
            (
                &volume,
                "disk",
                r"Sommar\Dag",
                Some(("new disk", r"Sommar\Dag")),
            ),
            (&volume, "other disk", "Sommar", None),
            (&renamed("Sommar", "Sommar"), "disk", "Sommar", None),
        ] {
            let expected = expected.map(|(disk, folder)| place(disk, folder));
            assert_eq!(
                followed_rule(&place(disk, folder), change),
                expected,
                "{disk}: {folder}, {change:?}"
            );
        }
        for change in [
            Change::RemoveFolder {
                volume_key: "disk".into(),
                path: "Sommar".into(),
            },
            Change::RemoveRoot {
                volume_key: "disk".into(),
                path: "Sommar".into(),
            },
        ] {
            assert_eq!(followed_rule(&place("disk", "Sommar"), &change), None);
        }
        assert_eq!(
            followed_rule(&Rule::AnyText("Sommar".into()), &sommar),
            None
        );
    }

    #[test]
    fn every_folder_rule_of_every_collection_follows_and_is_saved() {
        let dir = Temp::new();
        let mut list = dir.open();
        let rules = |folders: [&str; 3]| {
            let text = Rule::AnyText("owl".into());
            let mut rules: Vec<_> = folders.map(|folder| place("disk", folder)).into();
            rules.insert(1, text);
            rules
        };
        for mode in [Match::All, Match::Any, Match::None] {
            let set = RuleSet::new(mode, rules(["Sommar", r"Sommar\Dag", "Sommar 2"]));
            list.add(&format!("{mode:?}"), set.unwrap()).unwrap();
        }
        list.add("Other", set("Sommar")).unwrap();
        let bytes = dir.bytes();
        assert!(list.follow(&renamed("Vinter", "Nytt")).is_empty());
        list.save_followed().unwrap();
        assert_eq!(dir.bytes(), bytes);

        assert_eq!(
            list.follow(&renamed("Sommar", r"Arkiv\Nytt")),
            ["All", "Any", "None"]
        );
        assert_eq!(dir.bytes(), bytes, "only in memory");
        assert_eq!(list.unsaved_names(), ["All", "Any", "None"]);
        list.save_followed().unwrap();
        assert!(list.unsaved_names().is_empty());
        let saved = dir.open();
        assert_eq!(saved.collections(), list.collections());
        for (entry, mode) in saved
            .collections()
            .iter()
            .zip([Match::All, Match::Any, Match::None])
        {
            let set = RuleSet::new(mode, rules([r"Arkiv\Nytt", r"Arkiv\Nytt\Dag", "Sommar 2"]));
            assert_eq!(entry.rules(), set.ok().as_ref());
        }
        assert_eq!(saved.collections()[3].rules(), Some(&set("Sommar")));
    }

    #[test]
    fn a_new_place_that_could_not_be_saved_is_kept_and_saved_by_the_next_save() {
        let in_folder = |folder| RuleSet::new(Match::All, vec![place("disk", folder)]).unwrap();
        for next in 0..4 {
            let dir = Temp::new();
            let mut list = dir.open();
            let id = list.add("One", in_folder("Sommar")).unwrap();
            let other = list.add("Two", set("x")).unwrap();
            let bytes = dir.bytes();
            let blocked = dir.0.join("smart-collections.json.tmp");
            fs::create_dir(&blocked).unwrap();
            assert_eq!(list.follow(&renamed("Sommar", "Nytt")), ["One"]);
            assert!(matches!(
                list.save_followed(),
                Err(CollectionError::Save(_))
            ));
            assert!(list.change(other, "Two", set("y")).is_err());
            assert_eq!(dir.bytes(), bytes);
            assert_eq!(list.collections()[0].rules(), Some(&in_folder("Nytt")));
            assert_eq!(list.unsaved_names(), ["One"]);

            fs::remove_dir(&blocked).unwrap();
            match next {
                0 => list.save_followed().unwrap(),
                1 => list.change(other, "Two", set("y")).unwrap(),
                2 => list.remove(other).unwrap(),
                _ => drop(list.add("Three", set("z")).unwrap()),
            }
            assert!(list.unsaved_names().is_empty());
            let saved = dir.open();
            assert_eq!(saved.collections(), list.collections());
            let one = saved.collections().iter().find(|entry| entry.id() == id);
            assert_eq!(one.unwrap().rules(), Some(&in_folder("Nytt")));
        }
    }

    #[test]
    fn a_folder_moved_back_before_it_was_saved_has_nothing_to_save() {
        let dir = Temp::new();
        let mut list = dir.open();
        let rules = RuleSet::new(Match::All, vec![place("disk", "Sommar")]).unwrap();
        list.add("One", rules.clone()).unwrap();
        fs::create_dir(dir.0.join("smart-collections.json.tmp")).unwrap();
        list.follow(&renamed("Sommar", "Nytt"));
        assert!(list.save_followed().is_err());
        list.follow(&renamed("Nytt", "Sommar"));
        assert!(list.unsaved_names().is_empty());
        list.save_followed().unwrap();
        assert_eq!(list.collections()[0].rules(), Some(&rules));
    }

    #[test]
    fn a_new_place_is_not_written_over_another_programs_file() {
        let dir = Temp::new();
        let mut list = dir.open();
        let rules = RuleSet::new(Match::All, vec![place("disk", "Sommar")]).unwrap();
        list.add("One", rules).unwrap();
        dir.open().add("Theirs", set("x")).unwrap();
        let theirs = dir.bytes();
        list.follow(&renamed("Sommar", "Nytt"));
        for _ in 0..2 {
            assert!(matches!(
                list.save_followed(),
                Err(CollectionError::FileChanged)
            ));
            assert_eq!(dir.bytes(), theirs);
            assert_eq!(list.unsaved_names(), ["One"]);
        }
    }

    #[test]
    fn compares_again_before_replacing_and_recreates_a_missing_file() {
        let dir = Temp::new();
        let mut list = dir.open();
        let mut other = dir.open();
        let id = list.add("One", set("x")).unwrap();
        let bytes = dir.bytes();
        assert!(matches!(
            other.add("Other", set("y")),
            Err(CollectionError::FileChanged)
        ));
        assert!(other.collections().is_empty());
        assert_eq!(dir.bytes(), bytes);
        fs::write(dir.path(), b"changed").unwrap();
        assert!(matches!(list.remove(id), Err(CollectionError::FileChanged)));
        assert_eq!(dir.bytes(), b"changed");
        fs::remove_file(dir.path()).unwrap();
        fs::create_dir(dir.path()).unwrap();
        assert!(matches!(
            list.remove(id),
            Err(CollectionError::CannotCompare(_))
        ));
        assert!(dir.path().is_dir());
        fs::remove_dir(dir.path()).unwrap();
        list.add("Two", set("y")).unwrap();
        assert_eq!(dir.open().collections(), list.collections());
        assert_eq!(list.collections()[0].id(), id);
    }

    #[test]
    fn close_refuses_all_edits_until_a_fresh_read() {
        let dir = Temp::new();
        let mut list = dir.open();
        let id = list.add("One", set("x")).unwrap();
        let bytes = dir.bytes();
        list.close();
        assert!(matches!(
            list.add("Two", set("y")),
            Err(CollectionError::Closed)
        ));
        assert!(matches!(
            list.change(id, "Two", set("y")),
            Err(CollectionError::Closed)
        ));
        assert!(matches!(list.remove(id), Err(CollectionError::Closed)));
        assert_eq!(dir.bytes(), bytes);
        dir.open().remove(id).unwrap();
        assert!(dir.open().collections().is_empty());
    }
}
