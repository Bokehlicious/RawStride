//! The numbers of the smart collections and their groups (ADR 0030 §5.10, K-Q186, K-Q189, K-Q213,
//! K-Q216, K-Q225, K-Q230): which one is known and what is counted next. The shell sends the
//! counts and draws the numbers; the time is given to each call, so nothing here waits or reads a
//! clock.

use std::collections::{BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rawstride_core::smart_collection::RuleSet;

use crate::settings::ExternalProgram;
use crate::smart_collections::{CollectionId, GroupId};

/// The pause before a failed count is tried again; it doubles with each failure in a row.
const FIRST_RETRY: Duration = Duration::from_secs(5);
/// The longest pause before a failed count is tried again.
const LONGEST_RETRY: Duration = Duration::from_secs(300);

/// A row of the section Collections, which can have a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NumberedRow {
    Collection(CollectionId),
    Group(GroupId),
}

impl From<CollectionId> for NumberedRow {
    fn from(id: CollectionId) -> Self {
        Self::Collection(id)
    }
}

impl From<GroupId> for NumberedRow {
    fn from(id: GroupId) -> Self {
        Self::Group(id)
    }
}

/// A count for the catalog's worker.
#[derive(Clone, Debug, PartialEq)]
pub struct CollectionCount {
    /// Never used again in this run of the program.
    pub number: u64,
    /// The collection's rules, or those of every collection in the group: an image that several
    /// of them find is counted once.
    pub sets: Arc<[RuleSet]>,
    pub programs: Vec<ExternalProgram>,
    pub show_exports: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum NextCount {
    /// Nothing is due, or a count is not answered yet.
    Nothing,
    /// The next count is due after this time.
    After(Duration),
    /// Sent now: it counts as sent once it is returned.
    Send(CollectionCount),
}

/// What a number is of, compared instead of the rules themselves: the collection alone, or every
/// collection in the group at any depth, in whatever order and place in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Held {
    /// The sum of a hash of each collection's identity and revision.
    sum: u128,
    collections: usize,
    /// How many of them cannot be opened.
    closed: usize,
}

impl Held {
    fn collection(id: CollectionId, revision: u64, opens: bool) -> Self {
        let half = |half: u8| {
            let mut hasher = DefaultHasher::new();
            (half, id, revision).hash(&mut hasher);
            u128::from(hasher.finish())
        };
        Self {
            sum: (half(0) << 64) | half(1),
            collections: 1,
            closed: usize::from(!opens),
        }
    }

    fn add(&mut self, other: Self) {
        self.sum = self.sum.wrapping_add(other.sum);
        self.collections += other.collections;
        self.closed += other.closed;
    }

    /// Whether the worker is asked for its number. A group without collections has 0 anyway, and
    /// a collection that cannot be opened has none, nor has a group that holds one (K-Q225).
    fn is_counted(self) -> bool {
        self.collections > 0 && self.closed == 0
    }
}

/// What is known of a row's number.
#[derive(Clone, Copy, Debug, Default)]
struct Progress {
    /// The number shown.
    number: Option<u64>,
    /// `CollectionNumbers::writes` when the count of `number` was sent; `None` when the row has
    /// not been counted with its contents, the settings and the opening of now.
    counted: Option<u64>,
    /// The number of its last count, 0 before the first.
    last_count: u64,
    failures: u32,
    /// When its failed count is tried again.
    retry_at: Option<Instant>,
}

impl Progress {
    /// Its number is not known any more.
    fn forget(&mut self) {
        *self = Self {
            last_count: self.last_count,
            ..Self::default()
        };
    }

    /// Whether its number is shown and a catalog write has come since it was counted.
    fn overtaken(&self, writes: u64) -> bool {
        self.counted.is_some_and(|counted| counted != writes)
    }
}

#[derive(Debug)]
struct Entry {
    row: NumberedRow,
    /// The group it is in, in `CollectionNumbers::entries`; `None` at the top level.
    place: Option<usize>,
    /// A collection's rules; `None` for one that cannot be opened, and for a group.
    rules: Option<RuleSet>,
    /// New whenever a collection's rules, or whether it can be opened, change; 0 for a group.
    revision: u64,
    held: Held,
    progress: Progress,
}

/// The count sent and not answered.
#[derive(Debug)]
struct Sent {
    number: u64,
    row: NumberedRow,
    held: Held,
    writes: u64,
    /// Not for older contents, other settings or another opening of the catalog.
    wanted: bool,
}

/// The collections and groups of this opening of the catalog and their numbers.
///
/// Only those whose rows are drawn are counted: what lies in a folded group keeps its number and
/// waits until the group is unfolded. After catalog writes they are counted again in rounds: a
/// round takes each overtaken one once, the collections first, without a pause between them, and
/// the next round begins no sooner than the interval after the last number came. One without a
/// number waits for no round.
#[derive(Debug, Default)]
pub struct CollectionNumbers {
    /// The groups first, then the collections.
    entries: Vec<Entry>,
    /// Where each row's entry is.
    at: HashMap<NumberedRow, usize>,
    /// The groups in `entries`, each after every group in it.
    groups_up: Vec<usize>,
    /// The groups that are unfolded in the list.
    unfolded: BTreeSet<GroupId>,
    /// The entries that are drawn with those unfolded and can be counted.
    drawn: Vec<usize>,
    /// The programs with an active profile.
    programs: Vec<ExternalProgram>,
    show_exports: bool,
    /// Raised by each catalog write that can change a number.
    writes: u64,
    /// The last revision given; never set back.
    last_revision: u64,
    /// The number of the last count sent; never set back.
    last_count: u64,
    /// `last_count` when the round began: one last counted after it has had its turn.
    round: u64,
    /// When the last number came.
    number_came: Option<Instant>,
    sent: Option<Sent>,
}

