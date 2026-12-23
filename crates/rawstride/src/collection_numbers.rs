//! The numbers of the smart collections (ADR 0030 §5.10, K-Q186, K-Q213, K-Q216): which one is
//! known and which collection is counted next. The shell sends the counts and draws the numbers;
//! the time is given to each call, so nothing here waits or reads a clock.

use std::time::{Duration, Instant};

use rawstride_core::smart_collection::RuleSet;

use crate::settings::ExternalProgram;
use crate::smart_collections::CollectionId;

/// The pause before a failed count is tried again; it doubles with each failure in a row.
const FIRST_RETRY: Duration = Duration::from_secs(5);
/// The longest pause before a failed count is tried again.
const LONGEST_RETRY: Duration = Duration::from_secs(300);

/// A count for the catalog's worker.
#[derive(Clone, Debug, PartialEq)]
pub struct CollectionCount {
    /// Never used again in this run of the program.
    pub number: u64,
    pub rules: RuleSet,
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

#[derive(Debug)]
struct Entry {
    id: CollectionId,
    rules: RuleSet,
    /// The number shown.
    number: Option<u64>,
    /// `CollectionNumbers::writes` when the count of `number` was sent; `None` when the collection
    /// has not been counted with its rules, the settings and the opening of now.
    counted: Option<u64>,
    /// The number of its last count, 0 before the first.
    last_count: u64,
    failures: u32,
    /// When its failed count is tried again.
    retry_at: Option<Instant>,
}

impl Entry {
    fn new(id: CollectionId, rules: RuleSet) -> Self {
        Self {
            id,
            rules,
            number: None,
            counted: None,
            last_count: 0,
            failures: 0,
            retry_at: None,
        }
    }

    /// Its number is not known any more.
    fn forget(&mut self) {
        self.number = None;
        self.counted = None;
        self.failures = 0;
        self.retry_at = None;
    }

    /// Whether its number is shown and a catalog write has come since it was counted.
    fn overtaken(&self, writes: u64) -> bool {
        self.counted.is_some_and(|counted| counted != writes)
    }
}

/// The count sent and not answered.
#[derive(Debug)]
struct Sent {
    number: u64,
    id: CollectionId,
    writes: u64,
    /// Not for older rules, other settings or another opening of the catalog.
    wanted: bool,
}

/// The collections of this opening of the catalog and their numbers.
///
/// After catalog writes the collections are counted again in rounds: a round takes each overtaken
/// collection once, without a pause between them, and the next round begins no sooner than the
/// interval after the last number came. A collection without a number waits for no round.
#[derive(Debug, Default)]
pub struct CollectionNumbers {
    entries: Vec<Entry>,
    /// The programs with an active profile.
    programs: Vec<ExternalProgram>,
    show_exports: bool,
    /// Raised by each catalog write that can change a number.
    writes: u64,
    /// The number of the last count sent; never set back.
    last_count: u64,
    /// `last_count` when the round began: a collection last counted after it has had its turn.
    round: u64,
    /// When the last number came.
    number_came: Option<Instant>,
    sent: Option<Sent>,
}

impl CollectionNumbers {
    /// The collections that can be opened, as read. One with the same rules as before keeps its
    /// number, whatever its name.
    pub fn set_collections<'a>(
        &mut self,
        collections: impl IntoIterator<Item = (CollectionId, &'a RuleSet)>,
    ) {
        let mut before = std::mem::take(&mut self.entries);
        for (id, rules) in collections {
            let kept = before
                .iter()
                .position(|entry| entry.id == id && entry.rules == *rules)
                .map(|index| before.swap_remove(index));
            self.entries
                .push(kept.unwrap_or_else(|| Entry::new(id, rules.clone())));
        }
        // What is left in `before` is gone or has other rules now.
        if let Some(sent) = &mut self.sent
            && before.iter().any(|entry| entry.id == sent.id)
        {
            sent.wanted = false;
        }
    }

    /// The window lets go of the catalog: no number of this opening is shown again. A count sent
    /// is still waited for (`answer`), unless it was dropped (`dropped`).
    pub fn close(&mut self) {
        self.entries.clear();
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
            entry.forget();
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

    pub fn number(&self, id: CollectionId) -> Option<u64> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .and_then(|entry| entry.number)
    }

    /// Whether a count is sent and not answered. While it runs, the worker has the file open.
    pub fn count_unanswered(&self) -> bool {
        self.sent.is_some()
    }

