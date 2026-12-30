//! The drafts of the windows that make or edit a smart collection (ADR 0030 §5.10, K-Q180, K-Q181,
//! K-Q184) or a group of them (K-Q190, K-Q223, K-Q228) or move one to a group (K-Q224), without UI
//! or I/O, and what a tab fills a collection's in with (K-Q183). A rule the user has not touched is
//! saved exactly as it was.

use std::collections::{BTreeSet, HashMap};

use rawstride_catalog::Change;
use rawstride_core::normalized_text;
use rawstride_core::rating_filter::{Filter, LabelFilter, StarCondition, StarFilter};
use rawstride_core::smart_collection::{Match, Rule, RuleError, RuleSet};

use crate::catalog_tab::CatalogKind;
use crate::collection_numbers::NumberedRow;
use crate::filter_window::{DraftRow, Missing};
use crate::library_catalog::{CatalogRow, CatalogRowId, LibraryCatalog};
use crate::library_text::{
    collection_in_group_text, group_path_text, move_collection_text, move_group_text,
};
use crate::meta_filter::Field;
use crate::smart_collections::{
    CollectionError, CollectionGroup, CollectionId, GroupId, SmartCollection, SmartCollections,
    checked_group_name, checked_name, followed_place, followed_rule,
};
use crate::tabs::Tab;

/// What a rule looks at: a field of "Filter…", or one of the four beside them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleField {
    /// The fields of the search box.
    AnyText,
    Rating,
    Label,
    /// A folder with its subfolders, or a whole disk.
    Folder,
    Row(Field),
}

impl RuleField {
    /// The fields that can be chosen beside those of "Filter…".
    pub const BESIDE_ROWS: [Self; 4] = [Self::AnyText, Self::Rating, Self::Label, Self::Folder];
}

/// The folder of a rule. An empty `folder` is everything on the disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleFolder {
    pub volume_key: String,
    pub folder: String,
    /// The folder's path as shown.
    pub shown: String,
}

/// The open list of the catalog's folders for one rule.
#[derive(Clone, Debug)]
pub struct RuleFolders {
    /// The rule's index.
    rule: usize,
    pub expansion: LibraryCatalog,
    pub selected: Option<CatalogRowId>,
    /// The selected row, or the first one, is to be shown and given the keyboard.
    pub reveal: bool,
}

/// A rule's condition and value as the window shows them.
#[derive(Clone, Debug)]
pub enum RuleDraft {
    AnyText(String),
    Rating(StarFilter, StarCondition),
    Label(LabelFilter),
    /// `None` until a folder has been chosen.
    Folder(Option<RuleFolder>),
    Row(DraftRow),
}

#[derive(Clone, Debug)]
pub struct DraftRule {
    draft: RuleDraft,
    /// The rule as Edit opened it, or as the tab filled it in.
    opened: Option<Rule>,
}

impl DraftRule {
    fn new() -> Self {
        Self {
            draft: RuleDraft::Row(DraftRow::new(Field::FileName)),
            opened: None,
        }
    }

    fn open(rule: &Rule, folder_text: &impl Fn(&str, &str) -> String) -> Self {
        let draft = match rule {
            Rule::AnyText(text) => RuleDraft::AnyText(text.clone()),
            Rule::Rating(stars, condition) => RuleDraft::Rating(*stars, *condition),
            Rule::Label(labels) => RuleDraft::Label(*labels),
            Rule::Folder { volume_key, folder } => RuleDraft::Folder(Some(RuleFolder {
                volume_key: volume_key.clone(),
                folder: folder.clone(),
                shown: folder_text(volume_key, folder),
            })),
            Rule::Row(row) => RuleDraft::Row(DraftRow::from_row(row)),
        };
        Self {
            draft,
            opened: Some(rule.clone()),
        }
    }

    pub fn field(&self) -> RuleField {
        match &self.draft {
            RuleDraft::AnyText(_) => RuleField::AnyText,
            RuleDraft::Rating(..) => RuleField::Rating,
            RuleDraft::Label(_) => RuleField::Label,
            RuleDraft::Folder(_) => RuleField::Folder,
            RuleDraft::Row(row) => RuleField::Row(row.field()),
        }
    }

    pub fn draft_mut(&mut self) -> &mut RuleDraft {
        &mut self.draft
    }

    /// Moves the rule's folder, and the rule as it was opened, as the catalog has made `change`.
    fn follow(&mut self, change: &Change, folder_text: &impl Fn(&str, &str) -> String) {
        if let Some(opened) = &mut self.opened
            && let Some(followed) = followed_rule(opened, change)
        {
            *opened = followed;
        }
        if let RuleDraft::Folder(Some(place)) = &mut self.draft
            && let Some((volume_key, folder)) =
                followed_place(&place.volume_key, &place.folder, change)
        {
            *place = RuleFolder {
                shown: folder_text(&volume_key, &folder),
                volume_key,
                folder,
            };
        }
    }

    /// Changes the field, clearing the value; a condition both fields have is kept.
    pub fn set_field(&mut self, field: RuleField) {
        if self.field() == field {
            return;
        }
        self.draft = match (field, &mut self.draft) {
            (RuleField::Folder, _) => RuleDraft::Folder(None),
            (RuleField::Row(field), RuleDraft::Row(row)) => {
                row.set_field(field);
                return;
            }
            (RuleField::Row(field), _) => RuleDraft::Row(DraftRow::new(field)),
            (RuleField::AnyText, _) => RuleDraft::AnyText(String::new()),
            (RuleField::Rating, _) => {
                RuleDraft::Rating(StarFilter::Stars(1), StarCondition::AtLeast)
            }
            (RuleField::Label, _) => RuleDraft::Label(LabelFilter::all()),
        };
    }

    /// The rule as saved, or what it still needs. An untouched rule never needs anything.
    pub fn rule(&self) -> Result<Rule, Missing> {
        Ok(match (&self.draft, &self.opened) {
            (RuleDraft::Row(row), Some(Rule::Row(opened))) => Rule::Row(row.to_row_from(opened)?),
            (RuleDraft::Row(row), _) => Rule::Row(row.to_row()?),
            // The condition says something only of a number of stars.
            (RuleDraft::Rating(stars, _), Some(opened @ Rule::Rating(before, _)))
                if stars == before && !matches!(stars, StarFilter::Stars(_)) =>
            {
                opened.clone()
            }
            (RuleDraft::Rating(StarFilter::All, _), _) => return Err(Missing::Pick),
            (RuleDraft::Rating(stars, condition), _) => Rule::Rating(*stars, *condition),
            (RuleDraft::Label(labels), _) if labels.is_all() => return Err(Missing::Pick),
            (RuleDraft::Label(labels), _) => Rule::Label(*labels),
            (RuleDraft::AnyText(text), _) if text.trim().is_empty() => return Err(Missing::Value),
            (RuleDraft::AnyText(text), _) => Rule::AnyText(text.clone()),
            (RuleDraft::Folder(None), _) => return Err(Missing::Folder),
            (RuleDraft::Folder(Some(place)), _) => Rule::Folder {
                volume_key: place.volume_key.clone(),
                folder: place.folder.clone(),
            },
        })
    }
}

/// The names of the collections `ids` for a text to the user, each with its group when another
/// collection has the name too (ADR 0030 K-Q191).
pub fn collection_names(list: &SmartCollections, ids: &[CollectionId]) -> Vec<String> {
    let mut same: HashMap<String, usize> = HashMap::new();
    for collection in list.collections() {
        *same.entry(normalized_text(collection.name())).or_default() += 1;
    }
    let by_id: HashMap<_, _> = list
        .collections()
        .iter()
        .map(|collection| (collection.id(), collection))
        .collect();
    ids.iter()
        .filter_map(|id| by_id.get(id))
        .map(|collection| {
            let name = collection.name();
            if same
                .get(&normalized_text(name))
                .is_none_or(|&same| same < 2)
            {
                return name.to_owned();
            }
            collection_in_group_text(name, &names(list.path(collection.place())))
        })
        .collect()
}

/// The name of a group for a text to the user, with the groups above it when another group has the
/// name too, as `collection_names`; `None` for one that is not in the list.
pub fn group_name(list: &SmartCollections, id: GroupId) -> Option<String> {
    let group = list.groups().iter().find(|group| group.id() == id)?;
    let key = normalized_text(group.name());
    let mut others = list.groups().iter().filter(|other| other.id() != id);
    Some(
        if others.any(|other| normalized_text(other.name()) == key) {
            collection_in_group_text(group.name(), &names(list.path(group.place())))
        } else {
            group.name().to_owned()
        },
    )
}

fn names<'a>(groups: impl IntoIterator<Item = &'a CollectionGroup>) -> Vec<&'a str> {
    groups.into_iter().map(CollectionGroup::name).collect()
}

/// The open list of the groups for the field Group, or of the window of Move to Group…. It has a
/// folding of its own, so that nothing in the library is unfolded by it.
#[derive(Clone, Debug)]
pub struct GroupList {
    pub unfolded: BTreeSet<GroupId>,
    /// The selected group; `None` for Top Level. One that is gone has no row.
    pub selected: Option<GroupId>,
    /// The selected row is to be shown and given the keyboard.
    pub reveal: bool,
}

/// The field Group of a window: the group that something is saved in (ADR 0030 K-Q228). The
/// default is Top Level.
#[derive(Clone, Debug, Default)]
pub struct GroupField {
    /// The group with those above it, the top one first, as they were when the window opened or
    /// the group was chosen; empty for Top Level. An identity alone is not enough: a file that is
    /// read again can have another group with it.
    chosen: Vec<CollectionGroup>,
    /// The window started with the group, and nothing has been chosen.
    starting: bool,
    list: Option<GroupList>,
}

