//! The draft of the window that makes or edits a smart collection (ADR 0030 §5.10, K-Q180, K-Q181,
//! K-Q184), without UI or I/O. A rule the user has not touched is saved exactly as it was.

use rawstride_catalog::Change;
use rawstride_core::rating_filter::{LabelFilter, StarCondition, StarFilter};
use rawstride_core::smart_collection::{Match, Rule, RuleError, RuleSet};

use crate::filter_window::{DraftRow, Missing};
use crate::library_catalog::{CatalogRow, CatalogRowId, LibraryCatalog};
use crate::meta_filter::Field;
use crate::smart_collections::{
    CollectionError, CollectionId, SmartCollection, checked_name, followed_place, followed_rule,
};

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
    /// The rule as Edit opened it.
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

    /// Moves the rule's folder, and the rule as Edit opened it, as the catalog has made `change`.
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

/// Why a collection cannot be saved as it stands in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveBlocked {
    /// The edited collection is no longer in the file.
    Gone,
    /// The edited collection is another in the file than when Edit opened it.
    Changed,
    EmptyName,
    NameInUse,
    NoRules,
    Incomplete,
}

#[derive(Clone, Debug)]
pub struct CollectionDraft {
    pub name: String,
    pub mode: Match,
    rules: Vec<DraftRule>,
    /// The collection as Edit opened it; `None` for a new one.
    edited: Option<SmartCollection>,
    folders: Option<RuleFolders>,
}

impl CollectionDraft {
    /// All of the rules, and one empty rule.
    pub fn new() -> Self {
        Self {
            name: String::new(),
            mode: Match::All,
            rules: vec![DraftRule::new()],
            edited: None,
            folders: None,
        }
    }

    /// `None` for a collection whose rules are not known. `folder_text` gives the shown path of a
    /// rule's folder from its volume key and path.
    pub fn edit(
        collection: &SmartCollection,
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
            edited: Some(collection.clone()),
            folders: None,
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

    /// The rules to save among `collections`, those of the file as last read, or why not.
    pub fn result(&self, collections: &[SmartCollection]) -> Result<RuleSet, SaveBlocked> {
        if let Some(edited) = &self.edited {
            match collections.iter().find(|now| now.id() == edited.id()) {
                None => return Err(SaveBlocked::Gone),
                Some(now) if now != edited => return Err(SaveBlocked::Changed),
                Some(_) => {}
            }
        }
        checked_name(collections, self.edited(), &self.name).map_err(|error| match error {
            CollectionError::EmptyName => SaveBlocked::EmptyName,
            _ => SaveBlocked::NameInUse,
        })?;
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
            let mut draft = CollectionDraft::edit(&list[0], folder_text).unwrap();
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
        let mut draft = CollectionDraft::edit(&list[0], folder_text).unwrap();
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
        let mut draft = CollectionDraft::edit(&list[0], folder_text).unwrap();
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
        let mut draft = CollectionDraft::edit(&list[0], folder_text).unwrap();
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

        let draft = CollectionDraft::edit(&list[0], folder_text).unwrap();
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
        let mut draft = CollectionDraft::edit(&list[0], folder_text).unwrap();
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
        let draft = CollectionDraft::edit(&list[0], folder_text).unwrap();
        assert_eq!(draft.value_list_fields(), [Field::Keywords, Field::City]);
    }
}