    /// What to count at `now`, with `interval` between two rounds. Of those due, the collection
    /// counted longest ago goes first, so each is reached before any is counted a second time.
    pub fn next(&mut self, now: Instant, interval: Duration) -> NextCount {
        if self.sent.is_some() {
            return NextCount::Nothing;
        }
        let until = |time: Instant| time.saturating_duration_since(now);
        let writes = self.writes;
        // A failed count has a time of its own and holds up no round.
        let mut round_wait = None;
        let mut overtaken = self
            .entries
            .iter()
            .filter(|entry| entry.overtaken(writes))
            .peekable();
        if overtaken.peek().is_some() && overtaken.all(|entry| entry.last_count > self.round) {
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
        let wait = |entry: &Entry| match (entry.retry_at, entry.counted) {
            (Some(retry), _) => Some(until(retry)),
            (None, None) => Some(Duration::ZERO),
            (None, Some(_)) if !entry.overtaken(writes) => None,
            (None, Some(_)) if entry.last_count <= round => Some(Duration::ZERO),
            (None, Some(_)) => round_wait,
        };
        let due = self
            .entries
            .iter_mut()
            .filter(|entry| wait(entry) == Some(Duration::ZERO))
            .min_by_key(|entry| entry.last_count);
        let Some(entry) = due else {
            return self
                .entries
                .iter()
                .filter_map(wait)
                .min()
                .map_or(NextCount::Nothing, NextCount::After);
        };
        self.last_count += 1;
        entry.last_count = self.last_count;
        self.sent = Some(Sent {
            number: self.last_count,
            id: entry.id,
            writes,
            wanted: true,
        });
        NextCount::Send(CollectionCount {
            number: self.last_count,
            rules: entry.rules.clone(),
            programs: self.programs.clone(),
            show_exports: self.show_exports,
        })
    }

    /// The answer to count `number` came at `now`, `None` for a failed one. One overtaken by a
    /// catalog write alone is shown, and its collection is counted again.
    pub fn answer(&mut self, number: u64, images: Option<u64>, now: Instant) {
        let Some(sent) = self.sent.take_if(|sent| sent.number == number) else {
            return;
        };
        let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| sent.wanted && entry.id == sent.id)
        else {
            return;
        };
        entry.number = images;
        if images.is_some() {
            entry.counted = Some(sent.writes);
            entry.failures = 0;
            entry.retry_at = None;
            self.number_came = Some(now);
        } else {
            entry.counted = None;
            let pause = 2_u32
                .checked_pow(entry.failures)
                .and_then(|times| FIRST_RETRY.checked_mul(times))
                .map_or(LONGEST_RETRY, |pause| pause.min(LONGEST_RETRY));
            entry.failures = entry.failures.saturating_add(1);
            entry.retry_at = now.checked_add(pause);
        }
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
        numbers.set_collections(ids.iter().copied().zip(&rules));
    }

    #[track_caller]
    fn send(numbers: &mut CollectionNumbers, now: Instant) -> CollectionCount {
        match numbers.next(now, INTERVAL) {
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
        assert_eq!(sent.rules, stars(expected));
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
        assert_eq!(first.rules, stars(1));
        assert!(numbers.count_unanswered());
        // Not sent twice, and nothing else while it is not answered.
        assert_eq!(numbers.next(now + INTERVAL, INTERVAL), NextCount::Nothing);
        numbers.answer(first.number, Some(0), now);
        assert!(!numbers.count_unanswered());
        count(&mut numbers, now, 2, 7);
        assert_eq!((numbers.number(a), numbers.number(b)), (Some(0), Some(7)));
        assert_eq!(numbers.next(now + INTERVAL, INTERVAL), NextCount::Nothing);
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
                assert_eq!(sent.rules, stars(collection), "round {round}");
                numbers.catalog_changed();
                now += SECOND;
                numbers.answer(sent.number, Some(round), now);
            }
            assert_eq!(ids.map(|id| numbers.number(id)), [Some(round); 3]);
            assert_eq!(numbers.next(now, INTERVAL), NextCount::After(INTERVAL));
            now += SECOND;
            numbers.catalog_changed();
            assert_eq!(
                numbers.next(now, INTERVAL),
                NextCount::After(INTERVAL - SECOND)
            );
            now += INTERVAL - SECOND;
        }
        // The writes have ended: one more round, and no other.
        for collection in 1..=3 {
            count(&mut numbers, now, collection, 9);
        }
        assert_eq!(numbers.next(now + INTERVAL, INTERVAL), NextCount::Nothing);
    }

    #[test]
    fn without_an_interval_no_collection_is_counted_twice_before_the_others() {
        let now = Instant::now();
        let (mut numbers, _) = numbers::<3>();
        for collection in [1, 2, 3, 1, 2, 3, 1] {
            numbers.catalog_changed();
            let NextCount::Send(sent) = numbers.next(now, Duration::ZERO) else {
                panic!("a count is due");
            };
            assert_eq!(sent.rules, stars(collection));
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
        assert_eq!(numbers.next(later, INTERVAL), NextCount::After(INTERVAL));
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
        numbers.set_collections([(a, &stars(4)), (b, &stars(2))]);
        assert_eq!(numbers.number(a), None);
        numbers.answer(sent.number, Some(8), now);
        assert_eq!(numbers.number(b), Some(8));
        // An answer to older rules is thrown away, and the next count goes.
        let old = send(&mut numbers, now);
        assert_eq!(old.rules, stars(4));
        numbers.set_collections([(b, &stars(2)), (a, &stars(3))]);
        assert_eq!(numbers.next(now, INTERVAL), NextCount::Nothing);
        numbers.answer(old.number, Some(99), now);
        assert_eq!((numbers.number(a), numbers.number(b)), (None, Some(8)));
        count(&mut numbers, now, 3, 1);
        assert_eq!(numbers.number(a), Some(1));
        // The answer to a collection that is gone.
        numbers.catalog_changed();
        let gone = send(&mut numbers, now + INTERVAL);
        assert_eq!(gone.rules, stars(2));
        numbers.set_collections([(a, &stars(3))]);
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
        assert_eq!(numbers.next(now, INTERVAL), NextCount::Nothing);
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
        assert_eq!(numbers.next(now, INTERVAL), NextCount::Nothing);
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
        assert_eq!(numbers.next(now + INTERVAL, INTERVAL), NextCount::Nothing);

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
            assert_eq!(numbers.next(now, INTERVAL), NextCount::After(pause));
            // The other collection is counted meanwhile.
            numbers.catalog_changed();
            count(&mut numbers, now + INTERVAL, 2, 9);
            now += pause;
            assert_eq!(
                numbers.next(now - SECOND / 2, INTERVAL),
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
        assert_eq!(numbers.next(now, INTERVAL), NextCount::After(FIRST_RETRY));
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
}
