//! Smart collections and their groups beside settings.txt (ADR 0030 §5.10, K-Q184, K-Q187,
//! K-Q188, K-Q208).
//!
//! The root holds last_id (including removed collections and groups), collections and any
//! future data. IDs and numeric bounds are strings. Rules are tagged arrays with exact
//! lengths so an extra operand cannot silently lose its meaning.
//!
//! collection_groups lists the groups flat, each with id, name and, unless it is at the top,
//! group: the group it is in. collection_places holds a pair of ids, collection and group, for
//! each collection that is in a group. A version from before the groups keeps both as unknown
//! data, but does not open a collection with a field it does not know, so a place is not in the
//! collection's entry.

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
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const FILE: &str = "smart-collections.json";
const GROUPS: &str = "collection_groups";
const PLACES: &str = "collection_places";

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
    /// The groups are not a list.
    InvalidGroups,
    InvalidGroupId,
    /// A group has the identity of another group or of a collection.
    DuplicateGroupId,
    InvalidGroupName,
    /// The place of a group or a collection has the wrong form.
    InvalidPlace,
    DuplicatePlace,
    EmptyName,
    /// Another collection in the same place has the name.
    NameInUse,
    /// Another group in the same place has the name.
    GroupNameInUse,
    /// The collection or group to change is not in the list.
    UnknownId,
    /// The group to put something in is not in the list.
    UnknownPlace,
    /// A group cannot be moved into itself or into a group below it.
    MoveIntoItself,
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

/// The identity of a group, from the same series as the collections'.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct GroupId(u64);

impl GroupId {
    /// The identity that `Display` writes; `None` for any other text.
    pub fn parse(text: &str) -> Option<Self> {
        let id: u64 = text.parse().ok()?;
        (id >= 1 && id.to_string() == text).then_some(Self(id))
    }
}

impl fmt::Display for GroupId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A group of smart collections and other groups (ADR 0030 K-Q188).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollectionGroup {
    id: GroupId,
    name: String,
    place: Option<GroupId>,
    /// The fields this version does not know.
    extra: Map<String, Value>,
}