impl GroupField {
    /// The group that something is in.
    pub fn at(list: &SmartCollections, place: Option<GroupId>) -> Self {
        Self {
            chosen: list.path(place).into_iter().cloned().collect(),
            ..Self::default()
        }
    }

    /// The group that something new starts in, for as long as there is such a group.
    pub fn starting(list: &SmartCollections, place: Option<GroupId>) -> Self {
        Self {
            starting: true,
            ..Self::at(list, place)
        }
    }

    /// The group; `None` for Top Level.
    pub fn place(&self) -> Option<GroupId> {
        self.chosen.last().map(CollectionGroup::id)
    }

    /// The group with those above it.
    pub fn text(&self) -> String {
        group_path_text(&names(&self.chosen))
    }

    /// Whether the group and all those above it are in `list` as they were.
    pub fn check(&self, list: &SmartCollections) -> Result<(), SaveBlocked> {
        let now = list.path(self.place());
        if now.len() == self.chosen.len() && now.into_iter().eq(&self.chosen) {
            Ok(())
        } else if list
            .groups()
            .iter()
            .any(|group| Some(group.id()) == self.place())
        {
            Err(SaveBlocked::PlaceChanged)
        } else {
            Err(SaveBlocked::PlaceGone)
        }
    }

    /// The file has been read again: the list of groups was made of the old one, and a group that
    /// the window only started with and that is gone gives way to Top Level.
    pub fn read_again(&mut self, list: &SmartCollections) {
        self.list = None;
        if self.starting && self.check(list) == Err(SaveBlocked::PlaceGone) {
            self.chosen.clear();
        }
    }

    /// Opens the list of the groups, unfolded only as far as the group is seen in it. A group that
    /// is gone is not selected there: Top Level is.
    pub fn open_list(&mut self, list: &SmartCollections) {
        let mut above = list.path(self.place());
        let selected = above.pop().map(CollectionGroup::id);
        self.list = Some(GroupList {
            unfolded: above.into_iter().map(CollectionGroup::id).collect(),
            selected,
            reveal: true,
        });
    }

    pub fn list_open(&self) -> bool {
        self.list.is_some()
    }

    pub fn list_mut(&mut self) -> Option<&mut GroupList> {
        self.list.as_mut()
    }

    pub fn close_list(&mut self) {
        self.list = None;
    }

    /// Takes the group selected in the list, and closes the list.
    pub fn choose(&mut self, list: &SmartCollections) {
        if let Some(GroupList { selected, .. }) = self.list.take() {
            *self = Self::at(list, selected);
        }
    }
}

/// The draft of a new group, or of a group's new name (ADR 0030 K-Q190, K-Q223).
#[derive(Clone, Debug)]
pub struct GroupDraft {
    pub name: String,
    /// The group as Rename… opened it; `None` for a new one.
    edited: Option<CollectionGroup>,
    /// Where a new group is made. A renamed one stays where it is.
    pub group: GroupField,
}

impl GroupDraft {
    pub fn new(group: GroupField) -> Self {
        Self {
            name: String::new(),
            edited: None,
            group,
        }
    }

    pub fn rename(group: &CollectionGroup) -> Self {
        Self {
            name: group.name().to_owned(),
            edited: Some(group.clone()),
            group: GroupField::default(),
        }
    }

    /// The renamed group; `None` for a new one.
    pub fn edited(&self) -> Option<GroupId> {
        self.edited.as_ref().map(CollectionGroup::id)
    }

    /// Why the draft cannot be saved in `list`, that of the file as last read.
    pub fn check(&self, list: &SmartCollections) -> Result<(), SaveBlocked> {
        let place = match &self.edited {
            None => {
                self.group.check(list)?;
                self.group.place()
            }
            Some(edited) => match list.groups().iter().find(|now| now.id() == edited.id()) {
                None => return Err(SaveBlocked::GroupGone),
                Some(now) if now != edited => return Err(SaveBlocked::GroupChanged),
                Some(now) => now.place(),
            },
        };
        match checked_group_name(list.groups(), place, self.edited(), &self.name) {
            Ok(_) => Ok(()),
            Err(CollectionError::EmptyName) => Err(SaveBlocked::EmptyName),
            Err(_) => Err(SaveBlocked::GroupNameInUse),
        }
    }
}

/// What Move to Group… moves, as it was when the window opened.
#[derive(Clone, Debug)]
enum Moved {
    Collection(SmartCollection),
    Group(CollectionGroup),
}

/// The draft of the window of Move to Group… (ADR 0030 K-Q190, K-Q224). Its list of the groups is
/// open for as long as the window is.
#[derive(Clone, Debug)]
pub struct MoveDraft {
    moved: Moved,
    /// The name with its group when it is not the only one.
    name: String,
    /// The group of the row that was clicked last, as it was then; where the moved one is until a
    /// row is clicked.
    to: GroupField,
}

impl MoveDraft {
    /// `None` when `row` is not in the list.
    pub fn new(list: &SmartCollections, row: NumberedRow) -> Option<Self> {
        let (moved, place, name) = match row {
            NumberedRow::Collection(id) => {
                let collection = list.collections().iter().find(|now| now.id() == id)?;
                (
                    Moved::Collection(collection.clone()),
                    collection.place(),
                    collection_names(list, &[id]).pop()?,
                )
            }
            NumberedRow::Group(id) => {
                let group = list.groups().iter().find(|now| now.id() == id)?;
                (
                    Moved::Group(group.clone()),
                    group.place(),
                    group_name(list, id)?,
                )
            }
        };
        let mut to = GroupField::at(list, place);
        to.open_list(list);
        Some(Self { moved, name, to })
    }

    pub fn row(&self) -> NumberedRow {
        match &self.moved {
            Moved::Collection(collection) => collection.id().into(),
            Moved::Group(group) => group.id().into(),
        }
    }

    /// The chosen group; `None` for Top Level.
    pub fn place(&self) -> Option<GroupId> {
        self.to.place()
    }

    /// The line that names what is moved.
    pub fn text(&self) -> String {
        match &self.moved {
            Moved::Collection(_) => move_collection_text(&self.name),
            Moved::Group(_) => move_group_text(&self.name),
        }
    }

    pub fn list_mut(&mut self) -> Option<&mut GroupList> {
        self.to.list_mut()
    }

    /// A row of the list was clicked, also the one that was selected already: its group is the
    /// choice, with those above it as they are now.
    pub fn choose_selected(&mut self, list: &SmartCollections) {
        if let Some(open) = &self.to.list {
            let chosen = list.path(open.selected);
            self.to.chosen = chosen.into_iter().cloned().collect();
        }
    }

    /// The file has been read again: the list is made of the new groups and opens at the choice.
    /// The choice itself stays as it was, so one that is gone or another is refused until a row is
    /// clicked; one that is gone leaves no row selected.
    fn read_again(&mut self, list: &SmartCollections) {
        self.to.open_list(list);
        let place = self.to.place();
        if let Some(open) = self.to.list_mut() {
            open.selected = place;
        }
    }

    /// Follows a folder that the catalog has moved, as the collections do.
    pub fn follow(&mut self, change: &Change) {
        if let Moved::Collection(collection) = &mut self.moved {
            collection.follow(change);
        }
    }

    /// Why nothing can be moved to the chosen group in `list`, that of the file as last read.
    pub fn check(&self, list: &SmartCollections) -> Result<(), MoveBlocked> {
        let from = match &self.moved {
            Moved::Collection(moved) => {
                let mut all = list.collections().iter();
                match all.find(|now| now.id() == moved.id()) {
                    None => return Err(MoveBlocked::Gone),
                    Some(now) if now != moved => return Err(MoveBlocked::Changed),
                    Some(now) => now.place(),
                }
            }
            Moved::Group(moved) => {
                let mut all = list.groups().iter();
                match all.find(|now| now.id() == moved.id()) {
                    None => return Err(MoveBlocked::GroupGone),
                    Some(now) if now != moved => return Err(MoveBlocked::GroupChanged),
                    Some(now) => now.place(),
                }
            }
        };
        self.to.check(list).map_err(MoveBlocked::Place)?;
        let place = self.to.place();
        if place == from {
            return Err(MoveBlocked::Here);
        }
        match &self.moved {
            Moved::Collection(moved) => {
                checked_name(list.collections(), place, None, moved.name())
                    .map_err(|_| MoveBlocked::NameInUse)?;
            }
            Moved::Group(moved) => {
                if self.to.chosen.iter().any(|group| group.id() == moved.id()) {
                    return Err(MoveBlocked::IntoItself);
                }
                checked_group_name(list.groups(), place, None, moved.name())
                    .map_err(|_| MoveBlocked::GroupNameInUse)?;
            }
        }
        Ok(())
    }
}

/// Why Move is greyed in the window of Move to Group….
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveBlocked {
    /// The moved collection or group is no longer in the file, or is another there than when the
    /// window opened.
    Gone,
    Changed,
    GroupGone,
    GroupChanged,
    /// The chosen group is gone or another.
    Place(SaveBlocked),
    /// It is there already.
    Here,
    /// The chosen group is the moved one or lies in it.
    IntoItself,
    /// Another collection in the chosen group has the name.
    NameInUse,
    /// Another group in the chosen group has the name.
    GroupNameInUse,
}

/// What the one window of the collections and their groups is about.
#[derive(Clone, Debug)]
pub enum WindowDraft {
    Collection(CollectionDraft),
    Group(GroupDraft),
    Move(MoveDraft),
}