impl CollectionNumbers {
    /// The list as read or saved: the groups, and the collections with their rules, `None` for one
    /// that cannot be opened, each with the group it is in. A collection with the same rules as
    /// before keeps its number, whatever its name and place, and so does a group that holds the
    /// same collections with the same rules, at whatever depth.
    pub fn set_collections<'a>(
        &mut self,
        groups: impl IntoIterator<Item = (GroupId, Option<GroupId>)>,
        collections: impl IntoIterator<Item = (CollectionId, Option<GroupId>, Option<&'a RuleSet>)>,
    ) {
        let mut before = std::mem::take(&mut self.entries);
        let before_at = std::mem::take(&mut self.at);

        let mut places = Vec::new();
        for (id, place) in groups {
            places.push(place);
            self.push(Entry {
                row: id.into(),
                place: None,
                rules: None,
                revision: 0,
                held: Held::default(),
                progress: Progress::default(),
            });
        }
        for (entry, place) in self.entries.iter_mut().zip(places) {
            entry.place = place.and_then(|id| self.at.get(&id.into()).copied());
        }
        let group_count = self.entries.len();
        for (id, place, rules) in collections {
            let place = place.and_then(|id| self.at.get(&id.into()).copied());
            let kept = before_at
                .get(&id.into())
                .and_then(|&index| before.get_mut(index))
                .filter(|entry| entry.rules.as_ref() == rules);
            let (rules, revision) = match kept {
                Some(entry) => (entry.rules.take(), entry.revision),
                None => {
                    self.last_revision += 1;
                    (rules.cloned(), self.last_revision)
                }
            };
            let held = Held::collection(id, revision, rules.is_some());
            if let Some(group) = place.and_then(|index| self.entries.get_mut(index)) {
                group.held.add(held);
            }
            self.push(Entry {
                row: id.into(),
                place,
                rules,
                revision,
                held,
                progress: Progress::default(),
            });
        }
        self.add_up_groups(group_count);

        for entry in &mut self.entries {
            let old = before_at
                .get(&entry.row)
                .and_then(|&index| before.get(index));
            if let Some(old) = old.filter(|old| old.held == entry.held) {
                entry.progress = old.progress;
            }
        }
        if let Some(sent) = &mut self.sent {
            let entry = self.at.get(&sent.row);
            let entry = entry.and_then(|&index| self.entries.get(index));
            sent.wanted &= entry.is_some_and(|entry| entry.held == sent.held);
        }
        self.find_drawn();
    }

    fn push(&mut self, entry: Entry) {
        self.at.insert(entry.row, self.entries.len());
        self.entries.push(entry);
    }

    /// Adds what each of the first `group_count` entries holds to the group it is in, from the
    /// deepest groups up. Groups can lie in each other thousands deep, so without recursion.
    fn add_up_groups(&mut self, group_count: usize) {
        // How many of the groups directly in each group are not added yet.
        let mut waits_for = vec![0_usize; group_count];
        for entry in self.entries.iter().take(group_count) {
            if let Some(waits) = entry.place.and_then(|index| waits_for.get_mut(index)) {
                *waits += 1;
            }
        }
        let mut whole: Vec<_> = (0..)
            .zip(&waits_for)
            .filter(|&(_, waits)| *waits == 0)
            .map(|(index, _)| index)
            .collect();
        self.groups_up.clear();
        while let Some(index) = whole.pop() {
            self.groups_up.push(index);
            let Some((held, Some(place))) = self
                .entries
                .get(index)
                .map(|entry| (entry.held, entry.place))
            else {
                continue;
            };
            if let Some(above) = self.entries.get_mut(place) {
                above.held.add(held);
            }
            if let Some(waits) = waits_for.get_mut(place) {
                *waits -= 1;
                if *waits == 0 {
                    whole.push(place);
                }
            }
        }
    }

    /// The groups that are unfolded in the list now. Nothing is worked out again while they are
    /// the same.
    pub fn set_unfolded(&mut self, unfolded: &BTreeSet<GroupId>) {
        if self.unfolded != *unfolded {
            self.unfolded.clone_from(unfolded);
            self.find_drawn();
        }
    }

    /// A row is drawn when each group above it is unfolded, as in `CollectionTree::visible_rows`.
    fn find_drawn(&mut self) {
        // The groups whose own rows are drawn and that are unfolded.
        let mut open = vec![false; self.groups_up.len()];
        let is_drawn = |open: &[bool], entry: &Entry| {
            entry
                .place
                .is_none_or(|index| open.get(index) == Some(&true))
        };
        for &index in self.groups_up.iter().rev() {
            if let Some(entry) = self.entries.get(index)
                && let NumberedRow::Group(id) = &entry.row
                && self.unfolded.contains(id)
                && is_drawn(&open, entry)
                && let Some(open) = open.get_mut(index)
            {
                *open = true;
            }
        }
        self.drawn = (0..)
            .zip(&self.entries)
            .filter(|(_, entry)| entry.held.is_counted() && is_drawn(&open, entry))
            .map(|(index, _)| index)
            .collect();
    }

    /// The window lets go of the catalog: no number of this opening is shown again. A count sent
    /// is still waited for (`answer`), unless it was dropped (`dropped`).
    pub fn close(&mut self) {
        self.entries.clear();
        self.at.clear();
        self.groups_up.clear();
        self.drawn.clear();
        self.number_came = None;
        if let Some(sent) = &mut self.sent {
            sent.wanted = false;
        }
    }

    /// The saved editor profiles and Show Exports as Own Images. Other values than before take
    /// every number away; returns whether they did. Only the names and the profiles of the
    /// programs with an active profile are compared, since nothing else counts.
    pub fn set_settings(&mut self, programs: &[ExternalProgram], show_exports: bool) -> bool {
        let active = || {
            programs
                .iter()
                .filter(|program| program.profile.is_active())
        };
        if self.show_exports == show_exports
            && active().count() == self.programs.len()
            && active()
                .zip(&self.programs)
                .all(|(new, old)| new.name == old.name && new.profile == old.profile)
        {
            return false;
        }
        self.programs = active().cloned().collect();
        self.show_exports = show_exports;
        for entry in &mut self.entries {
            entry.progress.forget();
        }
        if let Some(sent) = &mut self.sent {
            sent.wanted = false;
        }
        true
    }

    /// A catalog write that can change a number was committed.
    pub fn catalog_changed(&mut self) {
        self.writes = self.writes.wrapping_add(1);
    }

    /// The number shown in the row; always 0 for a group without any collection.
    pub fn number(&self, row: impl Into<NumberedRow>) -> Option<u64> {
        let entry = self.entries.get(*self.at.get(&row.into())?)?;
        if entry.held.collections == 0 {
            return Some(0);
        }
        entry.progress.number
    }

    /// Whether a count is sent and not answered. While it runs, the worker has the file open.
    pub fn count_unanswered(&self) -> bool {
        self.sent.is_some()
    }