impl CollectionGroup {
    pub fn id(&self) -> GroupId {
        self.id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    /// The group it is in; `None` at the top level.
    pub fn place(&self) -> Option<GroupId> {
        self.place
    }

    fn encode(&self) -> Value {
        let mut group = Map::new();
        group.insert("id".into(), json!(self.id.0.to_string()));
        group.insert("name".into(), json!(self.name));
        if let Some(place) = self.place {
            group.insert("group".into(), json!(place.0.to_string()));
        }
        group.extend(self.extra.clone());
        Value::Object(group)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmartCollection {
    id: CollectionId,
    name: String,
    place: Option<GroupId>,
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
    /// The group it is in; `None` at the top level.
    pub fn place(&self) -> Option<GroupId> {
        self.place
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
    /// Every place names a group in here, and no group is below itself.
    groups: Vec<CollectionGroup>,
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
            groups: Vec::new(),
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
        let groups = root.remove(GROUPS);
        let places = root.remove(PLACES);
        list.extra = root;
        let mut ids = HashSet::new();
        for entry in entries {
            let id = identity(entry.get("id"), list.last_id).ok_or(CollectionError::InvalidId)?;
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
                place: None,
                rules: decode_set(&entry).ok_or(entry),
            });
        }
        list.groups = decode_groups(groups, list.last_id, &mut ids)?;
        let places = decode_places(places, list.last_id)?;
        let known: HashSet<_> = list.groups.iter().map(|group| group.id).collect();
        for entry in &mut list.entries {
            entry.place = places
                .get(&entry.id)
                .copied()
                .filter(|place| known.contains(place));
        }
        Ok(list)
    }

    pub fn collections(&self) -> &[SmartCollection] {
        &self.entries
    }

    pub fn groups(&self) -> &[CollectionGroup] {
        &self.groups
    }

    /// The group `place` with those above it, the top one first; empty for the top level and for a
    /// group that is not in the list.
    pub fn path(&self, place: Option<GroupId>) -> Vec<&CollectionGroup> {
        let groups: HashMap<_, _> = self.groups.iter().map(|group| (group.id, group)).collect();
        let mut path = Vec::new();
        let mut above = place;
        while let Some(group) = above.and_then(|id| groups.get(&id)) {
            path.push(*group);
            above = group.place;
        }
        path.reverse();
        path
    }

    pub fn close(&mut self) {
        self.closed = true;
        self.entries.clear();
        self.groups.clear();
        self.unsaved.clear();
        self.previous = None;
        self.extra.clear();
    }

    /// Moves the Folder rules of every collection as the catalog has made `change`, in memory only,
    /// and gives the names of the collections it moved. The next save writes the new places too.
    pub fn follow(&mut self, change: &Change) -> Vec<String> {
        let moved = self.follow_ids(change);
        self.names(|entry| moved.contains(&entry.id))
    }

    /// `follow`, giving the identities of the collections it moved.
    pub fn follow_ids(&mut self, change: &Change) -> Vec<CollectionId> {
        let mut moved = Vec::new();
        for entry in &mut self.entries {
            let before = entry.clone();
            if !entry.follow(change) {
                continue;
            }
            let id = entry.id;
            moved.push(id);
            if self.unsaved.entry(id).or_insert(before) == entry {
                // Back where the file has it.
                self.unsaved.remove(&id);
            }
        }
        moved
    }

    /// The names of the collections whose folders' new places are not in the file.
    pub fn unsaved_names(&self) -> Vec<String> {
        self.names(|entry| self.unsaved.contains_key(&entry.id))
    }

    /// The identities of the collections that `unsaved_names` names.
    pub fn unsaved_ids(&self) -> Vec<CollectionId> {
        let ids = self.entries.iter().map(|entry| entry.id);
        ids.filter(|id| self.unsaved.contains_key(id)).collect()
    }

    fn names(&self, of: impl Fn(&SmartCollection) -> bool) -> Vec<String> {
        let entries = self.entries.iter().filter(|entry| of(entry));
        entries.map(|entry| entry.name.clone()).collect()
    }

    /// Writes the places that `follow` gave; nothing when the file has them all.
    pub fn save_followed(&mut self) -> Result<(), CollectionError> {
        if self.unsaved.is_empty() {
            return Ok(());
        }
        self.save(self.entries.clone(), self.groups.clone(), self.last_id)
    }

    fn check_open(&self) -> Result<(), CollectionError> {
        if self.closed {
            Err(CollectionError::Closed)
        } else {
            Ok(())
        }
    }

    fn check_place(&self, place: Option<GroupId>) -> Result<(), CollectionError> {
        if place.is_none() || self.groups.iter().any(|group| Some(group.id) == place) {
            Ok(())
        } else {
            Err(CollectionError::UnknownPlace)
        }
    }

    fn next_id(&self) -> Result<u64, CollectionError> {
        self.last_id
            .checked_add(1)
            .ok_or(CollectionError::IdExhausted)
    }

    fn checked(
        &self,
        id: CollectionId,
        place: Option<GroupId>,
        name: &str,
        rules: RuleSet,
    ) -> Result<SmartCollection, CollectionError> {
        let name = checked_name(&self.entries, place, Some(id), name)?;
        if rules.rules().iter().any(
            |rule| matches!(rule, Rule::Rating(StarFilter::Stars(n), _) if !(1..=5).contains(n)),
        ) {
            return Err(CollectionError::InvalidStars);
        }
        Ok(SmartCollection {
            id,
            name: name.to_owned(),
            place,
            rules: Ok(rules),
        })
    }

    /// Adds a collection at the top level.
    pub fn add(&mut self, name: &str, rules: RuleSet) -> Result<CollectionId, CollectionError> {
        self.add_in(None, name, rules)
    }

    /// Adds a collection in a group, or at the top level.
    pub fn add_in(
        &mut self,
        place: Option<GroupId>,
        name: &str,
        rules: RuleSet,
    ) -> Result<CollectionId, CollectionError> {
        self.check_open()?;
        self.check_place(place)?;
        let next = self.next_id()?;
        let id = CollectionId(next);
        let mut entries = self.entries.clone();
        entries.push(self.checked(id, place, name, rules)?);
        self.save(entries, self.groups.clone(), next)?;
        Ok(id)
    }

    /// Changes the name and the rules of a collection where it is.
    pub fn change(
        &mut self,
        id: CollectionId,
        name: &str,
        rules: RuleSet,
    ) -> Result<(), CollectionError> {
        let entry = self.entries.iter().find(|entry| entry.id == id);
        self.change_in(id, entry.and_then(SmartCollection::place), name, rules)
    }

    /// Changes the name and the rules of a collection and moves it to `place`, in one write.
    pub fn change_in(
        &mut self,
        id: CollectionId,
        place: Option<GroupId>,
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
        self.check_place(place)?;
        *entry = self.checked(id, place, name, rules)?;
        self.save(entries, self.groups.clone(), self.last_id)
    }

    pub fn remove(&mut self, id: CollectionId) -> Result<(), CollectionError> {
        self.check_open()?;
        let mut entries = self.entries.clone();
        entries.retain(|e| e.id != id);
        if entries.len() == self.entries.len() {
            return Err(CollectionError::UnknownId);
        }
        self.save(entries, self.groups.clone(), self.last_id)
    }

    /// Moves a collection to a group or to the top level, also one that cannot be opened. Nothing
    /// is written when it is there already.
    pub fn move_collection(
        &mut self,
        id: CollectionId,
        place: Option<GroupId>,
    ) -> Result<(), CollectionError> {
        self.check_open()?;
        let mut entries = self.entries.clone();
        let entry = entries
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(CollectionError::UnknownId)?;
        self.check_place(place)?;
        if entry.place == place {
            return Ok(());
        }
        checked_name(&self.entries, place, None, &entry.name)?;
        entry.place = place;
        self.save(entries, self.groups.clone(), self.last_id)
    }

    /// Makes an empty group in a group, or at the top level.
    pub fn add_group(
        &mut self,
        place: Option<GroupId>,
        name: &str,
    ) -> Result<GroupId, CollectionError> {
        self.check_open()?;
        self.check_place(place)?;
        let next = self.next_id()?;
        let id = GroupId(next);
        let name = checked_group_name(&self.groups, place, None, name)?.to_owned();
        let mut groups = self.groups.clone();
        groups.push(CollectionGroup {
            id,
            name,
            place,
            extra: Map::new(),
        });
        self.save(self.entries.clone(), groups, next)?;
        Ok(id)
    }

    /// Renames a group; its own name again is not checked, as for a collection.
    pub fn rename_group(&mut self, id: GroupId, name: &str) -> Result<(), CollectionError> {
        self.check_open()?;
        let mut groups = self.groups.clone();
        let group = groups
            .iter_mut()
            .find(|group| group.id == id)
            .ok_or(CollectionError::UnknownId)?;
        group.name = checked_group_name(&self.groups, group.place, Some(id), name)?.to_owned();
        self.save(self.entries.clone(), groups, self.last_id)
    }

    /// Moves a group with all it holds to another group or to the top level. Nothing is written
    /// when it is there already.
    pub fn move_group(
        &mut self,
        id: GroupId,
        place: Option<GroupId>,
    ) -> Result<(), CollectionError> {
        self.check_open()?;
        let mut groups = self.groups.clone();
        let group = groups
            .iter_mut()
            .find(|group| group.id == id)
            .ok_or(CollectionError::UnknownId)?;
        self.check_place(place)?;
        if group.place == place {
            return Ok(());
        }
        let places = group_places(&self.groups);
        let mut above = place;
        while let Some(at) = above {
            if at == id {
                return Err(CollectionError::MoveIntoItself);
            }
            above = places.get(&at).copied().flatten();
        }
        checked_group_name(&self.groups, place, None, &group.name)?;
        group.place = place;
        self.save(self.entries.clone(), groups, self.last_id)
    }

    /// Removes a group alone: what it holds moves up one level with its names as they are (ADR
    /// 0030 K-Q192, K-Q224).
    pub fn remove_group(&mut self, id: GroupId) -> Result<(), CollectionError> {
        self.check_open()?;
        let up = self
            .groups
            .iter()
            .find(|group| group.id == id)
            .ok_or(CollectionError::UnknownId)?
            .place;
        let mut groups = self.groups.clone();
        groups.retain(|group| group.id != id);
        let mut entries = self.entries.clone();
        let places = groups.iter_mut().map(|group| &mut group.place);
        for place in places.chain(entries.iter_mut().map(|entry| &mut entry.place)) {
            if *place == Some(id) {
                *place = up;
            }
        }
        self.save(entries, groups, self.last_id)
    }

    fn save(
        &mut self,
        entries: Vec<SmartCollection>,
        groups: Vec<CollectionGroup>,
        last_id: u64,
    ) -> Result<(), CollectionError> {
        let mut root = self.extra.clone();
        root.insert("last_id".into(), Value::String(last_id.to_string()));
        root.insert(
            "collections".into(),
            Value::Array(entries.iter().map(SmartCollection::encode).collect()),
        );
        // A list without groups has the file it had before there were groups.
        if !groups.is_empty() {
            let encoded = groups.iter().map(CollectionGroup::encode).collect();
            root.insert(GROUPS.into(), Value::Array(encoded));
        }
        let places: Vec<_> = entries
            .iter()
            .filter_map(|e| Some(json!([e.id.0.to_string(), e.place?.0.to_string()])))
            .collect();
        if !places.is_empty() {
            root.insert(PLACES.into(), Value::Array(places));
        }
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
        self.groups = groups;
        self.last_id = last_id;
        Ok(())
    }
}

/// `name` as it is saved for the collection `id`, `None` for a new one, in `place`, or why it
/// cannot be. Its own name again is not checked, unless the collection comes to `place` from
/// another one.
pub(crate) fn checked_name<'a>(
    collections: &[SmartCollection],
    place: Option<GroupId>,
    id: Option<CollectionId>,
    name: &'a str,
) -> Result<&'a str, CollectionError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CollectionError::EmptyName);
    }
    let own = |collection: &SmartCollection| Some(collection.id) == id;
    // A file may already contain equal names. Only check new spellings.
    if !collections
        .iter()
        .any(|e| own(e) && e.place == place && e.name == name)
    {
        let key = normalized_text(name);
        if collections
            .iter()
            .any(|e| !own(e) && e.place == place && normalized_text(&e.name) == key)
        {
            return Err(CollectionError::NameInUse);
        }
    }
    Ok(name)
}