impl WindowDraft {
    /// The field Name; `None` in a window without it.
    pub fn name_mut(&mut self) -> Option<&mut String> {
        match self {
            Self::Collection(draft) => Some(&mut draft.name),
            Self::Group(draft) => Some(&mut draft.name),
            Self::Move(_) => None,
        }
    }

    /// The field Group; `None` in a window without it.
    pub fn group_mut(&mut self) -> Option<&mut GroupField> {
        match self {
            Self::Collection(draft) => Some(&mut draft.group),
            Self::Group(draft) if draft.edited.is_none() => Some(&mut draft.group),
            Self::Group(_) | Self::Move(_) => None,
        }
    }

    /// The file has been read again as `list`.
    pub fn read_again(&mut self, list: &SmartCollections) {
        if let Self::Move(draft) = self {
            draft.read_again(list);
        } else if let Some(group) = self.group_mut() {
            group.read_again(list);
        }
    }

    /// Whether a list that takes Escape for itself is open over the window. The list of Move to
    /// Group… is the window itself.
    pub fn list_open(&self) -> bool {
        match self {
            Self::Collection(draft) => draft.folders_open() || draft.group.list_open(),
            Self::Group(draft) => draft.group.list_open(),
            Self::Move(_) => false,
        }
    }

    /// The fields whose value lists are shown.
    pub fn value_list_fields(&self) -> Vec<Field> {
        match self {
            Self::Collection(draft) => draft.value_list_fields(),
            Self::Group(_) | Self::Move(_) => Vec::new(),
        }
    }
}

/// Why a collection or a group cannot be saved as it stands in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveBlocked {
    /// The edited collection is no longer in the file.
    Gone,
    /// The edited collection is another in the file than when Edit opened it.
    Changed,
    /// As the two above, of the group to rename.
    GroupGone,
    GroupChanged,
    /// As the first two, of the chosen group; also when one above it is another.
    PlaceGone,
    PlaceChanged,
    EmptyName,
    /// Another collection in the chosen group has the name.
    NameInUse,
    /// Another group in the same place has the name.
    GroupNameInUse,
    NoRules,
    Incomplete,
}

/// Why Save as Smart Collection… cannot be chosen in the active tab (ADR 0030 K-Q183, K-Q208).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabBlocked {
    CatalogClosed,
    /// The tab has neither a folder nor a list from the catalog.
    EmptyTab,
    /// No rule describes what the tab lists.
    NoRule,
    /// The tab's collection is no longer in the list of collections.
    CollectionGone,
    /// The rules of the tab's collection are not known.
    CollectionUnavailable,
    /// The tab narrows a collection that matches any or none of its rules.
    Filtered,
    /// No one set of rules describes the collections of a group (ADR 0030 K-Q226).
    Group,
}

/// The rules of a new collection that finds what a tab shows; none for a tab without a search or a
/// filter.
#[derive(Clone, Debug, PartialEq)]
pub struct TabRules {
    pub mode: Match,
    pub rules: Vec<Rule>,
}

/// The rules of `tab` with `typed`, the text of its search box while that is not applied yet
/// (ADR 0030 K-Q183). `collections` is the list as last read: the tab's own copy of its
/// collection waits while answers are held. The folder of a folder's tab is never a rule.
///
/// Every field of the tab and every kind of catalog tab is named, so that a new one cannot be
/// left out unnoticed.
pub fn tab_rules(
    tab: &Tab,
    typed: Option<&str>,
    collections: &[SmartCollection],
) -> Result<TabRules, TabBlocked> {
    let Tab {
        folder,
        catalog,
        filter,
        meta_filter,
        // Its boxes narrow the filmstrip alone (ADR 0028 L3-Q18, L3-Q19).
        map: _,
        // An export under its original is hidden in a collection's tab by the same setting.
        exports_hidden: _,
        // What follows from the conditions above and what was read for them, not a condition.
        files: _,
        filter_values: _,
        visible: _,
        capture: _,
        unread: _,
        visible_change: _,
        // How the images are shown, and what is chosen among them.
        current: _,
        mode: _,
        selection: _,
        sorted: _,
        unplaced: _,
        // The watch on the folder.
        changed_on_disk: _,
        unwatched: _,
    } = tab;
    let Filter {
        stars,
        condition,
        label,
    } = *filter;
    let mut own = Vec::new();
    let search = typed.unwrap_or(meta_filter.search());
    if search.split_whitespace().next().is_some() {
        own.push(Rule::AnyText(search.to_owned()));
    }
    match stars {
        StarFilter::All => {}
        StarFilter::Stars(_)
        | StarFilter::Unrated
        | StarFilter::Rejected
        | StarFilter::NotRejected => own.push(Rule::Rating(stars, condition)),
    }
    if !label.is_all() {
        own.push(Rule::Label(label));
    }
    own.extend(meta_filter.rows().iter().cloned().map(Rule::Row));

    let Some(search) = catalog else {
        return match folder {
            Some(_) => Ok(TabRules {
                mode: Match::All,
                rules: own,
            }),
            None => Err(TabBlocked::EmptyTab),
        };
    };
    match &search.kind {
        // A month is among the tab's rows as long as the tab shows it alone.
        CatalogKind::Search
        | CatalogKind::AllPhotos
        | CatalogKind::Month { year: _, month: _ }
        | CatalogKind::Folder {
            volume_key: _,
            folder: _,
            name: _,
        } => Ok(TabRules {
            mode: Match::All,
            rules: own,
        }),
        CatalogKind::Undated
        | CatalogKind::LastImport
        | CatalogKind::Missing
        | CatalogKind::Unreadable => Err(TabBlocked::NoRule),
        CatalogKind::Group {
            id: _,
            name: _,
            sets: _,
            left_out: _,
        } => Err(TabBlocked::Group),
        CatalogKind::Collection {
            id,
            name: _,
            rules: _,
        } => {
            let set = collections
                .iter()
                .find(|collection| collection.id() == *id)
                .ok_or(TabBlocked::CollectionGone)?
                .rules()
                .ok_or(TabBlocked::CollectionUnavailable)?;
            let mode = set.mode();
            match mode {
                Match::All => {}
                Match::Any | Match::None if own.is_empty() => {}
                Match::Any | Match::None => return Err(TabBlocked::Filtered),
            }
            let mut rules = set.rules().to_vec();
            rules.append(&mut own);
            Ok(TabRules { mode, rules })
        }
    }
}

#[derive(Clone, Debug)]
pub struct CollectionDraft {
    pub name: String,
    pub mode: Match,
    rules: Vec<DraftRule>,
    /// The group that the collection is saved in.
    pub group: GroupField,
    /// The collection as Edit opened it; `None` for a new one.
    edited: Option<SmartCollection>,
    folders: Option<RuleFolders>,
    /// Opened from the tab of a folder that is not in the catalog (ADR 0030 K-Q221).
    pub tab_folder_not_in_catalog: bool,
}

impl CollectionDraft {
    /// All of the rules, and one empty rule, at Top Level.
    pub fn new() -> Self {
        Self {
            name: String::new(),
            mode: Match::All,
            rules: vec![DraftRule::new()],
            group: GroupField::default(),
            edited: None,
            folders: None,
            tab_folder_not_in_catalog: false,
        }
    }

    /// A new collection with the rules of a tab, each saved exactly as it is while it is not
    /// touched; as `new` without rules. `folder_text` as for `edit`.
    pub fn from_tab(from: &TabRules, folder_text: impl Fn(&str, &str) -> String) -> Self {
        let mut draft = Self::new();
        if !from.rules.is_empty() {
            draft.mode = from.mode;
            draft.rules = from
                .rules
                .iter()
                .map(|rule| DraftRule::open(rule, &folder_text))
                .collect();
        }
        draft
    }

    /// `None` for a collection whose rules are not known. `group` is the group that it is in;
    /// `folder_text` gives the shown path of a rule's folder from its volume key and path.
    pub fn edit(
        collection: &SmartCollection,
        group: GroupField,
        folder_text: impl Fn(&str, &str) -> String,
    ) -> Option<Self> {
        let rules = collection.rules()?;
        Some(Self {
            name: collection.name().to_owned(),
            mode: rules.mode(),
            rules: rules
                .rules()
                .iter()
                .map(|rule| DraftRule::open(rule, &folder_text))
                .collect(),
            group,
            edited: Some(collection.clone()),
            folders: None,
            tab_folder_not_in_catalog: false,
        })
    }

    /// Follows a folder that the catalog has moved, as the collections do: what is typed is kept,
    /// and the edited collection is still the one that was opened. The list of folders is closed,
    /// since it was made before the change.
    pub fn follow(&mut self, change: &Change, folder_text: impl Fn(&str, &str) -> String) {
        if let Some(edited) = &mut self.edited {
            edited.follow(change);
        }
        for rule in &mut self.rules {
            rule.follow(change, &folder_text);
        }
        self.folders = None;
    }

    /// Opens the list of the catalog's folders for a rule, at the folder it has.
    pub fn open_folders(&mut self, rule: usize, rows: &[CatalogRow]) {
        let Some(RuleDraft::Folder(place)) = self.rules.get(rule).map(|rule| &rule.draft) else {
            return;
        };
        let mut expansion = LibraryCatalog::default();
        let selected = place.as_ref().and_then(|place| {
            let id = if place.folder.is_empty() {
                CatalogRowId::Disk(place.volume_key.clone())
            } else {
                CatalogRowId::Folder {
                    volume_key: place.volume_key.clone(),
                    path: place.folder.clone(),
                }
            };
            expansion.reveal(rows, &id).map(|row| row.id.clone())
        });
        self.folders = Some(RuleFolders {
            rule,
            expansion,
            selected,
            reveal: true,
        });
    }

    pub fn folders_open(&self) -> bool {
        self.folders.is_some()
    }