    /// What to count at `now`, with `interval` between two rounds. Of those due, collections go
    /// before groups, and one that failed goes last; among equals the one counted longest ago goes
    /// first, so each is reached before any is counted a second time. `gather` gives the rules of
    /// every collection in a group, and is called only for a group that is sent now.
    pub fn next(
        &mut self,
        now: Instant,
        interval: Duration,
        gather: impl FnOnce(GroupId) -> Option<Arc<[RuleSet]>>,
    ) -> NextCount {
        if self.sent.is_some() {
            return NextCount::Nothing;
        }
        let until = |time: Instant| time.saturating_duration_since(now);
        let writes = self.writes;
        let entries = &self.entries;
        let drawn = || {
            let entries = self.drawn.iter().map(|&index| (index, entries.get(index)));
            entries.filter_map(|(index, entry)| Some((index, entry?)))
        };
        // The next round begins when each one has had its turn, also those without a number. A
        // failed count has a time of its own and holds up no round.
        let had_turn = |progress: &Progress| match progress.counted {
            Some(_) => !progress.overtaken(writes) || progress.last_count > self.round,
            None => progress.retry_at.is_some(),
        };
        let mut round_wait = None;
        if drawn().any(|(_, entry)| entry.progress.overtaken(writes))
            && drawn().all(|(_, entry)| had_turn(&entry.progress))
        {
            let wait = self.number_came.map_or(Duration::ZERO, |came| {
                came.checked_add(interval).map_or(Duration::MAX, until)
            });
            if wait.is_zero() {
                self.round = self.last_count;
            } else {
                round_wait = Some(wait);
            }
        }
        let round = self.round;
        let wait = |progress: &Progress| match (progress.retry_at, progress.counted) {
            (Some(retry), _) => Some(until(retry)),
            (None, None) => Some(Duration::ZERO),
            (None, Some(_)) if !progress.overtaken(writes) => None,
            (None, Some(_)) if progress.last_count <= round => Some(Duration::ZERO),
            (None, Some(_)) => round_wait,
        };
        let due = drawn()
            .filter(|(_, entry)| wait(&entry.progress) == Some(Duration::ZERO))
            .min_by_key(|(_, entry)| {
                let failed = entry.progress.retry_at.is_some();
                let group = matches!(entry.row, NumberedRow::Group(_));
                (failed, group && !failed, entry.progress.last_count)
            })
            .map(|(index, _)| index);
        let Some(index) = due else {
            return drawn()
                .filter_map(|(_, entry)| wait(&entry.progress))
                .min()
                .map_or(NextCount::Nothing, NextCount::After);
        };
        let Some(entry) = self.entries.get_mut(index) else {
            return NextCount::Nothing;
        };
        self.last_count += 1;
        let number = self.last_count;
        entry.progress.last_count = number;
        let sets = match entry.row {
            NumberedRow::Collection(_) => entry.rules.clone().map(|rules| Arc::from([rules])),
            NumberedRow::Group(id) => gather(id),
        };
        self.sent = Some(Sent {
            number,
            row: entry.row,
            held: entry.held,
            writes,
            wanted: true,
        });
        let Some(sets) = sets else {
            // Not in the list it was made from: as a failed count.
            self.answer(number, None, now);
            return NextCount::After(FIRST_RETRY);
        };
        NextCount::Send(CollectionCount {
            number,
            sets,
            programs: self.programs.clone(),
            show_exports: self.show_exports,
        })
    }

    /// The answer to count `number` came at `now`, `None` for a failed one. One overtaken by a
    /// catalog write alone is shown, and its row is counted again. Returns the row whose number
    /// was set, none for an answer that is thrown away.
    pub fn answer(
        &mut self,
        number: u64,
        images: Option<u64>,
        now: Instant,
    ) -> Option<NumberedRow> {
        let sent = self.sent.take_if(|sent| sent.number == number)?;
        if !sent.wanted {
            return None;
        }
        let entry = self.entries.get_mut(*self.at.get(&sent.row)?)?;
        let progress = &mut entry.progress;
        progress.number = images;
        if images.is_some() {
            progress.counted = Some(sent.writes);
            progress.failures = 0;
            progress.retry_at = None;
            self.number_came = Some(now);
        } else {
            progress.counted = None;
            let pause = 2_u32
                .checked_pow(progress.failures)
                .and_then(|times| FIRST_RETRY.checked_mul(times))
                .map_or(LONGEST_RETRY, |pause| pause.min(LONGEST_RETRY));
            progress.failures = progress.failures.saturating_add(1);
            progress.retry_at = now.checked_add(pause);
        }
        Some(sent.row)
    }