/// `checked_name` for a group.
pub(crate) fn checked_group_name<'a>(
    groups: &[CollectionGroup],
    place: Option<GroupId>,
    id: Option<GroupId>,
    name: &'a str,
) -> Result<&'a str, CollectionError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CollectionError::EmptyName);
    }
    let own = |group: &CollectionGroup| Some(group.id) == id;
    if !groups.iter().any(|group| own(group) && group.name == name) {
        let key = normalized_text(name);
        if groups
            .iter()
            .any(|group| !own(group) && group.place == place && normalized_text(&group.name) == key)
        {
            return Err(CollectionError::GroupNameInUse);
        }
    }
    Ok(name)
}

fn group_places(groups: &[CollectionGroup]) -> HashMap<GroupId, Option<GroupId>> {
    groups.iter().map(|group| (group.id, group.place)).collect()
}

/// The groups of the file; `ids` has the collections' identities and gets the groups' too.
fn decode_groups(
    groups: Option<Value>,
    last_id: u64,
    ids: &mut HashSet<u64>,
) -> Result<Vec<CollectionGroup>, CollectionError> {
    let groups = match groups {
        None => return Ok(Vec::new()),
        Some(Value::Array(groups)) => groups,
        Some(_) => return Err(CollectionError::InvalidGroups),
    };
    let mut decoded = Vec::new();
    for group in groups {
        let Value::Object(mut extra) = group else {
            return Err(CollectionError::InvalidGroupId);
        };
        let id = identity(extra.get("id"), last_id).ok_or(CollectionError::InvalidGroupId)?;
        if !ids.insert(id) {
            return Err(CollectionError::DuplicateGroupId);
        }
        let name = extra
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(CollectionError::InvalidGroupName)?
            .to_owned();
        let place = match extra.get("group") {
            None => None,
            place => Some(GroupId(
                identity(place, last_id).ok_or(CollectionError::InvalidPlace)?,
            )),
        };
        for known in ["id", "name", "group"] {
            extra.remove(known);
        }
        decoded.push(CollectionGroup {
            id: GroupId(id),
            name,
            place,
            extra,
        });
    }
    lift_lost_groups(&mut decoded);
    Ok(decoded)
}

/// Puts at the top level each group whose place is not in the file, and each group of a ring of
/// groups that lie in each other. What lies below a ring keeps its place.
fn lift_lost_groups(groups: &mut [CollectionGroup]) {
    let places = group_places(groups);
    let mut lifted: HashSet<GroupId> = groups
        .iter()
        .filter(|group| {
            group
                .place
                .is_some_and(|place| !places.contains_key(&place))
        })
        .map(|group| group.id)
        .collect();
    // Each group is passed once, by the walk upwards that comes to it first.
    let mut passed: HashMap<GroupId, GroupId> = HashMap::new();
    for start in groups.iter().map(|group| group.id) {
        let mut above = Some(start);
        while let Some(at) = above {
            if let Some(walk) = passed.get(&at) {
                if *walk == start {
                    // Back in the same walk: `at` and all above it are the ring.
                    let mut ring = Some(at);
                    while let Some(at) = ring
                        && lifted.insert(at)
                    {
                        ring = places.get(&at).copied().flatten();
                    }
                }
                break;
            }
            passed.insert(at, start);
            above = places.get(&at).copied().flatten();
        }
    }
    for group in groups {
        if lifted.contains(&group.id) {
            group.place = None;
        }
    }
}