    pub fn folders_mut(&mut self) -> Option<&mut RuleFolders> {
        self.folders.as_mut()
    }

    pub fn close_folders(&mut self) {
        self.folders = None;
    }

    /// Gives the rule of the list the folder selected in it, and closes the list.
    pub fn choose_folder(&mut self, folder_text: impl Fn(&str, &str) -> String) {
        let Some(RuleFolders { rule, selected, .. }) = self.folders.take() else {
            return;
        };
        let place = selected.as_ref().and_then(CatalogRowId::rule_place);
        if let Some((volume_key, folder)) = place
            && let Some(rule) = self.rules.get_mut(rule)
        {
            rule.draft = RuleDraft::Folder(Some(RuleFolder {
                volume_key: volume_key.to_owned(),
                folder: folder.to_owned(),
                shown: folder_text(volume_key, folder),
            }));
        }
    }

    /// The edited collection; `None` for a new one.
    pub fn edited(&self) -> Option<CollectionId> {
        self.edited.as_ref().map(SmartCollection::id)
    }

    pub fn rules_mut(&mut self) -> &mut [DraftRule] {
        &mut self.rules
    }

    pub fn add_rule(&mut self) {
        self.rules.push(DraftRule::new());
    }

    /// Removes a rule if its index is present.
    pub fn remove_rule(&mut self, index: usize) {
        if index < self.rules.len() {
            self.rules.remove(index);
        }
    }

    /// The fields whose value lists are shown.
    pub fn value_list_fields(&self) -> Vec<Field> {
        self.rules
            .iter()
            .filter_map(|rule| match &rule.draft {
                RuleDraft::Row(row) if row.shows_value_list() => Some(row.field()),
                _ => None,
            })
            .collect()
    }

    /// Whether Save puts the collection in a group, or at the top level, where it was not before.
    pub fn moves(&self) -> bool {
        let before = self.edited.as_ref().map(SmartCollection::place);
        before != Some(self.group.place())
    }

    /// The rules to save in `list`, that of the file as last read, or why not.
    pub fn rules_to_save(&self, list: &SmartCollections) -> Result<RuleSet, SaveBlocked> {
        let result = self.result(list.collections());
        // For a collection that is gone or another, no other group helps.
        if !matches!(result, Err(SaveBlocked::Gone | SaveBlocked::Changed)) {
            self.group.check(list)?;
        }
        result
    }

    /// `rules_to_save` without the check of the chosen group.
    fn result(&self, collections: &[SmartCollection]) -> Result<RuleSet, SaveBlocked> {
        if let Some(edited) = &self.edited {
            match collections.iter().find(|now| now.id() == edited.id()) {
                None => return Err(SaveBlocked::Gone),
                Some(now) if now != edited => return Err(SaveBlocked::Changed),
                Some(_) => {}
            }
        }
        checked_name(collections, self.group.place(), self.edited(), &self.name).map_err(
            |error| match error {
                CollectionError::EmptyName => SaveBlocked::EmptyName,
                _ => SaveBlocked::NameInUse,
            },
        )?;
        let rules = self
            .rules
            .iter()
            .map(DraftRule::rule)
            .collect::<Result<_, _>>()
            .map_err(|_| SaveBlocked::Incomplete)?;
        RuleSet::new(self.mode, rules).map_err(|error| match error {
            RuleError::NoRules => SaveBlocked::NoRules,
            RuleError::AllStars | RuleError::NoLabelChoice | RuleError::EmptyText => {
                SaveBlocked::Incomplete
            }
        })
    }
}

impl Default for CollectionDraft {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta_filter::{Condition, ConditionKind, Row};
    use crate::smart_collections::SmartCollections;
    use rawstride_core::rating_filter::{
        LABEL_CHOICES, LabelChoice, STAR_CONDITIONS, STAR_FILTERS,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    const DAY: f64 = 86_400.0;

    /// The collections as a file with `sets` gives them.
    fn collections(sets: Vec<(&str, RuleSet)>) -> Vec<SmartCollection> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "rawstride-collection-draft-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).unwrap();
        let mut list = SmartCollections::open(Some(dir.join("collections.json"))).unwrap();
        for (name, rules) in sets {
            list.add(name, rules).unwrap();
        }
        let collections = list.collections().to_vec();
        std::fs::remove_dir_all(dir).unwrap();
        collections
    }

    fn set(rules: Vec<Rule>) -> RuleSet {
        RuleSet::new(Match::Any, rules).unwrap()
    }

    fn row(field: Field, condition: Condition) -> Rule {
        Rule::Row(Row::new(field, condition).unwrap())
    }

    fn folder_text(volume_key: &str, folder: &str) -> String {
        format!("{volume_key}:{folder}")
    }

    fn open(rule: &Rule) -> DraftRule {
        DraftRule::open(rule, &folder_text)
    }

    fn row_of(rule: &mut DraftRule) -> &mut DraftRow {
        match rule.draft_mut() {
            RuleDraft::Row(row) => row,
            other => panic!("not a row: {other:?}"),
        }
    }