    /// The worker dropped the count before it ran: no answer comes.
    pub fn dropped(&mut self) {
        self.sent = None;
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use rawstride_core::rating_filter::{StarCondition, StarFilter};
    use rawstride_core::smart_collection::{Match, Rule};

    use super::*;
    use crate::editor_profile::{EditorProfile, NamePattern};
    use crate::smart_collections::SmartCollections;

    const INTERVAL: Duration = Duration::from_secs(4);
    const SECOND: Duration = Duration::from_secs(1);

    fn stars(count: u8) -> RuleSet {
        let rule = Rule::Rating(StarFilter::Stars(count), StarCondition::Exactly);
        RuleSet::new(Match::Any, vec![rule]).unwrap()
    }

    /// Identities as the file of collections gives them.
    fn ids<const N: usize>() -> [CollectionId; N] {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!(
            "rawstride-collection-numbers-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&folder).unwrap();
        let mut list = SmartCollections::open(Some(folder.join("collections.json"))).unwrap();
        let ids = std::array::from_fn(|index| list.add(&format!("{index}"), stars(1)).unwrap());
        let _ = std::fs::remove_dir_all(&folder);
        ids
    }

    /// Collections with the rules `stars(1)`, `stars(2)` and so on, so a count tells its own.
    fn numbers<const N: usize>() -> (CollectionNumbers, [CollectionId; N]) {
        let ids = ids();
        let mut numbers = CollectionNumbers::default();
        set(&mut numbers, &ids);
        (numbers, ids)
    }

    fn set(numbers: &mut CollectionNumbers, ids: &[CollectionId]) {
        let rules: Vec<_> = (1..).take(ids.len()).map(stars).collect();
        set_rules(numbers, ids.iter().copied().zip(&rules));
    }

    /// Collections at the top level.
    fn set_rules<'a>(
        numbers: &mut CollectionNumbers,
        collections: impl IntoIterator<Item = (CollectionId, &'a RuleSet)>,
    ) {
        let at_top = |(id, rules)| (id, None, Some(rules));
        numbers.set_collections([], collections.into_iter().map(at_top));
    }

    /// Stands for the rules of every collection in the group.
    fn of_group(id: GroupId) -> RuleSet {
        let rule = Rule::Folder {
            volume_key: "group".into(),
            folder: id.to_string(),
        };
        RuleSet::new(Match::All, vec![rule]).unwrap()
    }

    /// The next count; one of a group has the rules `of_group`.
    fn next(numbers: &mut CollectionNumbers, now: Instant, interval: Duration) -> NextCount {
        numbers.next(now, interval, |id| Some([of_group(id)].into()))
    }

    #[track_caller]
    fn send(numbers: &mut CollectionNumbers, now: Instant) -> CollectionCount {
        match next(numbers, now, INTERVAL) {
            NextCount::Send(count) => count,
            other => panic!("expected a count, got {other:?}"),
        }
    }

    /// Sends the next count, which is of the collection with the rules `stars(expected)`, and
    /// answers it with `images`.
    #[track_caller]
    fn count(
        numbers: &mut CollectionNumbers,
        now: Instant,
        expected: u8,
        images: impl Into<Option<u64>>,
    ) {
        let sent = send(numbers, now);
        assert_eq!(*sent.sets, [stars(expected)]);
        numbers.answer(sent.number, images.into(), now);
    }

    fn program(name: &str, export: Option<&str>) -> ExternalProgram {
        ExternalProgram {
            name: name.into(),
            path: PathBuf::from("editor.exe"),
            profile: EditorProfile {
                edit_file: None,
                export: export.map(|pattern| NamePattern::parse(pattern).unwrap()),
            },
        }
    }

    #[test]
    fn each_collection_is_counted_once_one_at_a_time_and_nothing_is_due_after_that() {
        let now = Instant::now();
        let (mut numbers, [a, b]) = numbers();
        assert_eq!((numbers.number(a), numbers.number(b)), (None, None));
        let first = send(&mut numbers, now);
        assert_eq!(*first.sets, [stars(1)]);
        assert!(numbers.count_unanswered());
        // Not sent twice, and nothing else while it is not answered.
        assert_eq!(
            next(&mut numbers, now + INTERVAL, INTERVAL),
            NextCount::Nothing
        );
        numbers.answer(first.number, Some(0), now);
        assert!(!numbers.count_unanswered());
        count(&mut numbers, now, 2, 7);
        assert_eq!((numbers.number(a), numbers.number(b)), (Some(0), Some(7)));
        assert_eq!(
            next(&mut numbers, now + INTERVAL, INTERVAL),
            NextCount::Nothing
        );
    }

    #[test]
    fn while_writes_keep_coming_each_round_reaches_every_collection_after_a_pause() {
        let mut now = Instant::now();
        let (mut numbers, ids) = numbers::<3>();
        for round in 0..4 {
            for collection in 1..=3 {
                // A commit before and during each count.
                numbers.catalog_changed();
                let sent = send(&mut numbers, now);
                assert_eq!(*sent.sets, [stars(collection)], "round {round}");
                numbers.catalog_changed();
                now += SECOND;
                numbers.answer(sent.number, Some(round), now);
            }
            assert_eq!(ids.map(|id| numbers.number(id)), [Some(round); 3]);
            assert_eq!(
                next(&mut numbers, now, INTERVAL),
                NextCount::After(INTERVAL)
            );
            now += SECOND;
            numbers.catalog_changed();
            assert_eq!(
                next(&mut numbers, now, INTERVAL),
                NextCount::After(INTERVAL - SECOND)
            );
            now += INTERVAL - SECOND;
        }
        // The writes have ended: one more round, and no other.
        for collection in 1..=3 {
            count(&mut numbers, now, collection, 9);
        }
        assert_eq!(
            next(&mut numbers, now + INTERVAL, INTERVAL),
            NextCount::Nothing
        );
    }

    #[test]
    fn without_an_interval_no_collection_is_counted_twice_before_the_others() {
        let now = Instant::now();
        let (mut numbers, _) = numbers::<3>();
        for collection in [1, 2, 3, 1, 2, 3, 1] {
            numbers.catalog_changed();
            let NextCount::Send(sent) = next(&mut numbers, now, Duration::ZERO) else {
                panic!("a count is due");
            };
            assert_eq!(*sent.sets, [stars(collection)]);
            numbers.catalog_changed();
            numbers.answer(sent.number, Some(1), now);
        }
    }

    #[test]
    fn a_write_after_a_rest_is_counted_at_once_and_the_old_number_stays_until_the_answer() {
        let now = Instant::now();
        let (mut numbers, [a]) = numbers();
        count(&mut numbers, now, 1, 5);
        let later = now + INTERVAL;
        numbers.catalog_changed();
        assert_eq!(numbers.number(a), Some(5));
        let sent = send(&mut numbers, later);
        assert_eq!(numbers.number(a), Some(5));
        // Overtaken by a write: shown, and counted again.
        numbers.catalog_changed();
        numbers.answer(sent.number, Some(6), later);
        assert_eq!(numbers.number(a), Some(6));
        assert_eq!(
            next(&mut numbers, later, INTERVAL),
            NextCount::After(INTERVAL)
        );
        count(&mut numbers, later + INTERVAL, 1, 7);
        assert_eq!(numbers.number(a), Some(7));
    }

    #[test]
    fn new_rules_take_the_number_away_and_a_new_name_alone_does_not() {
        let now = Instant::now();
        let (mut numbers, [a, b]) = numbers();
        count(&mut numbers, now, 1, 5);
        // The count of `b` is on its way; its rules stay and those of `a` change.
        let sent = send(&mut numbers, now);
        set_rules(&mut numbers, [(a, &stars(4)), (b, &stars(2))]);
        assert_eq!(numbers.number(a), None);
        numbers.answer(sent.number, Some(8), now);
        assert_eq!(numbers.number(b), Some(8));
        // An answer to older rules is thrown away, and the next count goes.
        let old = send(&mut numbers, now);
        assert_eq!(*old.sets, [stars(4)]);
        set_rules(&mut numbers, [(b, &stars(2)), (a, &stars(3))]);
        assert_eq!(next(&mut numbers, now, INTERVAL), NextCount::Nothing);
        numbers.answer(old.number, Some(99), now);
        assert_eq!((numbers.number(a), numbers.number(b)), (None, Some(8)));
        count(&mut numbers, now, 3, 1);
        assert_eq!(numbers.number(a), Some(1));
        // The answer to a collection that is gone.
        numbers.catalog_changed();
        let gone = send(&mut numbers, now + INTERVAL);
        assert_eq!(*gone.sets, [stars(2)]);
        set_rules(&mut numbers, [(a, &stars(3))]);
        numbers.answer(gone.number, Some(99), now);
        assert_eq!((numbers.number(a), numbers.number(b)), (Some(1), None));
    }

    #[test]
    fn an_answer_from_another_opening_is_thrown_away_and_its_number_is_never_used_again() {
        let now = Instant::now();
        let (mut numbers, ids) = numbers::<1>();
        let old = send(&mut numbers, now);
        numbers.close();
        set(&mut numbers, &ids);
        // It is still running, so the next one waits for it.
        assert!(numbers.count_unanswered());
        assert_eq!(next(&mut numbers, now, INTERVAL), NextCount::Nothing);
        numbers.answer(old.number, Some(99), now);
        assert_eq!(numbers.number(ids[0]), None);
        let new = send(&mut numbers, now);
        assert!(new.number > old.number);
        // The old answer once more changes nothing.
        numbers.answer(old.number, Some(99), now);
        assert!(numbers.count_unanswered());
        numbers.answer(new.number, Some(2), now);
        assert_eq!(numbers.number(ids[0]), Some(2));

        // A dropped count gets no answer; the next one goes at once.
        numbers.catalog_changed();
        let dropped = send(&mut numbers, now + INTERVAL);
        numbers.dropped();
        numbers.close();
        assert_eq!(numbers.number(ids[0]), None);
        assert_eq!(next(&mut numbers, now, INTERVAL), NextCount::Nothing);
        set(&mut numbers, &ids);
        assert!(send(&mut numbers, now).number > dropped.number);
    }

    #[test]
    fn other_profiles_or_exports_take_the_numbers_away_and_equal_ones_do_not() {
        let now = Instant::now();
        let (mut numbers, [a]) = numbers();
        let editor = program("Editor", Some("{base}_DxO.jpg"));
        assert!(numbers.set_settings(std::slice::from_ref(&editor), false));
        count(&mut numbers, now, 1, 5);
        // A program without a profile and another path of the editor's change no number.
        let moved = ExternalProgram {
            path: PathBuf::from("other.exe"),
            ..editor.clone()
        };
        assert!(!numbers.set_settings(&[program("Viewer", None), moved], false));
        assert_eq!(numbers.number(a), Some(5));
        assert_eq!(
            next(&mut numbers, now + INTERVAL, INTERVAL),
            NextCount::Nothing
        );

        for (programs, show_exports) in [
            (vec![program("Editor", Some("{base}_new.jpg"))], false),
            (vec![program("Other", Some("{base}_new.jpg"))], false),
            (vec![program("Other", Some("{base}_new.jpg"))], true),
            (Vec::new(), true),
        ] {
            numbers.catalog_changed();
            let old = send(&mut numbers, now + INTERVAL);
            assert!(numbers.set_settings(&programs, show_exports));
            assert_eq!(numbers.number(a), None);
            numbers.answer(old.number, Some(99), now);
            assert_eq!(numbers.number(a), None);
            // Without waiting for a round.
            let sent = send(&mut numbers, now);
            assert_eq!(
                (&sent.programs, sent.show_exports),
                (&programs, show_exports)
            );
            numbers.answer(sent.number, Some(6), now);
            assert_eq!(numbers.number(a), Some(6));
        }
    }

    #[test]
    fn a_failed_count_is_tried_again_after_a_growing_pause_and_holds_up_no_other() {
        let mut now = Instant::now();
        let (mut numbers, [a, b]) = numbers();
        count(&mut numbers, now, 1, 5);
        count(&mut numbers, now, 2, 7);
        numbers.catalog_changed();
        now += INTERVAL;
        // A failed recount takes the old number away.
        count(&mut numbers, now, 1, None);
        assert_eq!(numbers.number(a), None);
        count(&mut numbers, now, 2, 8);
        assert_eq!(numbers.number(b), Some(8));

        for pause in [5, 10, 20, 40, 80, 160, 300, 300].map(Duration::from_secs) {
            assert_eq!(next(&mut numbers, now, INTERVAL), NextCount::After(pause));
            // The other collection is counted meanwhile.
            numbers.catalog_changed();
            count(&mut numbers, now + INTERVAL, 2, 9);
            now += pause;
            assert_eq!(
                next(&mut numbers, now - SECOND / 2, INTERVAL),
                NextCount::After(SECOND / 2)
            );
            count(&mut numbers, now, 1, None);
        }
        now += LONGEST_RETRY;
        count(&mut numbers, now, 1, 3);
        assert_eq!(numbers.number(a), Some(3));
        // A good answer ends the pause: the next failure begins with the first one.
        numbers.catalog_changed();
        now += INTERVAL;
        count(&mut numbers, now, 2, 9);
        count(&mut numbers, now, 1, None);
        assert_eq!(
            next(&mut numbers, now, INTERVAL),
            NextCount::After(FIRST_RETRY)
        );
    }

    #[test]
    fn new_settings_try_a_failed_count_at_once() {
        let now = Instant::now();
        let (mut numbers, [a]) = numbers();
        count(&mut numbers, now, 1, None);
        assert!(numbers.set_settings(&[], true));
        count(&mut numbers, now, 1, 4);
        assert_eq!(numbers.number(a), Some(4));
    }

    // ---------- groups ----------

    /// The group with this identity. A collection can have the same number, and is another row.
    fn group(id: u16) -> GroupId {
        GroupId::parse(&id.to_string()).unwrap()
    }

    fn unfold(numbers: &mut CollectionNumbers, groups: impl IntoIterator<Item = u16>) {
        numbers.set_unfolded(&groups.into_iter().map(group).collect());
    }

    /// A list as the file gives it.
    #[derive(Clone, Default)]
    struct List {
        groups: Vec<(u16, Option<u16>)>,
        collections: Vec<(CollectionId, Option<u16>, Option<RuleSet>)>,
    }

    impl List {
        /// Collections in the groups `places`, with the rules `stars(1)`, `stars(2)` and so on.
        fn new<const N: usize>(
            groups: &[(u16, Option<u16>)],
            places: [Option<u16>; N],
        ) -> (Self, [CollectionId; N]) {
            let ids = ids();
            let collections = (1..).zip(ids).zip(places);
            let list = Self {
                groups: groups.to_vec(),
                collections: collections
                    .map(|((rules, id), place)| (id, place, Some(stars(rules))))
                    .collect(),
            };
            (list, ids)
        }

        fn give(&self, numbers: &mut CollectionNumbers) {
            numbers.set_collections(
                self.groups
                    .iter()
                    .map(|&(id, place)| (group(id), place.map(group))),
                self.collections
                    .iter()
                    .map(|(id, place, rules)| (*id, place.map(group), rules.as_ref())),
            );
        }
    }

    /// As `count`, of a group.
    #[track_caller]
    fn count_group(
        numbers: &mut CollectionNumbers,
        now: Instant,
        expected: u16,
        images: impl Into<Option<u64>>,
    ) {
        let sent = send(numbers, now);
        assert_eq!(*sent.sets, [of_group(group(expected))]);
        numbers.answer(sent.number, images.into(), now);
    }

    /// Counts everything that is due; the numbers are 1, 2 and so on, in the order of the counts.
    fn count_all(numbers: &mut CollectionNumbers, now: Instant) {
        for images in 1.. {
            let NextCount::Send(sent) = next(numbers, now, INTERVAL) else {
                break;
            };
            numbers.answer(sent.number, Some(images), now);
        }
    }

    #[test]
    fn collections_go_before_groups_and_a_failed_count_goes_last() {
        let mut now = Instant::now();
        let (list, [a, ..]) = List::new(&[(1, None), (2, Some(1))], [Some(2), Some(1), None]);
        let mut numbers = CollectionNumbers::default();
        list.give(&mut numbers);
        unfold(&mut numbers, [1, 2]);
        for collection in 1..=3 {
            count(&mut numbers, now, collection, 1);
        }
        count_group(&mut numbers, now, 1, 1);
        count_group(&mut numbers, now, 2, 1);
        assert_eq!(
            next(&mut numbers, now + INTERVAL, INTERVAL),
            NextCount::Nothing
        );

        numbers.catalog_changed();
        now += INTERVAL;
        count(&mut numbers, now, 1, None);
        count(&mut numbers, now, 2, 2);
        count(&mut numbers, now, 3, 2);
        count_group(&mut numbers, now, 1, 2);
        // A collection without a number goes before the groups of the round.
        let mut changed = list.clone();
        changed.collections[2].2 = Some(stars(5));
        changed.give(&mut numbers);
        count(&mut numbers, now, 5, 2);
        // The failed one and the next round are due together.
        count_group(&mut numbers, now, 2, 2);
        numbers.catalog_changed();
        now += FIRST_RETRY.max(INTERVAL);
        count(&mut numbers, now, 2, 3);
        count(&mut numbers, now, 5, 3);
        count_group(&mut numbers, now, 1, 3);
        count_group(&mut numbers, now, 2, 3);
        assert_eq!(numbers.number(a), None);
        count(&mut numbers, now, 1, 3);
        assert_eq!(numbers.number(a), Some(3));
        assert_eq!(
            next(&mut numbers, now + INTERVAL, INTERVAL),
            NextCount::Nothing
        );
    }

    #[test]
    fn while_writes_keep_coming_each_round_reaches_the_groups_too() {
        for interval in [INTERVAL, Duration::ZERO] {
            let mut now = Instant::now();
            let (list, ids) = List::new(&[(1, None), (2, Some(1))], [Some(2), None]);
            let mut numbers = CollectionNumbers::default();
            list.give(&mut numbers);
            unfold(&mut numbers, [1, 2]);
            for round in 0..4 {
                let sets = [stars(1), stars(2), of_group(group(1)), of_group(group(2))];
                for expected in sets {
                    numbers.catalog_changed();
                    let NextCount::Send(sent) = next(&mut numbers, now, interval) else {
                        panic!("a count is due in round {round}");
                    };
                    assert_eq!(*sent.sets, [expected], "round {round}");
                    numbers.catalog_changed();
                    now += SECOND;
                    numbers.answer(sent.number, Some(round), now);
                }
                assert_eq!(ids.map(|id| numbers.number(id)), [Some(round); 2]);
                let groups = [1, 2].map(|id| numbers.number(group(id)));
                assert_eq!(groups, [Some(round); 2]);
                if !interval.is_zero() {
                    assert_eq!(
                        next(&mut numbers, now, interval),
                        NextCount::After(interval)
                    );
                }
                now += interval;
            }
        }
    }

    #[test]
    fn a_group_that_fails_holds_up_no_other() {
        let mut now = Instant::now();
        let (list, [a, b]) = List::new(&[(1, None), (2, None)], [Some(1), Some(2)]);
        let mut numbers = CollectionNumbers::default();
        list.give(&mut numbers);
        unfold(&mut numbers, [1, 2]);
        for images in 1..=3 {
            count(&mut numbers, now, 1, images);
            count(&mut numbers, now, 2, images);
            if images == 1 {
                count_group(&mut numbers, now, 1, None);
            }
            count_group(&mut numbers, now, 2, images);
            assert_eq!(numbers.number(group(1)), None);
            assert_eq!(numbers.number(group(2)), Some(images));
            assert_eq!([a, b].map(|id| numbers.number(id)), [Some(images); 2]);
            if images == 2 {
                // Its own time comes in the pause between the rounds: a longer one follows.
                now += SECOND;
                count_group(&mut numbers, now, 1, None);
                assert_eq!(
                    next(&mut numbers, now, INTERVAL),
                    NextCount::After(FIRST_RETRY * 2)
                );
            }
            numbers.catalog_changed();
            now += INTERVAL;
        }
    }

    #[test]
    fn what_is_folded_in_the_middle_of_a_round_is_left_and_counted_when_unfolded() {
        let mut now = Instant::now();
        // The group 2 is unfolded all the time and lies in the group 1.
        let (list, [a, b, top]) = List::new(&[(1, None), (2, Some(1))], [Some(1), Some(2), None]);
        let mut numbers = CollectionNumbers::default();
        list.give(&mut numbers);
        unfold(&mut numbers, [1, 2]);
        count_all(&mut numbers, now);
        let shown = |numbers: &CollectionNumbers| {
            let collections = [a, b, top].map(|id| numbers.number(id));
            let groups = [1, 2].map(|id| numbers.number(group(id)));
            (collections, groups)
        };
        let some = |numbers: [u64; 3], groups: [u64; 2]| (numbers.map(Some), groups.map(Some));
        assert_eq!(shown(&numbers), some([1, 2, 3], [4, 5]));

        numbers.catalog_changed();
        now += INTERVAL;
        let sent = send(&mut numbers, now);
        assert_eq!(*sent.sets, [stars(1)]);
        unfold(&mut numbers, [2]);
        // The one on its way is let finish.
        numbers.answer(sent.number, Some(11), now);
        // The round goes on without the others, and so does each one after it.
        for images in [13, 23, 33] {
            count(&mut numbers, now, 3, images);
            count_group(&mut numbers, now, 1, images + 1);
            assert_eq!(
                shown(&numbers),
                some([11, 2, images], [images + 1, 5]),
                "the numbers are kept"
            );
            assert_eq!(next(&mut numbers, now, INTERVAL), NextCount::Nothing);
            numbers.catalog_changed();
            assert_eq!(
                next(&mut numbers, now, INTERVAL),
                NextCount::After(INTERVAL)
            );
            now += INTERVAL;
        }
        count(&mut numbers, now, 3, 43);
        count_group(&mut numbers, now, 1, 44);
        // Unfolded: the old numbers until the new come, at once.
        unfold(&mut numbers, [1, 2]);
        assert_eq!(shown(&numbers), some([11, 2, 43], [44, 5]));
        count(&mut numbers, now, 2, 52);
        count(&mut numbers, now, 1, 51);
        count_group(&mut numbers, now, 2, 55);
        assert_eq!(shown(&numbers), some([51, 52, 43], [44, 55]));
        assert_eq!(next(&mut numbers, now, INTERVAL), NextCount::Nothing);
    }

    #[test]
    fn a_folded_one_that_was_never_counted_or_failed_asks_for_no_frame() {
        let now = Instant::now();
        let (list, _) = List::new(&[(1, None), (2, Some(1))], [Some(1), Some(2)]);
        let mut numbers = CollectionNumbers::default();
        list.give(&mut numbers);
        count_group(&mut numbers, now, 1, 1);
        // Never counted. An unfolded group in a folded one is not drawn either.
        for unfolded in [vec![], vec![2]] {
            unfold(&mut numbers, unfolded);
            assert_eq!(next(&mut numbers, now, INTERVAL), NextCount::Nothing);
        }
        unfold(&mut numbers, [1, 2]);
        count(&mut numbers, now, 1, None);
        count(&mut numbers, now, 2, 1);
        count_group(&mut numbers, now, 2, None);
        assert_eq!(
            next(&mut numbers, now, INTERVAL),
            NextCount::After(FIRST_RETRY)
        );
        unfold(&mut numbers, [2]);
        for later in [now, now + LONGEST_RETRY] {
            assert_eq!(next(&mut numbers, later, INTERVAL), NextCount::Nothing);
        }
        // The list read or saved again leaves them folded.
        list.give(&mut numbers);
        assert_eq!(
            next(&mut numbers, now + LONGEST_RETRY, INTERVAL),
            NextCount::Nothing
        );
        unfold(&mut numbers, [1, 2]);
        count(&mut numbers, now + FIRST_RETRY, 1, 1);
        count_group(&mut numbers, now + FIRST_RETRY, 2, 1);
    }

    /// The groups 1, 2, 3 and 4 lie in each other, 5 beside them. `a` lies in the group 1, `b`
    /// in 4 and `c` in 5.
    fn deep() -> (List, [CollectionId; 3]) {
        let groups = [
            (1, None),
            (2, Some(1)),
            (3, Some(2)),
            (4, Some(3)),
            (5, None),
        ];
        List::new(&groups, [Some(1), Some(4), Some(5)])
    }

    #[test]
    fn other_contents_take_the_number_from_the_group_and_all_above_it_at_once() {
        type Change = fn(&mut List, usize, u16);
        // Each changes the collection `index`, or the group at `place`.
        let changes: [(&str, Change); 5] = [
            ("made", |list, _, place| {
                let [_, _, _, new] = ids();
                list.collections.push((new, Some(place), Some(stars(5))));
            }),
            ("removed", |list, index, _| {
                list.collections.remove(index);
            }),
            ("other rules", |list, index, _| {
                list.collections[index].2 = Some(stars(5));
            }),
            ("cannot be opened", |list, index, _| {
                list.collections[index].2 = None;
            }),
            ("moved out", |list, index, _| {
                list.collections[index].1 = None;
            }),
        ];
        let now = Instant::now();
        for folded in [false, true] {
            // In the group 1, and three levels down.
            for (index, place, changed) in [(0, 1, 1..=1), (1, 4, 1..=4)] {
                for (what, change) in changes {
                    let label = format!("{what} in {place}, folded: {folded}");
                    let (mut list, _) = deep();
                    let mut numbers = CollectionNumbers::default();
                    list.give(&mut numbers);
                    unfold(&mut numbers, 1..=5);
                    count_all(&mut numbers, now);
                    let old: Vec<_> = (1..=5).map(|id| numbers.number(group(id))).collect();
                    assert_eq!(old, [4, 5, 6, 7, 8].map(Some), "{label}");
                    if folded {
                        unfold(&mut numbers, []);
                    }
                    change(&mut list, index, place);
                    list.give(&mut numbers);
                    for (id, old) in (1..=5).zip(old) {
                        // Without `b` nothing is left in the groups 2 to 4.
                        let emptied =
                            place == 4 && id > 1 && matches!(what, "removed" | "moved out");
                        let kept = if !changed.contains(&id) {
                            old
                        } else {
                            emptied.then_some(0)
                        };
                        assert_eq!(numbers.number(group(id)), kept, "{label}: group {id}");
                    }
                    unfold(&mut numbers, 1..=5);
                    count_all(&mut numbers, now);
                    for id in 1..=5 {
                        let known = !(what == "cannot be opened" && changed.contains(&id));
                        let number = numbers.number(group(id));
                        assert_eq!(number.is_some(), known, "{label}: group {id}");
                    }
                }
            }
        }
    }

    #[test]
    fn an_answer_to_a_groups_old_contents_is_thrown_away() {
        let now = Instant::now();
        // The count of the group 1 is on its way when `b`, three levels down, changes.
        for closed in [false, true] {
            let (mut list, _) = deep();
            let mut numbers = CollectionNumbers::default();
            list.give(&mut numbers);
            let old = send(&mut numbers, now);
            assert_eq!(*old.sets, [of_group(group(1))]);
            let rules = list.collections[1].2.take();
            if !closed {
                list.collections[1].2 = Some(stars(5));
            }
            list.give(&mut numbers);
            // Back again: what was sent is refused all the same.
            list.collections[1].2 = rules;
            list.give(&mut numbers);
            assert_eq!(numbers.answer(old.number, Some(99), now), None);
            assert_eq!(numbers.number(group(1)), None);
            let new = send(&mut numbers, now);
            assert_eq!(*new.sets, [of_group(group(1))]);
            assert_eq!(
                numbers.answer(new.number, Some(2), now),
                Some(group(1).into())
            );
            assert_eq!(numbers.number(group(1)), Some(2));
        }
    }

    #[test]
    fn a_move_within_a_group_keeps_its_number_and_those_above_it() {
        let now = Instant::now();
        let (mut list, _) = deep();
        let mut numbers = CollectionNumbers::default();
        list.give(&mut numbers);
        unfold(&mut numbers, 1..=5);
        count_all(&mut numbers, now);
        // `b` from the group 4 to 3, and the order of the list the other way round.
        numbers.catalog_changed();
        for collection in 1..=3 {
            count(
                &mut numbers,
                now + INTERVAL,
                collection,
                u64::from(collection),
            );
        }
        let sent = send(&mut numbers, now + INTERVAL);
        list.collections[1].1 = Some(3);
        list.collections.reverse();
        list.groups.reverse();
        list.give(&mut numbers);
        let groups =
            |numbers: &CollectionNumbers| [1, 2, 3, 4, 5].map(|id| numbers.number(group(id)));
        // The group 4 holds nothing now.
        assert_eq!(groups(&numbers), [4, 5, 6, 0, 8].map(Some));
        numbers.answer(sent.number, Some(14), now);
        assert_eq!(groups(&numbers), [14, 5, 6, 0, 8].map(Some));
        // The group 3 into the group 1, and then out of it.
        for (place, above) in [(Some(1), Some(14)), (None, None)] {
            for entry in &mut list.groups {
                if entry.0 == 3 {
                    entry.1 = place;
                }
            }
            list.give(&mut numbers);
            assert_eq!(
                groups(&numbers),
                [above, Some(0), Some(6), Some(0), Some(8)]
            );
        }
    }

    #[test]
    fn an_empty_group_has_0_and_one_with_a_closed_collection_none_and_neither_is_counted() {
        let now = Instant::now();
        // The group 3 is empty and 2 holds it alone; 4 holds a closed collection beside an open
        // one, and lies in 5.
        let groups = [
            (1, None),
            (2, Some(1)),
            (3, Some(2)),
            (5, None),
            (4, Some(5)),
        ];
        let (mut list, [closed, open]) = List::new(&groups, [Some(4), Some(4)]);
        list.collections[0].2 = None;
        let mut numbers = CollectionNumbers::default();
        list.give(&mut numbers);
        unfold(&mut numbers, 1..=5);
        count(&mut numbers, now, 2, 7);
        assert_eq!(next(&mut numbers, now, INTERVAL), NextCount::Nothing);
        numbers.set_settings(&[], true);
        count(&mut numbers, now, 2, 8);
        numbers.catalog_changed();
        count(&mut numbers, now + INTERVAL, 2, 9);
        assert_eq!(next(&mut numbers, now, INTERVAL), NextCount::Nothing);
        let known = [1, 2, 3, 4, 5].map(|id| numbers.number(group(id)));
        assert_eq!(known, [Some(0), Some(0), Some(0), None, None]);
        assert_eq!(numbers.number(closed), None);
        assert_eq!(numbers.number(open), Some(9));
        numbers.close();
        assert_eq!(numbers.number(group(1)), None);
    }

    #[test]
    fn other_settings_take_the_numbers_of_folded_rows_away_too() {
        let now = Instant::now();
        let (list, ids) = deep();
        let mut numbers = CollectionNumbers::default();
        list.give(&mut numbers);
        unfold(&mut numbers, 1..=5);
        count_all(&mut numbers, now);
        numbers.catalog_changed();
        unfold(&mut numbers, []);
        let old = send(&mut numbers, now + INTERVAL);
        assert!(numbers.set_settings(&[], true));
        numbers.answer(old.number, Some(99), now);
        assert_eq!(ids.map(|id| numbers.number(id)), [None; 3]);
        assert_eq!(
            [1, 2, 3, 4, 5].map(|id| numbers.number(group(id))),
            [None; 5]
        );
        unfold(&mut numbers, 1..=5);
        let sent = send(&mut numbers, now);
        assert!(sent.show_exports);
    }

    #[test]
    fn only_the_group_that_is_sent_is_gathered() {
        let now = Instant::now();
        let (list, _) = List::new(&[(1, None), (2, Some(1))], [Some(2)]);
        let mut numbers = CollectionNumbers::default();
        list.give(&mut numbers);
        unfold(&mut numbers, [1, 2]);
        let mut gathered = Vec::new();
        for _ in 0..4 {
            let next = numbers.next(now, INTERVAL, |id| {
                gathered.push(id);
                // As a group that is not in the list any more.
                (id != group(2)).then(|| [stars(1), stars(3)].into())
            });
            if let NextCount::Send(sent) = next {
                if !gathered.is_empty() {
                    assert_eq!(*sent.sets, [stars(1), stars(3)]);
                }
                numbers.answer(sent.number, Some(4), now);
            } else {
                assert_eq!(next, NextCount::After(FIRST_RETRY));
            }
        }
        assert_eq!(gathered, [group(1), group(2)]);
        assert_eq!(numbers.number(group(1)), Some(4));
        assert_eq!(numbers.number(group(2)), None);
        assert!(!numbers.count_unanswered());
    }
}