/// The group of each collection that has one, also of collections that are no longer in the file:
/// a version from before the groups keeps the place of a collection it removes.
fn decode_places(
    places: Option<Value>,
    last_id: u64,
) -> Result<HashMap<CollectionId, GroupId>, CollectionError> {
    let places = match places {
        None => return Ok(HashMap::new()),
        Some(Value::Array(places)) => places,
        Some(_) => return Err(CollectionError::InvalidPlace),
    };
    let mut decoded = HashMap::new();
    for pair in &places {
        let Some([collection, group]) = pair.as_array().map(Vec::as_slice) else {
            return Err(CollectionError::InvalidPlace);
        };
        let ids = (
            identity(Some(collection), last_id),
            identity(Some(group), last_id),
        );
        let (Some(collection), Some(group)) = ids else {
            return Err(CollectionError::InvalidPlace);
        };
        if decoded
            .insert(CollectionId(collection), GroupId(group))
            .is_some()
        {
            return Err(CollectionError::DuplicatePlace);
        }
    }
    Ok(decoded)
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

/// An identity that has been given to a collection or a group.
fn identity(value: Option<&Value>, last_id: u64) -> Option<u64> {
    number(value).filter(|id| (1..=last_id).contains(id))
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
        fn json(&self) -> Value {
            serde_json::from_slice(&self.bytes()).unwrap()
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

    fn group(list: &SmartCollections, name: &str) -> GroupId {
        let mut found = list.groups().iter().filter(|group| group.name() == name);
        let id = found.next().unwrap().id();
        assert!(found.next().is_none(), "{name}");
        id
    }

    #[test]
    fn a_groups_identity_is_read_only_as_it_is_written() {
        for text in ["1", "18446744073709551615"] {
            assert_eq!(GroupId::parse(text).unwrap().to_string(), text);
        }
        for text in [
            "",
            "0",
            "01",
            "+1",
            "-1",
            "1.0",
            " 1",
            "18446744073709551616",
        ] {
            assert_eq!(GroupId::parse(text), None, "{text}");
        }
    }

    fn collection(list: &SmartCollections, name: &str) -> CollectionId {
        let mut found = list.collections().iter().filter(|e| e.name() == name);
        let id = found.next().unwrap().id();
        assert!(found.next().is_none(), "{name}");
        id
    }

    /// The names of the groups and collections with the name of each one's group, "" at the top.
    fn tree(list: &SmartCollections) -> Vec<(&str, &str)> {
        let name = |place: Option<GroupId>| match place {
            None => "",
            Some(id) => {
                let group = list.groups().iter().find(|group| group.id() == id);
                group.unwrap().name()
            }
        };
        let groups = list.groups().iter().map(|g| (g.name(), name(g.place())));
        let entries = list
            .collections()
            .iter()
            .map(|e| (e.name(), name(e.place())));
        groups.chain(entries).collect()
    }

    /// Birds holds Owls and the collections Osprey and Future, which cannot be opened; Owls holds
    /// Tawny. Trips, Best and Known are at the top.
    fn grouped(dir: &Temp) -> SmartCollections {
        let mut list = dir.open();
        let birds = list.add_group(None, "Birds").unwrap();
        let owls = list.add_group(Some(birds), "Owls").unwrap();
        list.add_group(None, "Trips").unwrap();
        list.add_in(Some(birds), "Osprey", set("osprey")).unwrap();
        list.add_in(Some(birds), "Future", set("future")).unwrap();
        list.add_in(Some(owls), "Tawny", set("tawny")).unwrap();
        list.add("Best", set("best")).unwrap();
        list.add("Known", set("known")).unwrap();
        let mut file = dir.json();
        file["collections"][1]["rules"] = json!([["future", "1.234567890123456789"]]);
        file["collections"][1]["later"] = json!({"a": [1]});
        dir.write(&file);
        let list = dir.open();
        assert_eq!(
            tree(&list),
            [
                ("Birds", ""),
                ("Owls", "Birds"),
                ("Trips", ""),
                ("Osprey", "Birds"),
                ("Future", "Birds"),
                ("Tawny", "Owls"),
                ("Best", ""),
                ("Known", ""),
            ]
        );
        assert!(list.collections()[1].rules().is_none());
        list
    }

    fn same(list: &SmartCollections, other: &SmartCollections) {
        assert_eq!(list.collections(), other.collections());
        assert_eq!(list.groups(), other.groups());
    }

    #[test]
    fn groups_and_places_lie_beside_the_collections_in_the_file() {
        let dir = Temp::new();
        let mut list = dir.open();
        list.add("Best", set("best")).unwrap();
        let file = dir.json();
        let without_groups = |file: &Value| {
            let keys: HashSet<_> = file.as_object().unwrap().keys().cloned().collect();
            keys == HashSet::from(["collections".to_owned(), "last_id".to_owned()])
        };
        assert!(without_groups(&file), "{file}");
        let birds = list.add_group(None, "  Birds ").unwrap();
        let owls = list.add_group(Some(birds), "Owls").unwrap();
        list.add_in(Some(owls), "Tawny", set("tawny")).unwrap();
        let file = dir.json();
        assert_eq!(file["last_id"], "4");
        assert_eq!(
            file["collection_groups"],
            json!([{"id": "2", "name": "Birds"}, {"id": "3", "name": "Owls", "group": "2"}])
        );
        assert_eq!(file["collection_places"], json!([["4", "3"]]));
        assert_eq!(
            file["collections"][1],
            json!({"id": "4", "name": "Tawny", "mode": "all", "rules": [["text", "tawny"]]})
        );
        let bytes = dir.bytes();
        same(&dir.open(), &list);
        assert_eq!(dir.bytes(), bytes);

        // The window's change of a collection keeps its place.
        let tawny = collection(&list, "Tawny");
        list.change(tawny, "Tawny Owl", set("strix")).unwrap();
        assert_eq!(dir.open().collections()[1].place(), Some(owls));
        list.remove(tawny).unwrap();
        list.remove_group(owls).unwrap();
        list.remove_group(birds).unwrap();
        assert!(without_groups(&dir.json()));
    }

    #[test]
    fn a_name_is_taken_only_in_its_own_place_and_among_its_own_kind() {
        let dir = Temp::new();
        let mut list = grouped(&dir);
        let birds = group(&list, "Birds");
        let owls = group(&list, "Owls");
        let trips = group(&list, "Trips");
        let best = collection(&list, "Best");
        let before = dir.bytes();
        for name in ["", "  "] {
            assert!(matches!(
                list.add_group(None, name),
                Err(CollectionError::EmptyName)
            ));
            assert!(matches!(
                list.rename_group(owls, name),
                Err(CollectionError::EmptyName)
            ));
            assert!(matches!(
                list.add_in(Some(owls), name, set("a")),
                Err(CollectionError::EmptyName)
            ));
        }
        for (place, name) in [(None, " bIRDS "), (Some(birds), "OWLS")] {
            assert!(matches!(
                list.add_group(place, name),
                Err(CollectionError::GroupNameInUse)
            ));
        }
        assert!(matches!(
            list.rename_group(trips, "birds"),
            Err(CollectionError::GroupNameInUse)
        ));
        for name in ["OSPREY", "future"] {
            assert!(matches!(
                list.add_in(Some(birds), name, set("a")),
                Err(CollectionError::NameInUse)
            ));
        }
        assert!(matches!(
            list.change(best, "known", set("a")),
            Err(CollectionError::NameInUse)
        ));
        assert_eq!(dir.bytes(), before);
        same(&dir.open(), &list);

        // The same names in another place, and of the other kind in the same place.
        list.add_group(Some(owls), "Birds").unwrap();
        list.add_group(None, "Owls").unwrap();
        list.add_group(None, "Best").unwrap();
        list.add_in(Some(birds), "Owls", set("a")).unwrap();
        list.add_in(Some(owls), "Osprey", set("a")).unwrap();
        list.add("Osprey", set("a")).unwrap();
        list.change(best, "Tawny", set("a")).unwrap();
        list.rename_group(trips, "Osprey").unwrap();
        // Other case of the group's own name.
        list.rename_group(birds, " BIRDS ").unwrap();
        same(&dir.open(), &list);
        assert_eq!(list.groups()[0].name(), "BIRDS");
    }

    #[test]
    fn a_move_goes_to_another_place_or_is_refused_with_its_own_reason() {
        let dir = Temp::new();
        let mut list = grouped(&dir);
        let entry = dir.json()["collections"][1].clone();
        let birds = group(&list, "Birds");
        let owls = group(&list, "Owls");
        let trips = group(&list, "Trips");
        let future = collection(&list, "Future");
        let best = collection(&list, "Best");

        // Everywhere it is already: nothing is written.
        fs::create_dir(dir.0.join("smart-collections.json.tmp")).unwrap();
        list.move_group(birds, None).unwrap();
        list.move_group(owls, Some(birds)).unwrap();
        list.move_collection(best, None).unwrap();
        list.move_collection(future, Some(birds)).unwrap();
        fs::remove_dir(dir.0.join("smart-collections.json.tmp")).unwrap();

        list.move_collection(future, Some(trips)).unwrap();
        list.move_collection(best, Some(owls)).unwrap();
        list.move_group(owls, Some(trips)).unwrap();
        same(&dir.open(), &list);
        assert_eq!(dir.json()["collections"][1], entry);
        assert_eq!(
            tree(&list),
            [
                ("Birds", ""),
                ("Owls", "Trips"),
                ("Trips", ""),
                ("Osprey", "Birds"),
                ("Future", "Trips"),
                ("Tawny", "Owls"),
                ("Best", "Owls"),
                ("Known", ""),
            ]
        );
        list.move_group(owls, None).unwrap();
        list.move_group(owls, Some(birds)).unwrap();
        list.move_group(birds, Some(trips)).unwrap();
        list.add("future", set("a")).unwrap();
        let known = collection(&list, "Known");
        list.add_group(None, "OWLS").unwrap();
        list.add_in(Some(owls), "known", set("a")).unwrap();
        let gone = list.add_group(None, "Gone").unwrap();
        list.remove_group(gone).unwrap();
        let bytes = dir.bytes();

        assert!(matches!(
            list.move_collection(future, None),
            Err(CollectionError::NameInUse)
        ));
        assert!(matches!(
            list.move_collection(known, Some(owls)),
            Err(CollectionError::NameInUse)
        ));
        assert!(matches!(
            list.move_group(owls, None),
            Err(CollectionError::GroupNameInUse)
        ));
        for below in [trips, birds, owls] {
            assert!(matches!(
                list.move_group(trips, Some(below)),
                Err(CollectionError::MoveIntoItself)
            ));
        }
        for refused in [
            list.move_collection(known, Some(gone)),
            list.move_group(owls, Some(gone)),
            list.add_group(Some(gone), "New").map(drop),
            list.add_in(Some(gone), "New", set("a")).map(drop),
        ] {
            assert!(matches!(refused, Err(CollectionError::UnknownPlace)));
        }
        assert_eq!(dir.bytes(), bytes);
        same(&dir.open(), &list);
        list.remove(known).unwrap();
        let bytes = dir.bytes();
        for refused in [
            list.move_group(gone, None),
            list.rename_group(gone, "New"),
            list.remove_group(gone),
            list.move_collection(known, None),
        ] {
            assert!(matches!(refused, Err(CollectionError::UnknownId)));
        }
        assert_eq!(dir.bytes(), bytes);
        same(&dir.open(), &list);
    }

    #[test]
    fn what_a_removed_group_held_moves_up_one_level_with_its_names() {
        let dir = Temp::new();
        let mut list = grouped(&dir);
        let birds = group(&list, "Birds");
        let owls = group(&list, "Owls");
        list.add_in(Some(owls), "osprey", set("a")).unwrap();
        list.add_group(Some(owls), "OWLS").unwrap();
        list.add("Future", set("b")).unwrap();
        let before = dir.json();
        let entries = list.collections().len();

        list.remove_group(owls).unwrap();
        same(&dir.open(), &list);
        assert_eq!(
            tree(&list),
            [
                ("Birds", ""),
                ("Trips", ""),
                ("OWLS", "Birds"),
                ("Osprey", "Birds"),
                ("Future", "Birds"),
                ("Tawny", "Birds"),
                ("Best", ""),
                ("Known", ""),
                ("osprey", "Birds"),
                ("Future", ""),
            ]
        );
        list.remove_group(birds).unwrap();
        same(&dir.open(), &list);
        assert!(list.collections().iter().all(|e| e.place().is_none()));
        assert_eq!(list.collections().len(), entries);
        assert_eq!(list.groups().len(), 2);
        // Not one entry has been changed, the one that cannot be opened neither.
        assert_eq!(dir.json()["collections"], before["collections"]);

        // Equal names left by it do not stop a change that keeps the name.
        let osprey = list.collections()[0].id();
        list.change(osprey, "Osprey", set("edited")).unwrap();
    }

    #[test]
    fn a_change_of_a_group_that_is_not_saved_leaves_the_list_and_the_file() {
        type Change = fn(&mut SmartCollections) -> Result<(), CollectionError>;
        let changes: [(&str, Change); 7] = [
            ("add_in", |list| {
                let birds = group(list, "Birds");
                list.add_in(Some(birds), "New", set("a")).map(drop)
            }),
            ("add_group", |list| list.add_group(None, "New").map(drop)),
            ("rename_group", |list| {
                list.rename_group(group(list, "Birds"), "New")
            }),
            ("move_group", |list| {
                list.move_group(group(list, "Owls"), None)
            }),
            ("move_collection", |list| {
                list.move_collection(collection(list, "Future"), None)
            }),
            ("remove_group", |list| {
                list.remove_group(group(list, "Birds"))
            }),
            ("change", |list| {
                list.change(collection(list, "Osprey"), "New", set("a"))
            }),
        ];
        for (name, change) in changes {
            let dir = Temp::new();
            let mut list = grouped(&dir);
            let bytes = dir.bytes();
            let blocked = dir.0.join("smart-collections.json.tmp");
            fs::create_dir(&blocked).unwrap();
            let failed = change(&mut list);
            assert!(matches!(failed, Err(CollectionError::Save(_))), "{name}");
            assert_eq!(dir.bytes(), bytes, "{name}");
            same(&list, &dir.open());
            fs::remove_dir(&blocked).unwrap();

            let before = dir.open();
            dir.open().add("Theirs", set("x")).unwrap();
            let theirs = dir.bytes();
            let refused = change(&mut list);
            assert!(
                matches!(refused, Err(CollectionError::FileChanged)),
                "{name}"
            );
            assert_eq!(dir.bytes(), theirs, "{name}");
            same(&list, &before);

            // The list can still be changed and saved.
            fs::write(dir.path(), &bytes).unwrap();
            change(&mut list).unwrap();
            same(&list, &dir.open());

            let saved = dir.bytes();
            let mut list = dir.open();
            let birds = list.groups()[0].id();
            let osprey = list.collections()[0].id();
            list.close();
            assert!(list.groups().is_empty() && list.collections().is_empty());
            for refused in [
                list.add_in(Some(birds), "Other", set("a")).map(drop),
                list.add_group(None, "Other").map(drop),
                list.rename_group(birds, "Other"),
                list.move_group(birds, None),
                list.move_collection(osprey, None),
                list.remove_group(birds),
            ] {
                assert!(matches!(refused, Err(CollectionError::Closed)));
            }
            assert_eq!(dir.bytes(), saved);
        }
    }

    #[test]
    fn a_folder_rule_follows_in_a_group_and_a_move_saves_its_new_place() {
        let in_folder = |folder| RuleSet::new(Match::All, vec![place("disk", folder)]).unwrap();
        let dir = Temp::new();
        let mut list = dir.open();
        let outer = list.add_group(None, "Outer").unwrap();
        let inner = list.add_group(Some(outer), "Inner").unwrap();
        list.add_in(Some(inner), "One", in_folder("Sommar"))
            .unwrap();
        let blocked = dir.0.join("smart-collections.json.tmp");
        fs::create_dir(&blocked).unwrap();
        assert_eq!(list.follow(&renamed("Sommar", "Nytt")), ["One"]);
        assert!(list.save_followed().is_err());
        assert!(list.remove_group(inner).is_err());
        assert_eq!(list.unsaved_names(), ["One"]);
        assert_eq!(list.collections()[0].place(), Some(inner));
        fs::remove_dir(&blocked).unwrap();
        list.remove_group(inner).unwrap();
        assert!(list.unsaved_names().is_empty());
        let saved = dir.open();
        same(&saved, &list);
        assert_eq!(saved.collections()[0].rules(), Some(&in_folder("Nytt")));
        assert_eq!(saved.collections()[0].place(), Some(outer));
        assert_eq!(list.follow(&renamed("Nytt", "Igen")), ["One"]);
        list.save_followed().unwrap();
        same(&dir.open(), &list);
    }

    #[test]
    fn groups_and_collections_never_get_an_identity_that_was_used() {
        let dir = Temp::new();
        let mut used = HashSet::new();
        for round in 0..3 {
            let mut list = dir.open();
            let id = list.add_group(None, "Group").unwrap();
            let inner = list.add_in(Some(id), "One", set("x")).unwrap();
            let last = list.add_group(Some(id), "Last").unwrap();
            for id in [id.0, inner.0, last.0] {
                assert!(used.insert(id), "{round}: {id}");
            }
            list.rename_group(id, "Renamed").unwrap();
            assert_eq!(group(&list, "Renamed"), id);
            list.remove_group(last).unwrap();
            list.remove(inner).unwrap();
            list.remove_group(id).unwrap();
        }
        let mut file = dir.json();
        assert_eq!(file["last_id"], "9");
        file["last_id"] = json!(u64::MAX.to_string());
        dir.write(&file);
        assert!(matches!(
            dir.open().add_group(None, "Group"),
            Err(CollectionError::IdExhausted)
        ));
    }

    /// What a RawStride from before the groups demands of a file and does with it: `change` gets
    /// the last identity and the collections, and everything beside them is written back.
    fn saved_by_an_older_version(dir: &Temp, change: impl FnOnce(&mut u64, &mut Vec<Value>)) {
        let Value::Object(mut root) = dir.json() else {
            panic!("no object");
        };
        let mut last_id: u64 = root["last_id"].as_str().unwrap().parse().unwrap();
        let Some(Value::Array(mut entries)) = root.remove("collections") else {
            panic!("no list");
        };
        let mut ids = HashSet::new();
        for entry in &entries {
            assert_eq!(entry.as_object().unwrap().len(), 4, "not opened: {entry}");
            assert!(entry["name"].is_string() && entry["mode"].is_string());
            assert!(entry["rules"].is_array());
            let id: u64 = entry["id"].as_str().unwrap().parse().unwrap();
            assert!((1..=last_id).contains(&id) && ids.insert(id));
        }
        change(&mut last_id, &mut entries);
        root.insert("last_id".into(), json!(last_id.to_string()));
        root.insert("collections".into(), Value::Array(entries));
        dir.write(&Value::Object(root));
    }

    #[test]
    fn an_older_version_opens_every_collection_and_keeps_the_groups() {
        let dir = Temp::new();
        let mut list = dir.open();
        let birds = list.add_group(None, "Birds").unwrap();
        let osprey = list.add_in(Some(birds), "Osprey", set("a")).unwrap();
        let eagle = list.add_in(Some(birds), "Eagle", set("b")).unwrap();
        // The last identity is a group's.
        let owls = list.add_group(Some(birds), "Owls").unwrap();
        let before = dir.json();
        saved_by_an_older_version(&dir, |last_id, entries| {
            entries.retain(|entry| entry["name"] != "Osprey");
            *last_id += 1;
            entries.push(json!({
                "id": last_id.to_string(), "name": "Theirs", "mode": "any", "rules": [["text", "x"]],
            }));
        });
        let kept = dir.json();
        assert_eq!(kept["collection_groups"], before["collection_groups"]);
        assert_eq!(kept["collection_places"], before["collection_places"]);

        let mut list = dir.open();
        assert_eq!(
            tree(&list),
            [
                ("Birds", ""),
                ("Owls", "Birds"),
                ("Eagle", "Birds"),
                ("Theirs", "")
            ]
        );
        assert!(list.collections().iter().all(|e| e.rules().is_some()));
        assert_eq!((group(&list, "Owls"), list.groups()[0].id()), (owls, birds));
        let theirs = collection(&list, "Theirs");
        assert!(![osprey.0, eagle.0, birds.0, owls.0].contains(&theirs.0));
        // What is left of the removed collection's place goes with the next save.
        let new = list.add("Osprey", set("c")).unwrap();
        assert_ne!(new, osprey);
        assert_eq!(
            dir.json()["collection_places"],
            json!([[eagle.0.to_string(), birds.0.to_string()]])
        );
        same(&dir.open(), &list);
    }

    #[test]
    fn damaged_groups_and_places_never_give_a_writable_list() {
        for (groups, places, reason) in [
            (json!({}), None, CollectionError::InvalidGroups),
            (json!(null), None, CollectionError::InvalidGroups),
            (json!(["2"]), None, CollectionError::InvalidGroupId),
            (
                json!([{"name": "a"}]),
                None,
                CollectionError::InvalidGroupId,
            ),
            (
                json!([{"id": 2, "name": "a"}]),
                None,
                CollectionError::InvalidGroupId,
            ),
            (
                json!([{"id": "0", "name": "a"}]),
                None,
                CollectionError::InvalidGroupId,
            ),
            (
                json!([{"id": "02", "name": "a"}]),
                None,
                CollectionError::InvalidGroupId,
            ),
            (
                json!([{"id": "6", "name": "a"}]),
                None,
                CollectionError::InvalidGroupId,
            ),
            (
                json!([{"id": "2"}]),
                None,
                CollectionError::InvalidGroupName,
            ),
            (
                json!([{"id": "2", "name": " "}]),
                None,
                CollectionError::InvalidGroupName,
            ),
            (
                json!([{"id": "2", "name": 2}]),
                None,
                CollectionError::InvalidGroupName,
            ),
            (
                json!([{"id": "2", "name": "a"}, {"id": "2", "name": "b"}]),
                None,
                CollectionError::DuplicateGroupId,
            ),
            (
                json!([{"id": "1", "name": "a"}]),
                None,
                CollectionError::DuplicateGroupId,
            ),
            (
                json!([{"id": "2", "name": "a", "group": 3}]),
                None,
                CollectionError::InvalidPlace,
            ),
            (
                json!([{"id": "2", "name": "a", "group": null}]),
                None,
                CollectionError::InvalidPlace,
            ),
            (
                json!([{"id": "2", "name": "a", "group": "6"}]),
                None,
                CollectionError::InvalidPlace,
            ),
            (
                json!([]),
                Some(json!({"1": "2"})),
                CollectionError::InvalidPlace,
            ),
            (
                json!([]),
                Some(json!(["1", "2"])),
                CollectionError::InvalidPlace,
            ),
            (
                json!([]),
                Some(json!([["1"]])),
                CollectionError::InvalidPlace,
            ),
            (
                json!([]),
                Some(json!([["1", "2", "3"]])),
                CollectionError::InvalidPlace,
            ),
            (
                json!([]),
                Some(json!([["1", 2]])),
                CollectionError::InvalidPlace,
            ),
            (
                json!([]),
                Some(json!([["01", "2"]])),
                CollectionError::InvalidPlace,
            ),
            (
                json!([]),
                Some(json!([["1", "0"]])),
                CollectionError::InvalidPlace,
            ),
            (
                json!([]),
                Some(json!([["6", "2"]])),
                CollectionError::InvalidPlace,
            ),
            (
                json!([{"id": "2", "name": "a"}]),
                Some(json!([["1", "2"], ["1", "2"]])),
                CollectionError::DuplicatePlace,
            ),
        ] {
            let dir = Temp::new();
            let mut file = json!({"last_id": "5", "collections": [
                {"id": "1", "name": "One", "mode": "all", "rules": [["text", "x"]]},
            ]});
            file[GROUPS] = groups;
            if let Some(places) = places {
                file[PLACES] = places;
            }
            let bytes = file.to_string();
            fs::write(dir.path(), &bytes).unwrap();
            let error = SmartCollections::open(Some(dir.path()))
                .and_then(|mut list| list.add_group(None, "new"))
                .expect_err(&bytes);
            assert_eq!(
                std::mem::discriminant(&error),
                std::mem::discriminant(&reason),
                "{error:?}: {bytes}"
            );
            assert_eq!(dir.bytes(), bytes.as_bytes());
        }
    }

    #[test]
    fn a_place_that_is_not_in_the_file_is_the_top_level() {
        let dir = Temp::new();
        let entry =
            |id: &str| json!({"id": id, "name": id, "mode": "all", "rules": [["text", "x"]]});
        dir.write(&json!({
            "last_id": "9",
            "collections": [entry("1"), entry("2"), entry("3"), entry("4")],
            "collection_groups": [
                {"id": "5", "name": "lost", "group": "9"},
                {"id": "6", "name": "in a collection", "group": "1"},
                {"id": "7", "name": "kept", "group": "5"},
            ],
            // 8 is no longer there, and 5 is a group.
            "collection_places": [["1", "9"], ["2", "3"], ["3", "7"], ["8", "7"], ["5", "7"]],
        }));
        let bytes = dir.bytes();
        let mut list = dir.open();
        let expected = [
            ("lost", ""),
            ("in a collection", ""),
            ("kept", "lost"),
            ("1", ""),
            ("2", ""),
            ("3", "kept"),
            ("4", ""),
        ];
        assert_eq!(tree(&list), expected);
        assert_eq!(dir.bytes(), bytes, "not written by being read");
        list.rename_group(GroupId(7), "kept").unwrap();
        assert_eq!(tree(&dir.open()), expected);
        let file = dir.json();
        assert_eq!(file["collection_places"], json!([["3", "7"]]));
        assert_eq!(
            file["collection_groups"],
            json!([
                {"id": "5", "name": "lost"},
                {"id": "6", "name": "in a collection"},
                {"id": "7", "name": "kept", "group": "5"},
            ])
        );
    }

    #[test]
    fn groups_in_a_ring_are_at_the_top_and_what_is_below_them_stays() {
        for size in 1..=3_u64 {
            // The ring is read from its own groups first, and from the group below it first.
            for below_first in [false, true] {
                let dir = Temp::new();
                let mut groups: Vec<_> = (1..=size)
                    .map(|n| {
                        let next = (n % size + 1).to_string();
                        json!({"id": n.to_string(), "name": format!("ring {n}"), "group": next})
                    })
                    .collect();
                let below = [
                    json!({"id": "4", "name": "below", "group": "1"}),
                    json!({"id": "5", "name": "deeper", "group": "4"}),
                ];
                let at = if below_first { 0 } else { groups.len() };
                groups.splice(at..at, below);
                dir.write(&json!({
                    "last_id": "8",
                    "collections": [
                        {"id": "6", "name": "in", "mode": "all", "rules": [["text", "x"]]},
                        {"id": "7", "name": "under", "mode": "all", "rules": [["text", "x"]]},
                    ],
                    "collection_groups": groups,
                    "collection_places": [["6", "1"], ["7", "5"]],
                }));
                let bytes = dir.bytes();
                let mut list = dir.open();
                assert_eq!(dir.bytes(), bytes);
                let expected = list.groups().to_vec();
                assert_eq!(expected.len() as u64, size + 2);
                for group in &expected {
                    let place = match group.id().0 {
                        4 => Some(GroupId(1)),
                        5 => Some(GroupId(4)),
                        _ => None,
                    };
                    assert_eq!(group.place(), place, "{size}: {}", group.name());
                }
                let places: Vec<_> = list.collections().iter().map(|e| e.place()).collect();
                assert_eq!(places, [Some(GroupId(1)), Some(GroupId(5))]);
                list.add("New", set("a")).unwrap();
                same(&dir.open(), &list);
                assert_eq!(list.groups(), expected);
                let saved = dir.json();
                let with_place = saved["collection_groups"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|group| group.get("group").is_some());
                assert_eq!(with_place.count(), 2);
            }
        }
    }

    #[test]
    fn unknown_fields_of_a_group_survive_every_save() {
        let dir = Temp::new();
        let mut list = grouped(&dir);
        let mut file = dir.json();
        file["collection_groups"][1]["colour"] = json!({"a": [1, null]});
        file["collection_groups"][1]["order"] = json!("1.234567890123456789");
        dir.write(&file);
        list.close();
        let mut list = dir.open();
        let owls = group(&list, "Owls");
        let kept = |list: &SmartCollections| {
            let file = dir.json();
            let groups = file["collection_groups"].as_array().unwrap();
            let id = json!(owls.0.to_string());
            let group = groups.iter().find(|group| group["id"] == id).unwrap();
            assert_eq!(group["colour"], json!({"a": [1, null]}));
            assert_eq!(group["order"], "1.234567890123456789");
            same(&dir.open(), list);
        };
        list.add("New", set("a")).unwrap();
        kept(&list);
        list.rename_group(owls, "Night").unwrap();
        kept(&list);
        list.move_group(owls, Some(group(&list, "Trips"))).unwrap();
        kept(&list);
        list.remove_group(group(&list, "Trips")).unwrap();
        kept(&list);
        list.remove_group(group(&list, "Birds")).unwrap();
        kept(&list);
        assert_eq!(list.groups()[0].place(), None);
    }

    #[test]
    fn thousands_of_groups_in_each_other_are_read_changed_and_saved() {
        const DEPTH: u64 = 20_000;
        for ring in [false, true] {
            let dir = Temp::new();
            let mut groups: Vec<_> = (1..=DEPTH)
                .map(|n| json!({"id": n.to_string(), "name": "g", "group": (n + 1).to_string()}))
                .collect();
            if ring {
                groups[DEPTH as usize - 1]["group"] = json!("1");
            }
            dir.write(&json!({
                "last_id": (DEPTH + 1).to_string(), "collections": [], "collection_groups": groups,
            }));
            let mut list = dir.open();
            let tops = list.groups().iter().filter(|g| g.place().is_none());
            assert_eq!(tops.count(), if ring { DEPTH as usize } else { 1 });
            if ring {
                continue;
            }
            let (deepest, top) = (GroupId(1), GroupId(DEPTH));
            let id = list.add_in(Some(deepest), "One", set("a")).unwrap();
            assert!(matches!(
                list.move_group(top, Some(deepest)),
                Err(CollectionError::MoveIntoItself)
            ));
            let side = list.add_group(None, "side").unwrap();
            list.move_group(top, Some(side)).unwrap();
            list.remove_group(deepest).unwrap();
            list.move_collection(id, None).unwrap();
            list.remove_group(top).unwrap();
            assert_eq!(list.groups().len() as u64, DEPTH - 1);
            same(&dir.open(), &list);
        }
    }

    #[test]
    fn a_change_and_a_move_are_one_write_checked_in_the_new_place() {
        let dir = Temp::new();
        let mut list = grouped(&dir);
        let (birds, owls) = (group(&list, "Birds"), group(&list, "Owls"));
        let trips = group(&list, "Trips");
        list.add_in(Some(owls), "Best", set("other")).unwrap();
        let best = list.collections().iter().find(|e| e.place().is_none());
        let best = best.unwrap().id();
        let bytes = dir.bytes();
        // Its own name counts as a new one there; the group is checked first.
        for (place, name) in [
            (Some(owls), "Best"),
            (Some(owls), " bEST "),
            (Some(owls), "tawny"),
            (Some(birds), "OSPREY"),
            (None, "Known"),
        ] {
            assert!(
                matches!(
                    list.change_in(best, place, name, set("best")),
                    Err(CollectionError::NameInUse)
                ),
                "{name}"
            );
        }
        assert!(matches!(
            list.change_in(best, Some(GroupId(999)), "Best", set("best")),
            Err(CollectionError::UnknownPlace)
        ));
        assert!(matches!(
            list.change_in(CollectionId(999), None, "Best", set("best")),
            Err(CollectionError::UnknownId)
        ));
        let future = collection(&list, "Future");
        assert!(matches!(
            list.change_in(future, None, "Future", set("best")),
            Err(CollectionError::Unavailable)
        ));
        assert_eq!(dir.bytes(), bytes);

        list.change_in(best, Some(trips), "Best", set("new"))
            .unwrap();
        list.change_in(best, Some(owls), "Other", set("newer"))
            .unwrap();
        same(&list, &dir.open());
        let moved = list.collections().iter().find(|e| e.id() == best).unwrap();
        assert_eq!((moved.name(), moved.place()), ("Other", Some(owls)));
        assert_eq!(moved.rules(), Some(&set("newer")));
        // Without a move it stays there.
        list.change(best, "Other", set("newest")).unwrap();
        let kept = list.collections().iter().find(|e| e.id() == best).unwrap();
        assert_eq!(kept.place(), Some(owls));
        same(&list, &dir.open());
    }

    #[test]
    fn a_groups_path_begins_at_the_top_and_is_empty_for_none() {
        let dir = Temp::new();
        let list = grouped(&dir);
        let names = |place| -> Vec<_> {
            let path = list.path(place).into_iter();
            path.map(CollectionGroup::name).collect()
        };
        assert_eq!(names(Some(group(&list, "Owls"))), ["Birds", "Owls"]);
        assert_eq!(names(Some(group(&list, "Trips"))), ["Trips"]);
        assert!(names(None).is_empty());
        assert!(names(Some(GroupId(999))).is_empty());
    }

    #[test]
    fn moved_and_unsaved_collections_are_known_by_their_identities() {
        let dir = Temp::new();
        let mut list = dir.open();
        let in_folder = |folder| RuleSet::new(Match::All, vec![place("disk", folder)]).unwrap();
        let birds = list.add_group(None, "Birds").unwrap();
        let one = list.add_in(Some(birds), "Same", in_folder("Sommar"));
        let two = list.add("Same", in_folder(r"Sommar\Dag"));
        list.add("Other", in_folder("Vinter")).unwrap();
        let ids = [one.unwrap(), two.unwrap()];
        assert_eq!(list.follow_ids(&renamed("Sommar", "Nytt")), ids);
        assert_eq!(list.unsaved_ids(), ids);
        assert_eq!(list.unsaved_names(), ["Same", "Same"]);
        assert_eq!(list.follow_ids(&renamed("Nytt", "Sommar")), ids);
        assert!(list.unsaved_ids().is_empty(), "back as the file has them");
        assert_eq!(list.follow(&renamed("Sommar", "Nytt")), ["Same", "Same"]);
    }
}