    /// Every kind of rule, with bounds the window shows rounded or would not take when typed.
    fn every_rule() -> Vec<Rule> {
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
                let conditions = match kind {
                    ConditionKind::Contains => vec![Condition::Contains(text.into())],
                    ConditionKind::Is => vec![Condition::Is(text.into())],
                    ConditionKind::IsNot => vec![Condition::IsNot(text.into())],
                    ConditionKind::OneOf => vec![Condition::OneOf(vec![
                        text.into(),
                        "".into(),
                        "a".into(),
                        "A".into(),
                    ])],
                    ConditionKind::IsEmpty => vec![Condition::HasNo],
                    ConditionKind::AtLeast => [1.0 / 3.0, -90_000.5, f64::NEG_INFINITY]
                        .map(Condition::AtLeast)
                        .into(),
                    ConditionKind::AtMost => [f64::from_bits(1), 0.0, 1e300, f64::INFINITY]
                        .map(Condition::AtMost)
                        .into(),
                    ConditionKind::Between => vec![
                        Condition::Between(f64::NEG_INFINITY, f64::INFINITY),
                        Condition::Between(0.004_000_000_01, 1.7e9 + 0.25),
                    ],
                };
                rules.extend(
                    conditions
                        .into_iter()
                        .map(|condition| row(field, condition)),
                );
            }
        }
        rules
    }

    #[test]
    fn every_kind_of_rule_is_saved_unchanged_when_untouched() {
        for mode in [Match::All, Match::Any, Match::None] {
            let rules = RuleSet::new(mode, every_rule()).unwrap();
            let list = collections(vec![("Every", rules.clone())]);
            let mut draft =
                CollectionDraft::edit(&list[0], GroupField::default(), folder_text).unwrap();
            assert_eq!((draft.name.as_str(), draft.mode), ("Every", mode));
            assert_eq!(draft.edited(), Some(list[0].id()));
            assert_eq!(draft.result(&list), Ok(rules.clone()));

            // The text that narrows a value list is not a part of the rule.
            for rule in draft.rules_mut() {
                if let RuleDraft::Row(row) = rule.draft_mut() {
                    row.narrow_mut().push_str("abc");
                }
            }
            assert_eq!(draft.result(&list), Ok(rules));
        }
    }

    #[test]
    fn a_rule_put_back_as_it_was_is_untouched() {
        let bound = row(Field::CaptureDate, Condition::AtLeast(1.5 * DAY));
        let mut rule = open(&bound);
        let shown = row_of(&mut rule).text().to_owned();
        assert_eq!(shown, "1970-01-02");
        row_of(&mut rule).text_mut().push('0');
        assert_eq!(rule.rule(), Err(Missing::Date));
        row_of(&mut rule).text_mut().pop();
        row_of(&mut rule).set_kind(ConditionKind::AtMost);
        assert_ne!(rule.rule().unwrap(), bound);
        row_of(&mut rule).set_kind(ConditionKind::AtLeast);
        assert_eq!(rule.rule(), Ok(bound));

        let picks = row(
            Field::Camera,
            Condition::OneOf(vec!["Nikon".into(), " ".into(), "Canon".into()]),
        );
        let mut rule = open(&picks);
        row_of(&mut rule).toggle_pick("Nikon");
        assert_eq!(
            rule.rule(),
            Ok(row(
                Field::Camera,
                Condition::OneOf(vec![" ".into(), "Canon".into()])
            ))
        );
        row_of(&mut rule).toggle_pick("nikon");
        assert_eq!(rule.rule(), Ok(picks));

        let stars = Rule::Rating(StarFilter::Rejected, StarCondition::AtMost);
        let mut rule = open(&stars);
        *rule.draft_mut() = RuleDraft::Rating(StarFilter::Rejected, StarCondition::Exactly);
        assert_eq!(rule.rule(), Ok(stars));
    }

    #[test]
    fn the_untouched_bound_of_a_changed_between_is_kept() {
        let between = |field, low, high| row(field, Condition::Between(low, high));
        let last = |day: f64| (day + 1.0) * DAY - 1.0;
        // The field, the bounds, the shown texts, the typed text and the bounds saved with it as the
        // upper and as the lower bound.
        for (field, bounds, shown, typed, with_high, with_low) in [
            (
                // Bounds within a day.
                Field::CaptureDate,
                (10.5 * DAY, 20.25 * DAY),
                ("1970-01-11", "1970-01-21"),
                "1970-01-16",
                (10.5 * DAY, last(15.0)),
                (15.0 * DAY, 20.25 * DAY),
            ),
            (
                // The day of the lower bound, typed as the lower one again: nothing is changed.
                Field::CaptureDate,
                (10.5 * DAY, 20.25 * DAY),
                ("1970-01-11", "1970-01-21"),
                "1970-01-11",
                (10.5 * DAY, last(10.0)),
                (10.5 * DAY, 20.25 * DAY),
            ),
            (
                // Before both: the kept lower bound becomes the upper.
                Field::CaptureDate,
                (10.5 * DAY, 20.25 * DAY),
                ("1970-01-11", "1970-01-21"),
                "1970-01-05",
                (4.0 * DAY, 10.5 * DAY),
                (4.0 * DAY, 20.25 * DAY),
            ),
            (
                // After both.
                Field::CaptureDate,
                (10.5 * DAY, 20.25 * DAY),
                ("1970-01-11", "1970-01-21"),
                "1970-01-31",
                (10.5 * DAY, last(30.0)),
                (20.25 * DAY, last(30.0)),
            ),
            (
                // Whole days stay whole days, whichever end they become.
                Field::CaptureDate,
                (10.0 * DAY, last(20.0)),
                ("1970-01-11", "1970-01-21"),
                "1970-01-31",
                (10.0 * DAY, last(30.0)),
                (20.0 * DAY, last(30.0)),
            ),
            (
                // Shown rounded.
                Field::ExposureTime,
                (0.004_000_000_01, 0.500_000_01),
                ("1/250", "1/2"),
                "1/60",
                (0.004_000_000_01, 1.0 / 60.0),
                (1.0 / 60.0, 0.500_000_01),
            ),
            (
                // Not taken when typed.
                Field::Iso,
                (f64::NEG_INFINITY, f64::INFINITY),
                ("-inf", "inf"),
                "400",
                (f64::NEG_INFINITY, 400.0),
                (400.0, f64::INFINITY),
            ),
        ] {
            let before = between(field, bounds.0, bounds.1);
            for low_typed in [false, true] {
                let mut rule = open(&before);
                let row = row_of(&mut rule);
                assert_eq!((row.text(), row.text2()), shown);
                let (text, saved) = if low_typed {
                    (row.text_mut(), with_low)
                } else {
                    (row.text2_mut(), with_high)
                };
                *text = typed.into();
                assert_eq!(
                    rule.rule(),
                    Ok(between(field, saved.0, saved.1)),
                    "{field:?} {bounds:?}, {typed} typed as the lower bound: {low_typed}"
                );
            }
            // A typed bound that cannot be read is still asked for, and both can be changed.
            let mut rule = open(&before);
            row_of(&mut rule).text2_mut().clear();
            assert!(rule.rule().is_err());
            *row_of(&mut rule).text_mut() = format!(" {typed}");
            *row_of(&mut rule).text2_mut() = typed.into();
            assert_eq!(
                rule.rule().ok(),
                row_of(&mut rule).to_row().ok().map(Rule::Row)
            );
        }
    }

    #[test]
    fn a_changed_field_starts_an_empty_value() {
        let mut rule = DraftRule::new();
        assert_eq!(rule.field(), RuleField::Row(Field::FileName));
        assert_eq!(rule.rule(), Err(Missing::Value));
        rule.set_field(RuleField::AnyText);
        assert_eq!(rule.rule(), Err(Missing::Value));
        rule.set_field(RuleField::Label);
        assert_eq!(rule.rule(), Err(Missing::Pick));
        rule.set_field(RuleField::Rating);
        assert_eq!(
            rule.rule(),
            Ok(Rule::Rating(StarFilter::Stars(1), StarCondition::AtLeast))
        );
        rule.set_field(RuleField::Row(Field::Camera));
        assert_eq!(rule.rule(), Err(Missing::Value));
        row_of(&mut rule).set_kind(ConditionKind::OneOf);
        rule.set_field(RuleField::Row(Field::City));
        assert_eq!(row_of(&mut rule).kind(), ConditionKind::OneOf);
        assert_eq!(rule.rule(), Err(Missing::Pick));
        assert_eq!(rule.field(), RuleField::Row(Field::City));
    }

    fn in_folder(volume_key: &str, folder: &str) -> Rule {
        Rule::Folder {
            volume_key: volume_key.into(),
            folder: folder.into(),
        }
    }

    /// The disk with the catalog folder `Birds`, its subfolder `Birds\\Day` and `Trip`.
    fn rows() -> Vec<CatalogRow> {
        let root = |path: &str| rawstride_catalog::RootRow {
            volume_key: "disk".into(),
            label: Some("Archive".into()),
            last_letter: Some('E'),
            last_seen: None,
            path: path.into(),
        };
        let summary = rawstride_catalog::LibrarySummary {
            folders: ["Birds", r"Birds\Day"]
                .map(|path| ("disk".into(), path.into()))
                .into(),
            months: Vec::new(),
            undated: false,
            missing: 0,
            unreadable: 0,
        };
        let roots = vec![root("Birds"), root("Trip")];
        crate::library_catalog::catalog_rows(summary, roots, &[], |_| true)
    }

    fn row_id(path: &str) -> CatalogRowId {
        CatalogRowId::Folder {
            volume_key: "disk".into(),
            path: path.into(),
        }
    }

    #[test]
    fn a_folder_rule_can_be_made_changed_and_removed() {
        assert!(RuleField::BESIDE_ROWS.contains(&RuleField::Folder));
        let mut rule = DraftRule::new();
        rule.set_field(RuleField::Folder);
        assert_eq!(rule.field(), RuleField::Folder);
        assert_eq!(rule.rule(), Err(Missing::Folder));

        let folder = in_folder("disk", r"Birds\Day");
        let text = Rule::AnyText("owl".into());
        let list = collections(vec![("One", set(vec![folder.clone(), text.clone()]))]);
        let mut draft =
            CollectionDraft::edit(&list[0], GroupField::default(), folder_text).unwrap();
        assert!(matches!(
            draft.rules_mut()[0].draft_mut(),
            RuleDraft::Folder(Some(place)) if place.shown == r"disk:Birds\Day"
        ));
        // The list opens at the rule's folder, and a disk is everything on it.
        for (id, changed) in [
            (row_id("Trip"), in_folder("disk", "Trip")),
            (CatalogRowId::Disk("disk".into()), in_folder("disk", "")),
        ] {
            draft.open_folders(0, &rows());
            assert!(draft.folders_open());
            draft.folders_mut().unwrap().selected = Some(id);
            draft.choose_folder(folder_text);
            assert!(!draft.folders_open());
            assert_eq!(draft.rules_mut()[0].rule(), Ok(changed.clone()));
            assert_eq!(draft.result(&list), Ok(set(vec![changed, text.clone()])));
        }

        let rule = &mut draft.rules_mut()[0];
        rule.set_field(RuleField::AnyText);
        assert_eq!(rule.field(), RuleField::AnyText);
        // The folder is not kept for a rule that is made a folder's again.
        rule.set_field(RuleField::Folder);
        assert_eq!(draft.result(&list), Err(SaveBlocked::Incomplete));
        draft.remove_rule(0);
        assert_eq!(draft.result(&list), Ok(set(vec![text])));
    }

    #[test]
    fn the_list_of_folders_opens_at_the_rules_folder_and_closing_it_changes_nothing() {
        let folder = in_folder("disk", r"Birds\Day");
        let list = collections(vec![("One", set(vec![folder.clone()]))]);
        let mut draft =
            CollectionDraft::edit(&list[0], GroupField::default(), folder_text).unwrap();
        draft.open_folders(0, &rows());
        let open = draft.folders_mut().unwrap();
        assert_eq!(open.selected, Some(row_id(r"Birds\Day")));
        assert!(open.expansion.is_open(&CatalogRowId::Disk("disk".into())));
        assert!(open.expansion.is_open(&row_id("Birds")));
        open.selected = Some(row_id("Trip"));
        draft.close_folders();
        assert_eq!(draft.rules_mut()[0].rule(), Ok(folder.clone()));

        // Without a folder nothing is selected, and a rule of another field has no list.
        draft.add_rule();
        draft.open_folders(1, &rows());
        draft.open_folders(2, &rows());
        assert!(!draft.folders_open());
        draft.rules_mut()[1].set_field(RuleField::Folder);
        draft.open_folders(1, &rows());
        assert_eq!(draft.folders_mut().unwrap().selected, None);
        draft.choose_folder(folder_text);
        assert_eq!(draft.rules_mut()[1].rule(), Err(Missing::Folder));
        assert_eq!(draft.rules_mut()[0].rule(), Ok(folder));
    }

    #[test]
    fn a_draft_follows_a_moved_folder_with_what_was_typed_and_can_be_saved() {
        let change = Change::FollowFolderMove {
            volume_key: "disk".into(),
            from: "Birds".into(),
            to: r"Archive\Birds".into(),
        };
        let day = in_folder("disk", r"Birds\Day");
        let mut list = collections(vec![("One", set(vec![day.clone(), day.clone()]))]);
        let mut draft =
            CollectionDraft::edit(&list[0], GroupField::default(), folder_text).unwrap();
        draft.name = "Two".into();
        draft.open_folders(1, &rows());
        draft.folders_mut().unwrap().selected = Some(row_id("Birds"));
        draft.choose_folder(folder_text);
        draft.open_folders(0, &rows());

        assert!(list[0].follow(&change));
        assert_eq!(draft.result(&list), Err(SaveBlocked::Changed));
        draft.follow(&change, folder_text);
        assert!(!draft.folders_open(), "the list is from before the change");
        assert!(matches!(
            draft.rules_mut()[0].draft_mut(),
            RuleDraft::Folder(Some(place)) if place.shown == r"disk:Archive\Birds\Day"
        ));
        assert_eq!(draft.name, "Two");
        assert_eq!(
            draft.result(&list),
            Ok(set(vec![
                in_folder("disk", r"Archive\Birds\Day"),
                in_folder("disk", r"Archive\Birds"),
            ]))
        );
        assert_eq!(
            draft.rules_mut()[0].opened,
            Some(in_folder("disk", r"Archive\Birds\Day"))
        );
        // Another collection in the file is still another.
        let changed = collections(vec![("One", set(vec![Rule::AnyText("owl".into())]))]);
        assert_eq!(draft.result(&changed), Err(SaveBlocked::Changed));
    }

    #[test]
    fn a_new_collection_opens_with_all_and_one_empty_rule() {
        let mut draft = CollectionDraft::new();
        assert_eq!((draft.name.as_str(), draft.mode), ("", Match::All));
        assert_eq!(draft.edited(), None);
        assert_eq!(draft.rules_mut().len(), 1);
        assert_eq!(
            draft.rules_mut()[0].field(),
            RuleField::Row(Field::FileName)
        );
    }

    #[test]
    fn each_reason_that_stops_a_save() {
        let owl = set(vec![Rule::AnyText("owl".into())]);
        let list = collections(vec![("Åsa", owl.clone()), ("Other", owl.clone())]);
        let mut draft = CollectionDraft::new();
        assert_eq!(draft.result(&list), Err(SaveBlocked::EmptyName));
        for name in ["åSA", "  Other "] {
            draft.name = name.into();
            assert_eq!(draft.result(&list), Err(SaveBlocked::NameInUse), "{name}");
        }
        draft.name = "  New ".into();
        assert_eq!(draft.result(&list), Err(SaveBlocked::Incomplete));
        draft.remove_rule(0);
        draft.remove_rule(0);
        assert_eq!(draft.result(&list), Err(SaveBlocked::NoRules));
        draft.add_rule();
        draft.rules_mut()[0].set_field(RuleField::Label);
        assert_eq!(draft.result(&list), Err(SaveBlocked::Incomplete));
        let red = LabelFilter::only(LabelChoice::Label("Red"));
        *draft.rules_mut()[0].draft_mut() = RuleDraft::Label(red);
        assert_eq!(
            draft.result(&list),
            RuleSet::new(Match::All, vec![Rule::Label(red)]).map_err(|_| SaveBlocked::NoRules)
        );
        draft.add_rule();
        assert_eq!(draft.result(&list), Err(SaveBlocked::Incomplete));

        let draft = CollectionDraft::edit(&list[0], GroupField::default(), folder_text).unwrap();
        assert_eq!(draft.result(&list[1..]), Err(SaveBlocked::Gone));
        for other in [
            ("Renamed", owl.clone()),
            ("Åsa", set(vec![Rule::AnyText("hawk".into())])),
        ] {
            let now = collections(vec![other]);
            assert_eq!(now[0].id(), list[0].id());
            assert_eq!(draft.result(&now), Err(SaveBlocked::Changed));
        }
    }

    #[test]
    fn an_edited_collection_may_keep_its_name() {
        let owl = set(vec![Rule::AnyText("owl".into())]);
        let list = collections(vec![("Åsa", owl.clone()), ("Other", owl.clone())]);
        let mut draft =
            CollectionDraft::edit(&list[0], GroupField::default(), folder_text).unwrap();
        for (name, result) in [
            ("Åsa", Ok(owl.clone())),
            (" Åsa ", Ok(owl.clone())),
            ("åsa", Ok(owl.clone())),
            ("New", Ok(owl)),
            ("other", Err(SaveBlocked::NameInUse)),
            (" ", Err(SaveBlocked::EmptyName)),
        ] {
            draft.name = name.into();
            assert_eq!(draft.result(&list), result, "{name}");
        }
    }

    #[test]
    fn only_shown_value_lists_are_asked_for() {
        let one_of = |field| row(field, Condition::OneOf(vec!["a".into()]));
        let list = collections(vec![(
            "Lists",
            set(vec![
                one_of(Field::Keywords),
                one_of(Field::FileType),
                row(Field::Camera, Condition::Is("a".into())),
                one_of(Field::City),
            ]),
        )]);
        let draft = CollectionDraft::edit(&list[0], GroupField::default(), folder_text).unwrap();
        assert_eq!(draft.value_list_fields(), [Field::Keywords, Field::City]);
    }

    // ---------- from a tab ----------

    fn folder_tab() -> Tab {
        Tab {
            folder: Some("Birds".into()),
            ..Tab::default()
        }
    }

    fn catalog_tab(kind: CatalogKind) -> Tab {
        Tab {
            catalog: Some(crate::CatalogSearch {
                kind,
                ..Default::default()
            }),
            ..Tab::default()
        }
    }

    fn set_rows(tab: &mut Tab, rules: &[Rule]) {
        let rows = rules.iter().map(|rule| match rule {
            Rule::Row(row) => row.clone(),
            other => panic!("not a row: {other:?}"),
        });
        tab.meta_filter.set_rows(rows.collect());
    }

    fn all_of(rules: Vec<Rule>) -> Result<TabRules, TabBlocked> {
        Ok(TabRules {
            mode: Match::All,
            rules,
        })
    }

    /// The rules that Save gives for the tab's window when nothing but the name is typed.
    fn untouched(tab: &Tab, collections: &[SmartCollection]) -> RuleSet {
        let rules = tab_rules(tab, None, collections).unwrap();
        let mut draft = CollectionDraft::from_tab(&rules, folder_text);
        assert_eq!((draft.name.as_str(), draft.edited()), ("", None));
        draft.name = "New from the tab".into();
        draft.result(collections).unwrap()
    }

    #[test]
    fn every_condition_of_a_tab_becomes_its_rule_and_is_saved_unchanged() {
        // Every number of stars and choice with every condition, each label, and every kind of row,
        // with bounds between two values that the window can show.
        let mut rows = Vec::new();
        for rule in every_rule() {
            let mut tab = folder_tab();
            match &rule {
                Rule::AnyText(text) => tab.meta_filter.set_search(text),
                Rule::Rating(stars, condition) => {
                    tab.filter.stars = *stars;
                    tab.filter.condition = *condition;
                }
                Rule::Label(labels) => tab.filter.label = *labels,
                Rule::Row(_) => {
                    set_rows(&mut tab, std::slice::from_ref(&rule));
                    rows.push(rule.clone());
                }
                Rule::Folder { .. } => continue,
            }
            assert_eq!(tab_rules(&tab, None, &[]), all_of(vec![rule.clone()]));
            let saved = RuleSet::new(Match::All, vec![rule]).unwrap();
            assert_eq!(untouched(&tab, &[]), saved);
        }
        let mut tab = folder_tab();
        set_rows(&mut tab, &rows);
        assert_eq!(
            untouched(&tab, &[]),
            RuleSet::new(Match::All, rows).unwrap()
        );
    }

    /// A tab with one of each condition, and their rules in order.
    fn narrow(tab: &mut Tab) -> Vec<Rule> {
        let mut labels = LabelFilter::only(LabelChoice::NoLabel);
        labels.toggle(LABEL_CHOICES[0]);
        let rules = vec![
            Rule::AnyText(" grey  Owl ".into()),
            Rule::Rating(StarFilter::NotRejected, StarCondition::AtMost),
            Rule::Label(labels),
            row(Field::Iso, Condition::AtMost(400.000_1)),
            row(Field::Title, Condition::HasNo),
            row(Field::Iso, Condition::AtLeast(100.0)),
        ];
        tab.meta_filter.set_search(" grey  Owl ");
        tab.filter = Filter {
            stars: StarFilter::NotRejected,
            condition: StarCondition::AtMost,
            label: labels,
        };
        set_rows(tab, &rules[3..]);
        rules
    }

    #[test]
    fn the_rules_are_the_search_the_stars_the_labels_and_the_rows_and_never_a_folder() {
        let folder = CatalogKind::Folder {
            volume_key: "disk".into(),
            folder: "Birds".into(),
            name: "Birds".into(),
        };
        let month = CatalogKind::Month {
            year: 2024,
            month: 5,
        };
        for mut tab in [
            folder_tab(),
            catalog_tab(CatalogKind::Search),
            catalog_tab(CatalogKind::AllPhotos),
            catalog_tab(month.clone()),
            catalog_tab(folder),
        ] {
            // Without a search and a filter: the window as New opens it. A condition for the stars
            // says nothing alone.
            tab.filter.condition = StarCondition::Exactly;
            let empty = tab_rules(&tab, None, &[]);
            assert_eq!(empty, all_of(Vec::new()));
            let mut draft = CollectionDraft::from_tab(&empty.unwrap(), folder_text);
            assert_eq!((draft.mode, draft.rules_mut().len()), (Match::All, 1));
            assert_eq!(
                draft.rules_mut()[0].field(),
                RuleField::Row(Field::FileName)
            );
            assert_eq!(draft.rules_mut()[0].rule(), Err(Missing::Value));

            let rules = narrow(&mut tab);
            assert_eq!(tab_rules(&tab, None, &[]), all_of(rules));
        }

        // A month is the row that the tab has for it, and is left out once the user removed that.
        let mut tab = catalog_tab(month);
        let row = crate::month_capture_row(2024, 5).unwrap();
        tab.meta_filter.set_rows(vec![row.clone()]);
        assert_eq!(tab_rules(&tab, None, &[]), all_of(vec![Rule::Row(row)]));
    }

    #[test]
    fn a_search_counts_as_typed_and_only_with_a_word() {
        let mut tab = folder_tab();
        for (applied, typed, rule) in [
            ("owl", None, Some("owl")),
            ("", Some("hawk"), Some("hawk")),
            ("owl", Some(" hawk owl "), Some(" hawk owl ")),
            ("owl", Some(""), None),
            ("owl", Some(" \t "), None),
            (" \u{3000} ", None, None),
        ] {
            tab.meta_filter.set_search(applied);
            let rules = rule.map(|text| Rule::AnyText(text.into()));
            assert_eq!(
                tab_rules(&tab, typed, &[]),
                all_of(rules.into_iter().collect()),
                "{applied:?}, {typed:?}"
            );
        }
    }

    #[test]
    fn a_tab_that_no_rule_describes_or_that_shows_nothing_says_so() {
        for kind in [
            CatalogKind::Undated,
            CatalogKind::LastImport,
            CatalogKind::Missing,
            CatalogKind::Unreadable,
        ] {
            let mut tab = catalog_tab(kind);
            assert_eq!(tab_rules(&tab, None, &[]), Err(TabBlocked::NoRule));
            narrow(&mut tab);
            assert_eq!(tab_rules(&tab, Some("owl"), &[]), Err(TabBlocked::NoRule));
        }
        let mut tab = Tab::default();
        assert_eq!(tab_rules(&tab, None, &[]), Err(TabBlocked::EmptyTab));
        narrow(&mut tab);
        assert_eq!(tab_rules(&tab, None, &[]), Err(TabBlocked::EmptyTab));
    }

    #[test]
    fn a_collections_rules_come_from_the_list_and_only_all_takes_the_tabs_own() {
        let rules = every_rule();
        let sets: Vec<_> = [Match::All, Match::Any, Match::None]
            .map(|mode| RuleSet::new(mode, rules.clone()).unwrap())
            .into();
        let list = collections(vec![
            ("All", sets[0].clone()),
            ("Any", sets[1].clone()),
            ("None", sets[2].clone()),
        ]);
        for (collection, set) in list.iter().zip(&sets) {
            // The tab's own copy is an older one, with another name, mode and rule.
            let mut tab = catalog_tab(CatalogKind::Collection {
                id: collection.id(),
                name: "Before".into(),
                rules: RuleSet::new(
                    match set.mode() {
                        Match::All => Match::Any,
                        Match::Any | Match::None => Match::All,
                    },
                    vec![Rule::AnyText("before".into())],
                )
                .unwrap(),
            });
            assert_eq!(&untouched(&tab, &list), set);
            // A blank search is none.
            assert!(tab_rules(&tab, Some("  "), &list).is_ok());

            let typed = tab_rules(&tab, Some("owl"), &list);
            let own = narrow(&mut tab);
            if set.mode() == Match::All {
                let mut both = rules.clone();
                both.push(Rule::AnyText("owl".into()));
                assert_eq!(typed, all_of(both));
                let both = rules.iter().cloned().chain(own).collect();
                assert_eq!(
                    untouched(&tab, &list),
                    RuleSet::new(Match::All, both).unwrap()
                );
            } else {
                assert_eq!(typed, Err(TabBlocked::Filtered));
                // Each condition alone is enough.
                for only in 0..4 {
                    let mut one = tab.clone();
                    if only != 0 {
                        one.meta_filter.set_search("");
                    }
                    if only != 1 {
                        one.filter.stars = StarFilter::All;
                    }
                    if only != 2 {
                        one.filter.label = LabelFilter::all();
                    }
                    if only != 3 {
                        one.meta_filter.set_rows(Vec::new());
                    }
                    assert_eq!(tab_rules(&one, None, &list), Err(TabBlocked::Filtered));
                }
            }
            let others: Vec<_> = list
                .iter()
                .filter(|other| other.id() != collection.id())
                .cloned()
                .collect();
            assert_eq!(
                tab_rules(&tab, None, &others),
                Err(TabBlocked::CollectionGone)
            );
        }
    }

    #[test]
    fn the_window_of_a_tab_shows_a_value_rounded_and_saves_the_bound_behind_it() {
        let bound = row(Field::ExposureTime, Condition::AtMost(0.004_000_000_01));
        let day = row(Field::CaptureDate, Condition::AtLeast(10.5 * DAY));
        let mut tab = folder_tab();
        set_rows(&mut tab, &[bound.clone(), day.clone()]);
        let rules = tab_rules(&tab, None, &[]).unwrap();
        let mut draft = CollectionDraft::from_tab(&rules, folder_text);
        let shown: Vec<_> = draft
            .rules_mut()
            .iter_mut()
            .map(|rule| row_of(rule).text().to_owned())
            .collect();
        assert_eq!(shown, ["1/250", "1970-01-11"]);
        assert_eq!(draft.rules_mut()[0].rule(), Ok(bound));
        assert_eq!(draft.rules_mut()[1].rule(), Ok(day));
        // Not a changed one.
        *row_of(&mut draft.rules_mut()[1]).text_mut() = "1970-01-12".into();
        assert_eq!(
            draft.rules_mut()[1].rule(),
            Ok(row(Field::CaptureDate, Condition::AtLeast(11.0 * DAY)))
        );
    }

    #[test]
    fn a_collections_name_is_checked_in_its_own_group() {
        let dir = std::env::temp_dir().join(format!(
            "rawstride-collection-draft-group-{}",
            std::process::id()
        ));
        std::fs::create_dir(&dir).unwrap();
        let mut list = SmartCollections::open(Some(dir.join("collections.json"))).unwrap();
        let rules = set(vec![Rule::AnyText("owl".into())]);
        let group = list.add_group(None, "Birds").unwrap();
        list.add("Best", rules.clone()).unwrap();
        let id = list.add_in(Some(group), "Owl", rules.clone()).unwrap();
        list.add_in(Some(group), "Osprey", rules.clone()).unwrap();
        let edit = |list: &SmartCollections, name: &str| {
            let now = list.collections().iter().find(|e| e.id() == id).unwrap();
            let place = GroupField::at(list, now.place());
            let mut draft = CollectionDraft::edit(now, place, folder_text).unwrap();
            draft.name = name.to_owned();
            draft
        };
        for (name, result) in [
            ("best", Ok(rules.clone())),
            ("Birds", Ok(rules.clone())),
            ("OSPREY", Err(SaveBlocked::NameInUse)),
        ] {
            let draft = edit(&list, name);
            assert_eq!(draft.result(list.collections()), result, "{name}");
        }
        // A new collection is made at the top level.
        for (name, result) in [
            ("Osprey", Ok(rules.clone())),
            ("best", Err(SaveBlocked::NameInUse)),
        ] {
            let mut draft = edit(&list, name);
            draft.edited = None;
            draft.group = GroupField::default();
            assert_eq!(draft.result(list.collections()), result, "new {name}");
        }
        let open = edit(&list, "Owl");
        list.move_collection(id, None).unwrap();
        assert_eq!(
            open.result(list.collections()),
            Err(SaveBlocked::Changed),
            "moved while the window was open"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Birds with Owls in it, and Trips; Best and Osprey in Birds, best at the top. The list is what
    /// `check` is given to change.
    fn with_groups(name: &str, check: impl FnOnce(&mut SmartCollections, [GroupId; 3])) {
        let dir = std::env::temp_dir().join(format!(
            "rawstride-collection-draft-{name}-{}",
            std::process::id()
        ));
        std::fs::create_dir(&dir).unwrap();
        let mut list = SmartCollections::open(Some(dir.join("collections.json"))).unwrap();
        let rules = || set(vec![Rule::AnyText("owl".into())]);
        let birds = list.add_group(None, "Birds").unwrap();
        let owls = list.add_group(Some(birds), "Owls").unwrap();
        let trips = list.add_group(None, "Trips").unwrap();
        list.add_in(Some(birds), "Best", rules()).unwrap();
        list.add_in(Some(birds), "Osprey", rules()).unwrap();
        list.add("best", rules()).unwrap();
        check(&mut list, [birds, owls, trips]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_name_is_checked_in_the_chosen_group_also_when_it_is_untouched() {
        with_groups("names", |list, [birds, owls, _]| {
            let top = &list.collections()[2];
            let mut draft =
                CollectionDraft::edit(top, GroupField::at(list, None), folder_text).unwrap();
            assert!(draft.rules_to_save(list).is_ok());
            assert!(!draft.moves());
            draft.group = GroupField::at(list, Some(birds));
            assert!(draft.moves());
            assert_eq!(draft.rules_to_save(list), Err(SaveBlocked::NameInUse));
            draft.group = GroupField::at(list, Some(owls));
            assert!(draft.rules_to_save(list).is_ok());
            let mut draft = CollectionDraft::new();
            draft.group = GroupField::starting(list, Some(birds));
            assert!(draft.moves(), "a new one is a new row");
            assert_eq!(draft.rules_to_save(list), Err(SaveBlocked::EmptyName));
        });
    }

    #[test]
    fn a_group_is_the_chosen_one_only_with_all_above_it_as_they_were() {
        type Edit = fn(&mut SmartCollections, [GroupId; 3]);
        let edits: [(&str, Edit, Result<(), SaveBlocked>); 7] = [
            (
                "beside",
                |list, [.., trips]| list.rename_group(trips, "Day").unwrap(),
                Ok(()),
            ),
            (
                "own",
                |list, [_, owls, _]| list.rename_group(owls, "Day").unwrap(),
                Err(SaveBlocked::PlaceChanged),
            ),
            (
                "above",
                |list, [birds, ..]| list.rename_group(birds, "Day").unwrap(),
                Err(SaveBlocked::PlaceChanged),
            ),
            (
                "moved",
                |list, [_, owls, trips]| list.move_group(owls, Some(trips)).unwrap(),
                Err(SaveBlocked::PlaceChanged),
            ),
            (
                "above-moved",
                |list, [birds, _, trips]| list.move_group(birds, Some(trips)).unwrap(),
                Err(SaveBlocked::PlaceChanged),
            ),
            (
                "above-gone",
                |list, [birds, ..]| list.remove_group(birds).unwrap(),
                Err(SaveBlocked::PlaceChanged),
            ),
            (
                "gone",
                |list, [_, owls, _]| list.remove_group(owls).unwrap(),
                Err(SaveBlocked::PlaceGone),
            ),
        ];
        for (what, edit, expected) in edits {
            with_groups(&format!("chosen-{what}"), |list, ids| {
                let mut draft = GroupDraft::new(GroupField::at(list, Some(ids[1])));
                draft.name = "New".into();
                let mut started = GroupField::starting(list, Some(ids[1]));
                assert_eq!(draft.check(list), Ok(()));
                draft.group.open_list(list);
                edit(list, ids);
                assert_eq!(draft.check(list), expected, "{what}");
                draft.group.read_again(list);
                assert!(!draft.group.list_open(), "made of the old groups");
                assert_eq!(draft.check(list), expected, "{what}");
                started.read_again(list);
                let gone = expected == Err(SaveBlocked::PlaceGone);
                assert_eq!(started.place().is_none(), gone, "{what}");
                assert_eq!(started.check(list), if gone { Ok(()) } else { expected });
            });
        }
    }

    #[test]
    fn the_list_of_groups_opens_at_the_group_and_closing_it_chooses_nothing() {
        with_groups("list", |list, [birds, owls, trips]| {
            let mut field = GroupField::starting(list, Some(owls));
            assert_eq!(field.text(), "Birds › Owls");
            field.open_list(list);
            let open = field.list_mut().unwrap();
            assert_eq!(open.unfolded, [birds].into());
            assert_eq!(open.selected, Some(owls));
            open.selected = Some(trips);
            field.close_list();
            assert_eq!(field.place(), Some(owls));
            field.open_list(list);
            field.list_mut().unwrap().selected = Some(trips);
            field.choose(list);
            assert_eq!((field.place(), field.list_open()), (Some(trips), false));
            field.open_list(list);
            field.list_mut().unwrap().selected = None;
            field.choose(list);
            assert_eq!((field.place(), field.text()), (None, "Top Level".into()));

            // One that is gone is not chosen again by its identity.
            let mut field = GroupField::at(list, Some(owls));
            list.remove_group(owls).unwrap();
            field.open_list(list);
            assert_eq!(field.list_mut().unwrap().selected, None);
        });
    }

    #[test]
    fn a_renamed_group_is_checked_beside_the_others_of_its_place() {
        with_groups("rename", |list, [birds, owls, trips]| {
            let draft = |list: &SmartCollections, id, name: &str| {
                let group = list.groups().iter().find(|group| group.id() == id);
                let mut draft = GroupDraft::rename(group.unwrap());
                draft.name = name.into();
                draft
            };
            for (id, name, result) in [
                (trips, "Trips", Ok(())),
                (trips, "TRIPS", Ok(())),
                (trips, "best", Ok(())),
                (trips, "birds ", Err(SaveBlocked::GroupNameInUse)),
                (trips, " ", Err(SaveBlocked::EmptyName)),
                (owls, "Birds", Ok(())),
            ] {
                assert_eq!(draft(list, id, name).check(list), result, "{name}");
            }
            let open = draft(list, owls, "Day");
            list.rename_group(birds, "Other").unwrap();
            assert_eq!(open.check(list), Ok(()));
            list.move_group(owls, None).unwrap();
            assert_eq!(open.check(list), Err(SaveBlocked::GroupChanged));
            list.remove_group(owls).unwrap();
            assert_eq!(open.check(list), Err(SaveBlocked::GroupGone));
        });
    }

    #[test]
    fn a_collection_is_named_with_its_group_when_another_has_the_name() {
        with_groups("labels", |list, _| {
            let ids: Vec<_> = list.collections().iter().map(SmartCollection::id).collect();
            assert_eq!(
                collection_names(list, &ids),
                ["Best (in Birds)", "Osprey", "best (at Top Level)"]
            );
            // Also when it is the only one to name.
            assert_eq!(collection_names(list, &ids[..1]), ["Best (in Birds)"]);
        });
    }

    #[test]
    fn a_group_is_named_with_those_above_it_when_another_has_the_name() {
        with_groups("group-labels", |list, [birds, owls, trips]| {
            let other = list.add_group(Some(trips), "OWLS").unwrap();
            let names = [birds, owls, trips, other].map(|id| group_name(list, id).unwrap());
            assert_eq!(
                names,
                ["Birds", "Owls (in Birds)", "Trips", "OWLS (in Trips)"]
            );
            list.move_group(other, None).unwrap();
            assert_eq!(group_name(list, other).unwrap(), "OWLS (at Top Level)");
            // A collection's name does not count.
            list.rename_group(trips, "Best").unwrap();
            assert_eq!(group_name(list, trips).unwrap(), "Best");
            list.remove_group(other).unwrap();
            assert_eq!(group_name(list, other), None);
            assert_eq!(group_name(list, owls).unwrap(), "Owls");
        });
    }

    /// The draft with the row of `place` clicked.
    fn moving(
        list: &SmartCollections,
        row: impl Into<NumberedRow>,
        place: Option<GroupId>,
    ) -> MoveDraft {
        let mut draft = MoveDraft::new(list, row.into()).unwrap();
        draft.list_mut().unwrap().selected = place;
        draft.choose_selected(list);
        draft
    }

    #[test]
    fn a_move_is_checked_for_the_chosen_group_alone_and_in_order() {
        with_groups("moves", |list, [birds, owls, trips]| {
            let inner = list.add_group(Some(owls), "Birds").unwrap();
            let same = list.add_group(Some(trips), "owls").unwrap();
            let [best, osprey, top] = [0, 1, 2].map(|index| list.collections()[index].id());
            for (id, place, result) in [
                (best, Some(birds), Err(MoveBlocked::Here)),
                (best, None, Err(MoveBlocked::NameInUse)),
                (top, Some(birds), Err(MoveBlocked::NameInUse)),
                (top, Some(owls), Ok(())),
                (osprey, None, Ok(())),
            ] {
                let draft = moving(list, id, place);
                assert_eq!(draft.check(list), result, "{id:?} to {place:?}");
                assert_eq!((draft.row(), draft.place()), (id.into(), place));
            }
            for (id, place, result) in [
                (owls, Some(birds), Err(MoveBlocked::Here)),
                (owls, Some(owls), Err(MoveBlocked::IntoItself)),
                (owls, Some(inner), Err(MoveBlocked::IntoItself)),
                (owls, Some(trips), Err(MoveBlocked::GroupNameInUse)),
                (owls, None, Ok(())),
                (owls, Some(same), Ok(())),
                // Owls has a Birds, and lies in the moved one.
                (birds, Some(owls), Err(MoveBlocked::IntoItself)),
                (birds, None, Err(MoveBlocked::Here)),
            ] {
                let draft = moving(list, id, place);
                assert_eq!(draft.check(list), result, "{id} to {place:?}");
            }
            // A collection's name does not stand in a group's way, nor the other way round.
            list.rename_group(trips, "Best").unwrap();
            assert_eq!(moving(list, trips, Some(birds)).check(list), Ok(()));
            list.rename_group(same, "Osprey").unwrap();
            assert_eq!(moving(list, osprey, Some(trips)).check(list), Ok(()));
            assert!(MoveDraft::new(list, NumberedRow::Group(birds)).is_some());
            list.remove_group(inner).unwrap();
            assert!(MoveDraft::new(list, NumberedRow::Group(inner)).is_none());
        });
    }

    #[test]
    fn the_choice_of_a_move_is_kept_from_the_click_and_its_list_is_made_again() {
        with_groups("move-again", |list, [birds, owls, trips]| {
            let mut open = MoveDraft::new(list, NumberedRow::Group(trips)).unwrap();
            assert_eq!(open.list_mut().unwrap().selected, None);
            let draft = moving(list, trips, Some(owls));
            assert_eq!(draft.check(list), Ok(()));
            let elsewhere = list.add_group(None, "Elsewhere").unwrap();
            list.move_group(birds, Some(elsewhere)).unwrap();
            let changed = Err(MoveBlocked::Place(SaveBlocked::PlaceChanged));
            let mut draft = WindowDraft::Move(draft);
            draft.read_again(list);
            assert!(!draft.list_open(), "Escape is the window's");
            assert!(draft.name_mut().is_none() && draft.group_mut().is_none());
            let WindowDraft::Move(draft) = &mut draft else {
                panic!("another window");
            };
            let open = draft.list_mut().unwrap();
            assert_eq!(open.unfolded, [birds, elsewhere].into());
            assert_eq!((open.selected, open.reveal), (Some(owls), true));
            assert_eq!(draft.check(list), changed);
            // The same row again.
            draft.choose_selected(list);
            assert_eq!(draft.check(list), Ok(()));

            list.remove_group(owls).unwrap();
            draft.read_again(list);
            let gone = Err(MoveBlocked::Place(SaveBlocked::PlaceGone));
            assert_eq!(draft.check(list), gone);
            assert_eq!(
                draft.list_mut().unwrap().selected,
                Some(owls),
                "no row has it"
            );
            draft.list_mut().unwrap().selected = None;
            draft.choose_selected(list);
            assert_eq!(draft.check(list), Err(MoveBlocked::Here));

            // What is moved comes first.
            list.rename_group(trips, "Travel").unwrap();
            assert_eq!(draft.check(list), Err(MoveBlocked::GroupChanged));
            list.remove_group(trips).unwrap();
            assert_eq!(draft.check(list), Err(MoveBlocked::GroupGone));
        });
    }
}
