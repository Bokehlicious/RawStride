//! The summary of a run that wrote the positions matched to a GPX track (ADR 0028 L7, T688): its
//! lines, from what happened to each image, the tab it belongs to, and which of the tab's images
//! Mark Written Images marks (T689). No egui: `main.rs` draws it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rawstride::{
    FileList as _, MatchGpxSummaryLine as Line, Tab, TabChange, Tabs, followed_path,
    match_gpx_summary_line, same_folder_lexically, same_path_key,
};
use rawstride_map::MapView;

use crate::metadata::{
    FileAfterFailure, MatchedOutcome, StatusLine, matched_failure_text, matched_left_count,
    version_kept_text,
};
use crate::resolve_path;

/// How many failed images are named. Tasks' error list keeps as many lines.
const NAMED_FAILURES: usize = 200;

/// After a summary was closed, a click so many seconds later can still be the second one of a
/// double click. Windows lets the user set at most 0.9 seconds between the two.
const DOUBLE_CLICK: f64 = 1.0;

/// The tab a run was started in, known also when it has another place or is in the library mode
/// not shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MatchedTab {
    pub folder: Option<PathBuf>,
    pub catalog_id: Option<u64>,
}

impl MatchedTab {
    pub fn of(tab: &Tab) -> Self {
        Self {
            folder: tab.folder.clone(),
            catalog_id: tab.catalog.as_ref().map(|search| search.id),
        }
    }

    /// Without disk access: it is asked many times a frame.
    fn is(&self, tab: &Tab) -> bool {
        let catalog_id = tab.catalog.as_ref().map(|search| search.id);
        if self.catalog_id.is_some() || catalog_id.is_some() {
            return self.catalog_id == catalog_id;
        }
        self.folder
            .as_deref()
            .zip(tab.folder.as_deref())
            .is_some_and(|(own, open)| same_folder_lexically(own, open))
    }

    /// The folder `old` became `new`: the tab, known by its folder, follows.
    pub fn folder_moved(&mut self, old: &Path, new: &Path) {
        if let Some(folder) = &mut self.folder
            && let Some(followed) = followed_path(folder, old, new)
        {
            *folder = followed;
        }
    }
}

/// The written images as the tab shows them, found for one state of the tab.
struct WrittenInTab {
    change: TabChange,
    /// Their file indexes, in display order.
    shown: Vec<usize>,
    not_shown: usize,
    /// How many of `shown` the map's filmstrip hides, for one state of that filmstrip.
    not_in_strip: Option<(StripState, usize)>,
}

/// What decides which of the shown images the map's filmstrip holds, besides `TabChange`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct StripState {
    /// The two boxes under it.
    only_without: bool,
    only_in_area: bool,
    area: Option<MapView>,
    /// It is drawn: the tab shows the map, and the window is high enough.
    drawn: bool,
}

/// The summaries the user has not closed (L7-Q56), the oldest first. At most one is drawn, and
/// only that one has its `ok_button`. None is closed unseen, since its button cannot be had back.
#[derive(Default)]
pub(crate) struct MatchedSummaries {
    list: Vec<MatchedSummary>,
    last_number: u64,
    /// The frame and the time a summary was closed last, this one's or the capture time's.
    closed: Option<(u64, f64)>,
}

impl MatchedSummaries {
    pub fn add(&mut self, summary: MatchedSummary) {
        self.last_number += 1;
        self.list.push(MatchedSummary {
            number: self.last_number,
            ..summary
        });
    }

    pub fn get(&self, index: usize) -> Option<&MatchedSummary> {
        self.list.get(index)
    }

    /// The one to show, when no other window is in its way: the one that is drawn, or else the
    /// oldest, of those that do not wait for their tab (L7-Q49).
    pub fn to_show(&self, tabs: &Tabs) -> Option<usize> {
        let mut can_be_shown = self
            .list
            .iter()
            .enumerate()
            .filter(|(_, summary)| !summary.waits_for_tab(tabs));
        let first = can_be_shown.next()?;
        let drawn = |(_, summary): &(usize, &MatchedSummary)| summary.ok_button.is_some();
        let shown = if drawn(&first) {
            first
        } else {
            can_be_shown.find(drawn).unwrap_or(first)
        };
        Some(shown.0)
    }

    /// Only the one at `drawn` is drawn in this frame.
    pub fn hide_all_but(&mut self, drawn: Option<usize>) {
        for (index, summary) in self.list.iter_mut().enumerate() {
            if Some(index) != drawn {
                summary.ok_button = None;
                summary.mark_button = None;
                summary.seen = false;
                summary.forget_tab();
            }
        }
    }

    /// Takes one out to draw it; `put_back` follows unless it was closed.
    pub fn take(&mut self, index: usize) -> Option<MatchedSummary> {
        (index < self.list.len()).then(|| self.list.remove(index))
    }

    /// Puts back the one `take` took from `index`.
    pub fn put_back(&mut self, index: usize, summary: MatchedSummary) {
        self.list.insert(index.min(self.list.len()), summary);
    }

    /// A summary was closed in the frame with this number, at this time in seconds.
    pub fn closed(&mut self, frame: u64, time: f64) {
        self.closed = Some((frame, time));
    }

    pub fn closed_in(&self, frame: u64) -> bool {
        self.closed.is_some_and(|(closed, _)| closed == frame)
    }

    /// Whether a key in this frame, in which no summary has been drawn yet, may have been meant for
    /// the one closed in it or in the frame before.
    pub fn key_was_for_the_closed(&self, frame: u64) -> bool {
        self.closed_in(frame)
            || frame
                .checked_sub(1)
                .is_some_and(|last| self.closed_in(last))
    }

    pub fn click_was_for_the_closed(&self, time: f64) -> bool {
        self.closed
            .is_some_and(|(_, closed)| time - closed < DOUBLE_CLICK)
    }

    pub fn folder_moved(&mut self, old: &Path, new: &Path) {
        for summary in &mut self.list {
            summary.folder_moved(old, new);
        }
    }
}

pub(crate) struct MatchedSummary {
    /// Tells its window and what is in it from the others'; given by `MatchedSummaries::add`.
    number: u64,
    /// Every image of the run, in its order.
    outcomes: Vec<(PathBuf, MatchedOutcome)>,
    pub tab: Option<MatchedTab>,
    /// The button OK, from the frame the window is first drawn in and as long as it is shown.
    pub ok_button: Option<egui::Id>,
    /// The button Mark Written Images, there when an image was written.
    pub mark_button: Option<egui::Id>,
    /// The user has seen it, so it can be closed: egui draws a new window's first frame invisible,
    /// to find its size.
    pub seen: bool,
    /// Kept while the tab is unchanged; `None` while its list is not known, or the tab is gone.
    in_tab: Option<WrittenInTab>,
}

impl MatchedSummary {
    pub fn new(outcomes: Vec<(PathBuf, MatchedOutcome)>, tab: Option<MatchedTab>) -> Self {
        Self {
            number: 0,
            outcomes,
            tab,
            ok_button: None,
            mark_button: None,
            seen: false,
            in_tab: None,
        }
    }

    pub fn number(&self) -> u64 {
        self.number
    }

    pub fn any_written(&self) -> bool {
        self.written().next().is_some()
    }

    fn written(&self) -> impl Iterator<Item = &Path> {
        self.outcomes.iter().filter_map(|(path, outcome)| {
            matches!(outcome, MatchedOutcome::Written { .. }).then_some(path.as_path())
        })
    }

    /// The active tab when it is the run's own. `None` while the window is shown: it is gone.
    pub fn own_active_tab<'a>(&self, tabs: &'a Tabs) -> Option<&'a Tab> {
        let own = self.tab.as_ref()?;
        tabs.active().filter(|tab| own.is(tab))
    }

    /// Nothing is said of the tab's images, and none can be marked.
    pub fn forget_tab(&mut self) {
        self.in_tab = None;
    }

    /// Finds the written images in the run's own `tab`, whose list is known, when it has changed.
    pub fn follow_tab(&mut self, tab: &Tab, cwd: Option<&Path>) {
        let change = tab.change_value();
        if self.in_tab.as_ref().is_some_and(|own| own.change == change) {
            return;
        }
        let (shown, not_shown) = written_in(tab, self.written(), cwd);
        self.in_tab = Some(WrittenInTab {
            change,
            shown,
            not_shown,
            not_in_strip: None,
        });
    }

    /// Counts the images to be marked that the map's filmstrip does not hold, with `hidden`, when
    /// the filmstrip has changed since. After `follow_tab`.
    pub fn follow_strip(&mut self, tab: &Tab, drawn: bool, hidden: impl FnOnce(&[usize]) -> usize) {
        let Some(own) = &mut self.in_tab else {
            return;
        };
        let state = StripState {
            only_without: tab.map.only_without,
            only_in_area: tab.map.only_in_area,
            area: tab.map.area,
            drawn,
        };
        if own.not_in_strip.is_none_or(|(known, _)| known != state) {
            own.not_in_strip = Some((state, hidden(&own.shown)));
        }
    }

    /// The file indexes Mark Written Images marks, in display order.
    pub fn to_mark(&self) -> &[usize] {
        self.in_tab.as_ref().map_or(&[], |own| &own.shown)
    }

    /// The folder `old` became `new`: the tab, known by its folder, and the run's images follow.
    pub fn folder_moved(&mut self, old: &Path, new: &Path) {
        if let Some(tab) = &mut self.tab {
            tab.folder_moved(old, new);
        }
        for (path, _) in &mut self.outcomes {
            if let Some(followed) = followed_path(path, old, new) {
                *path = followed;
            }
        }
        self.in_tab = None;
    }

    /// Whether the run's tab exists, in either library mode, and is not the active one (L7-Q49).
    pub fn waits_for_tab(&self, tabs: &Tabs) -> bool {
        let Some(own) = &self.tab else {
            return false;
        };
        !tabs.active().is_some_and(|tab| own.is(tab)) && tabs.tabs_all().any(|tab| own.is(tab))
    }

    /// The lines in their order. The numbers of what happened to the images, without the lines
    /// that begin "{n} of them", add up to the run's images.
    pub fn lines(&self) -> Vec<StatusLine> {
        let (mut got, mut kept, mut changed, mut not_reached) = (0, 0, 0, 0);
        let (mut failed, mut may_have) = (0_usize, 0);
        let mut named = Vec::new();
        let mut versions = Vec::new();
        let mut notes = Vec::new();
        for (path, outcome) in &self.outcomes {
            match outcome {
                MatchedOutcome::Written { kept, note, .. } => {
                    got += 1;
                    notes.extend(note.unsaved.iter().chain(&note.other).cloned());
                    // Each is named: nothing else in the window tells of the file.
                    versions.extend(kept.as_ref().map(|kept| version_kept_text(path, kept)));
                }
                MatchedOutcome::PositionLeft { kept, note, .. } => {
                    failed += 1;
                    if named.len() < NAMED_FAILURES {
                        named.extend(note.unsaved.iter().cloned());
                    }
                    versions.extend(kept.as_ref().map(|kept| version_kept_text(path, kept)));
                    notes.extend(note.other.iter().cloned());
                }
                MatchedOutcome::LeftAsItWas => kept += 1,
                MatchedOutcome::ChangedInWindow => changed += 1,
                MatchedOutcome::NotReached => not_reached += 1,
                MatchedOutcome::Failed { error, file } => {
                    failed += 1;
                    if named.len() < NAMED_FAILURES {
                        named.push(matched_failure_text(path, error, *file));
                    }
                    may_have += match file {
                        FileAfterFailure::Replaced | FileAfterFailure::NotKnown => 1,
                        FileAfterFailure::Unchanged | FileAfterFailure::AtBackup => 0,
                    };
                }
            }
        }
        let more = failed.saturating_sub(named.len());
        let line = |error: bool| move |text: String| StatusLine { text, error };
        let in_tab = self.in_tab.as_ref();
        let not_in_strip = in_tab.and_then(|own| own.not_in_strip);
        [
            (Line::GotPosition, got),
            (Line::NotShown, in_tab.map_or(0, |own| own.not_shown)),
            (Line::NotInStrip, not_in_strip.map_or(0, |(_, count)| count)),
            (Line::KeptPosition, kept),
            (Line::ChangedInWindow, changed),
            (Line::NotReached, not_reached),
        ]
        .into_iter()
        .filter_map(|(kind, count)| match_gpx_summary_line(kind, count))
        .map(line(false))
        .chain(
            match_gpx_summary_line(Line::Failed, failed)
                .into_iter()
                .chain(named)
                .chain(match_gpx_summary_line(Line::MoreFailed, more))
                .map(line(true)),
        )
        .chain(
            match_gpx_summary_line(Line::MayHavePosition, may_have)
                .into_iter()
                .chain(versions)
                .chain(notes)
                .map(line(false)),
        )
        .chain(
            matched_left_count(&self.outcomes)
                .into_iter()
                .map(line(true)),
        )
        .collect()
    }
}

/// The images of `tab` that are shown and are one of `written`, as file indexes in display order,
/// and how many of `written` are not among them. By resolved path without regard to letter case,
/// in one pass over the shown images; those on a disk that is not connected are left out.
fn written_in<'a>(
    tab: &Tab,
    written: impl Iterator<Item = &'a Path>,
    cwd: Option<&Path>,
) -> (Vec<usize>, usize) {
    let key = |path: &Path| match cwd {
        Some(cwd) => same_path_key(&resolve_path(cwd, path)),
        None => same_path_key(path),
    };
    let mut names = HashSet::new();
    let mut wanted = HashSet::new();
    for path in written {
        names.extend(path.file_name().map(lower_name));
        wanted.insert(key(path));
    }
    let mut shown = Vec::new();
    for &index in &tab.visible {
        // The name first: a path's key costs more, and most images are not wanted.
        let may_be = tab.files.file_name(index).is_some_and(|name| {
            let name = Path::new(name).file_name();
            name.is_some_and(|name| names.contains(&lower_name(name)))
        });
        if may_be
            && !tab.files.is_offline_at(index)
            && let Some(path) = tab.files.path(index)
            && wanted.remove(&key(&path))
        {
            shown.push(index);
        }
    }
    (shown, wanted.len())
}

fn lower_name(name: &std::ffi::OsStr) -> String {
    name.to_string_lossy().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rawstride_metadata::WriteError;
    use rawstride_metadata::write_plan::WriteNotice;

    fn written() -> MatchedOutcome {
        MatchedOutcome::Written {
            notices: Vec::new(),
            kept: None,
            note: Default::default(),
        }
    }

    fn failed(file: FileAfterFailure) -> MatchedOutcome {
        MatchedOutcome::Failed {
            error: WriteError::ReadOnly,
            file,
        }
    }

    fn summary(outcomes: Vec<MatchedOutcome>) -> MatchedSummary {
        let images = outcomes.into_iter().enumerate();
        let images = images.map(|(index, outcome)| (format!("{index}.jpg").into(), outcome));
        MatchedSummary::new(images.collect(), None)
    }

    /// The lines' texts, each with whether it is an error.
    fn lines(outcomes: Vec<MatchedOutcome>) -> Vec<(String, bool)> {
        let lines = summary(outcomes).lines();
        lines.into_iter().map(|l| (l.text, l.error)).collect()
    }

    fn read_only(index: usize) -> String {
        format!("Could not save metadata for {index}.jpg: the file is read-only")
    }

    #[test]
    fn each_kind_has_its_own_line_and_none_when_it_is_0() {
        type Make = fn() -> MatchedOutcome;
        let kinds: [(Make, &str, &str); 4] = [
            (
                written,
                "1 image got a position.",
                "2 images got a position.",
            ),
            (
                || MatchedOutcome::LeftAsItWas,
                "1 image kept the position it had.",
                "2 images kept the position they had.",
            ),
            (
                || MatchedOutcome::ChangedInWindow,
                "1 image was left out: its position was being changed in the metadata window.",
                "2 images were left out: their position was being changed in the metadata window.",
            ),
            (
                || MatchedOutcome::NotReached,
                "1 image was not reached, and is unchanged.",
                "2 images were not reached, and are unchanged.",
            ),
        ];
        for (make, one, two) in kinds {
            assert_eq!(lines(vec![make()]), [(one.to_owned(), false)]);
            assert_eq!(lines(vec![make(), make()]), [(two.to_owned(), false)]);
        }
        let unchanged = || failed(FileAfterFailure::Unchanged);
        assert_eq!(
            lines(vec![unchanged()]),
            [("1 image failed:".to_owned(), true), (read_only(0), true)]
        );
        assert_eq!(
            lines(vec![unchanged(), unchanged()]),
            [
                ("2 images failed:".to_owned(), true),
                (read_only(0), true),
                (read_only(1), true)
            ]
        );
    }

    #[test]
    fn a_notice_is_not_in_the_summary() {
        let with_notice = MatchedOutcome::Written {
            notices: vec![WriteNotice::DigestNotWritten],
            kept: None,
            note: Default::default(),
        };
        assert_eq!(
            lines(vec![with_notice]),
            [("1 image got a position.".to_owned(), false)]
        );
    }

    #[test]
    fn every_kept_version_is_named_after_the_failures() {
        let kept = || MatchedOutcome::Written {
            notices: Vec::new(),
            kept: Some("x.pwbak-1.xmp".into()),
            note: Default::default(),
        };
        let line = |index: usize| {
            let text = format!(
                "{index}.jpg: saved, but another program changed the file at the same moment; \
                 its version is kept as x.pwbak-1.xmp"
            );
            (text, false)
        };
        assert_eq!(
            lines(vec![kept(), failed(FileAfterFailure::Unchanged), kept()]),
            [
                ("2 images got a position.".to_owned(), false),
                ("1 image failed:".to_owned(), true),
                (read_only(1), true),
                line(0),
                line(2),
            ]
        );
        assert!(summary(vec![kept()]).any_written());
    }

    fn position_left(index: usize) -> MatchedOutcome {
        MatchedOutcome::PositionLeft {
            notices: Vec::new(),
            kept: None,
            note: rawstride::NoteLines {
                unsaved: vec![format!("{index}.jpg: left")],
                other: vec![format!("{index}.jpg: a detail")],
            },
        }
    }

    /// An image whose position was left has got none: it is counted and named with the failed ones,
    /// which are read before what was kept (T730).
    #[test]
    fn a_left_position_is_with_the_failed_and_is_not_marked() {
        let own = |text: &str, error| (text.to_owned(), error);
        assert_eq!(
            lines(vec![position_left(0)]),
            [
                own("1 image failed:", true),
                own("0.jpg: left", true),
                own("0.jpg: a detail", false),
            ]
        );
        assert!(!summary(vec![position_left(0)]).any_written());
        let kept = MatchedOutcome::Written {
            notices: Vec::new(),
            kept: None,
            note: rawstride::NoteLines {
                unsaved: Vec::new(),
                other: vec!["3.jpg: a detail".into()],
            },
        };
        let outcomes = vec![
            position_left(0),
            failed(FileAfterFailure::Unchanged),
            position_left(2),
            kept,
            MatchedOutcome::NotReached,
        ];
        assert_eq!(
            lines(outcomes),
            [
                own("1 image got a position.", false),
                own("1 image was not reached, and is unchanged.", false),
                own("3 images failed:", true),
                own("0.jpg: left", true),
                (read_only(1), true),
                own("2.jpg: left", true),
                own("0.jpg: a detail", false),
                own("2.jpg: a detail", false),
                own("3.jpg: a detail", false),
                own("3 of 4 images did not get their position.", true),
            ]
        );
    }

    /// More than are named, and more than Tasks keeps: the number tells of them all.
    #[test]
    fn of_300_left_images_200_are_named_and_all_are_in_the_numbers() {
        let lines = lines((0..300).map(position_left).collect());
        assert_eq!(lines[0].0, "300 images failed:");
        assert_eq!(lines[200].0, "199.jpg: left");
        assert_eq!(lines[201].0, "and 100 more");
        let last = "300 of 300 images did not get their position.";
        assert_eq!(lines.last(), Some(&(last.to_owned(), true)));
        assert_eq!(lines.len(), 1 + 200 + 1 + 300 + 1);
    }

    #[test]
    fn the_lines_have_their_order_and_the_first_five_numbers_add_up() {
        let mut outcomes = Vec::new();
        for (count, make) in [
            (6, (|| failed(FileAfterFailure::Unchanged)) as fn() -> _),
            (5, || MatchedOutcome::NotReached),
            (4, || MatchedOutcome::ChangedInWindow),
            (3, || MatchedOutcome::LeftAsItWas),
            (2, written),
        ] {
            outcomes.extend((0..count).map(|_| make()));
        }
        let total = outcomes.len();
        let lines = lines(outcomes);
        let firsts: Vec<_> = lines.iter().map(|(text, _)| text.as_str()).collect();
        assert_eq!(
            firsts[..5],
            [
                "2 images got a position.",
                "3 images kept the position they had.",
                "4 images were left out: their position was being changed in the metadata window.",
                "5 images were not reached, and are unchanged.",
                "6 images failed:",
            ]
        );
        let numbers = firsts[..5].iter().map(|text| {
            let number = text.split(' ').next().unwrap();
            number.parse::<usize>().unwrap()
        });
        assert_eq!(numbers.sum::<usize>(), total);
        assert_eq!(lines.len(), 5 + 6);
    }

    #[test]
    fn only_images_that_may_have_the_position_are_in_the_last_line() {
        use FileAfterFailure::{AtBackup, NotKnown, Replaced, Unchanged};
        for (files, last) in [
            (
                vec![Replaced],
                Some("1 of them may have got the position and will not be marked."),
            ),
            (
                vec![NotKnown],
                Some("1 of them may have got the position and will not be marked."),
            ),
            (
                vec![Replaced, Unchanged, NotKnown, AtBackup],
                Some("2 of them may have got the position and will not be marked."),
            ),
            (vec![AtBackup, Unchanged], None),
        ] {
            let count = files.len();
            let lines = lines(files.iter().map(|&file| failed(file)).collect());
            let after: Vec<_> = lines[1 + count..].iter().collect();
            let expected = last.map(|text| (text.to_owned(), false));
            assert_eq!(after, expected.iter().collect::<Vec<_>>(), "{files:?}");
        }
    }

    #[test]
    fn at_most_200_failures_are_named_and_all_are_counted() {
        for (count, more) in [
            (200, None),
            (201, Some("and 1 more")),
            (1234, Some("and 1034 more")),
        ] {
            let mut outcomes: Vec<_> = (0..count - 1)
                .map(|_| failed(FileAfterFailure::Unchanged))
                .collect();
            // The last one, not named when there are more than 200, counts all the same.
            outcomes.push(failed(FileAfterFailure::NotKnown));
            let lines = lines(outcomes);
            let mut texts = lines.iter().map(|(text, _)| text.as_str());
            assert_eq!(texts.next(), Some(&*format!("{count} images failed:")));
            let first_199: Vec<_> = texts.by_ref().take(199).collect();
            assert_eq!(first_199, (0..199).map(read_only).collect::<Vec<_>>());
            let named = texts.next().unwrap();
            assert!(named.contains("199.jpg"), "{named}");
            if let Some(more) = more {
                assert_eq!(texts.next(), Some(more));
            }
            assert_eq!(
                texts.next(),
                Some("1 of them may have got the position and will not be marked.")
            );
            assert_eq!(texts.next(), None);
            // All but the last line are errors.
            let errors = lines.iter().filter(|(_, error)| *error).count();
            assert_eq!(errors, lines.len() - 1);
        }
    }

    #[test]
    fn a_tab_is_known_by_its_folder_or_its_searchs_id() {
        let folder = |name: &str| Tab {
            folder: Some(std::env::temp_dir().join(name)),
            ..Tab::default()
        };
        let search = |id| Tab {
            catalog: Some(rawstride::CatalogSearch {
                id,
                ..Default::default()
            }),
            ..Tab::default()
        };
        let tabs = [
            folder("summary-a"),
            folder("summary-b"),
            search(1),
            search(2),
        ];
        for (own, tab) in tabs.iter().enumerate() {
            let own_tab = MatchedTab::of(tab);
            for (other, tab) in tabs.iter().enumerate() {
                assert_eq!(own_tab.is(tab), own == other, "{own} {other}");
            }
            assert!(!own_tab.is(&Tab::default()), "{own}");
        }
        // Not there on the disk, and written in another way.
        let own = MatchedTab::of(&tabs[0]);
        assert!(own.is(&folder("summary-a/")));
        assert!(!MatchedTab::of(&Tab::default()).is(&Tab::default()));
    }

    fn tab_of(files: &[PathBuf]) -> Tab {
        Tab {
            files: rawstride::TabFiles::from_paths(files.to_vec()).unwrap(),
            visible: (0..files.len()).collect(),
            ..Tab::default()
        }
    }

    fn found(tab: &Tab, written: &[PathBuf], cwd: Option<&Path>) -> (Vec<usize>, usize) {
        written_in(tab, written.iter().map(PathBuf::as_path), cwd)
    }

    #[test]
    fn a_written_image_is_found_by_its_resolved_path_whatever_the_letter_case() {
        let cwd = std::env::temp_dir();
        let names = ["a.jpg", "sub/a.jpg", "B.jpg", "c.jpg"].map(PathBuf::from);
        let mut tab = tab_of(&names);
        tab.visible = vec![3, 2, 1, 0];
        let written = ["SUB/A.jpg", "c.jpg", "b.JPG", "other/c.jpg"].map(|name| cwd.join(name));
        assert_eq!(found(&tab, &written, Some(&cwd)), (vec![3, 2, 1], 1));
        // Hidden in the tab.
        tab.visible = vec![0, 2];
        assert_eq!(found(&tab, &written, Some(&cwd)), (vec![2], 3));
        assert_eq!(found(&tab, &[], Some(&cwd)), (vec![], 0));
        // Without a current folder the paths are compared as they are.
        assert_eq!(found(&tab, &written, None), (vec![], 4));
        assert_eq!(found(&tab, &names, None), (vec![0, 2], 2));
    }

    #[test]
    fn a_written_image_on_a_disk_not_connected_is_not_found() {
        let folder = std::env::temp_dir();
        let files = ["a.jpg", "b.jpg"].map(|name| folder.join(name));
        let rows = files.iter().zip([true, false]).map(|(path, connected)| {
            let disk = if connected { "disk-a" } else { "disk-b" };
            (path.clone(), disk, "photos", connected, Default::default())
        });
        let tab = Tab {
            files: rawstride::catalog_files_at_for_test(rows),
            visible: vec![0, 1],
            ..Tab::default()
        };
        assert_eq!(found(&tab, &files, None), (vec![0], 1));
    }

    #[test]
    fn among_thousands_of_images_exactly_the_written_ones_are_found() {
        let folder = std::env::temp_dir();
        // The same names in every folder.
        let path = |index: usize| folder.join(format!("{}/IMG_{}.jpg", index / 500, index % 500));
        let files: Vec<_> = (0..20_000).map(path).collect();
        let mut tab = tab_of(&files);
        tab.visible = (0..files.len())
            .rev()
            .filter(|index| index % 5 != 0)
            .collect();
        let written: Vec<_> = files.iter().step_by(3).cloned().collect();
        let (shown, not_shown) = found(&tab, &written, None);
        let mut expected = tab.visible.clone();
        expected.retain(|index| index % 3 == 0);
        assert_eq!(shown, expected);
        assert_eq!(not_shown, written.len() - expected.len());
        assert_eq!(not_shown, files.len().div_ceil(15));
    }

    #[test]
    fn only_written_images_are_marked_and_none_until_the_tab_is_followed() {
        let outcomes = vec![
            MatchedOutcome::LeftAsItWas,
            written(),
            MatchedOutcome::ChangedInWindow,
            failed(FileAfterFailure::Replaced),
            MatchedOutcome::NotReached,
            written(),
            failed(FileAfterFailure::NotKnown),
        ];
        let files: Vec<PathBuf> = (0..7).map(|index| format!("{index}.jpg").into()).collect();
        let mut summary = summary(outcomes);
        assert!(summary.any_written() && summary.to_mark().is_empty());
        summary.follow_tab(&tab_of(&files), None);
        assert_eq!(summary.to_mark(), [1, 5]);
        summary.forget_tab();
        assert!(summary.to_mark().is_empty());
        let none = MatchedOutcome::LeftAsItWas;
        assert!(!self::summary(vec![none, failed(FileAfterFailure::Replaced)]).any_written());
    }

    #[test]
    fn the_images_not_shown_and_not_in_the_filmstrip_are_named_after_those_that_got_a_position() {
        for (count, not_shown, not_in_strip) in [
            (
                1,
                "1 of them is not shown in the tab now and will not be marked.",
                "1 of them is not shown in the filmstrip.",
            ),
            (
                2,
                "2 of them are not shown in the tab now and will not be marked.",
                "2 of them are not shown in the filmstrip.",
            ),
        ] {
            let mut outcomes = vec![MatchedOutcome::LeftAsItWas];
            outcomes.extend((0..5).map(|_| written()));
            let mut summary = summary(outcomes);
            // Images 1 to 5 are written; the last `count` of them are not in the tab.
            let files: Vec<PathBuf> = (0..6 - count).map(|i| format!("{i}.jpg").into()).collect();
            let tab = tab_of(&files);
            let texts = |summary: &MatchedSummary| {
                let lines = summary.lines().into_iter();
                lines
                    .map(|line| {
                        assert!(!line.error, "{}", line.text);
                        line.text
                    })
                    .collect::<Vec<_>>()
            };
            let (got, kept) = (
                "5 images got a position.",
                "1 image kept the position it had.",
            );
            assert_eq!(texts(&summary), [got, kept], "the tab is not known");
            summary.follow_tab(&tab, None);
            assert_eq!(texts(&summary), [got, not_shown, kept]);
            summary.follow_strip(&tab, true, |shown| {
                assert_eq!(shown.len(), 5 - count);
                count
            });
            assert_eq!(texts(&summary), [got, not_shown, not_in_strip, kept]);
            summary.forget_tab();
            assert_eq!(texts(&summary), [got, kept]);
        }
    }

    #[test]
    fn the_images_are_found_again_only_when_the_tab_or_its_filmstrip_has_changed() {
        let files: Vec<PathBuf> = (0..3).map(|index| format!("{index}.jpg").into()).collect();
        let mut tab = tab_of(&files);
        let mut summary = summary(vec![written(), written()]);
        summary.follow_tab(&tab, None);
        assert_eq!(summary.to_mark(), [0, 1]);
        // `visible` changes with its stamp in the program.
        tab.visible = vec![1, 2];
        summary.follow_tab(&tab, None);
        assert_eq!(summary.to_mark(), [0, 1], "the same change value");
        tab.visible_change = Default::default();
        summary.follow_tab(&tab, None);
        assert_eq!(summary.to_mark(), [1]);

        fn counted(summary: &mut MatchedSummary, tab: &Tab, drawn: bool) -> bool {
            let mut asked = false;
            summary.follow_strip(tab, drawn, |_| {
                asked = true;
                0
            });
            asked
        }
        assert!(counted(&mut summary, &tab, true));
        assert!(!counted(&mut summary, &tab, true));
        assert!(counted(&mut summary, &tab, false));
        type Change = fn(&mut Tab);
        let changes: [(&str, Change); 4] = [
            ("a box", |tab| tab.map.only_without = true),
            ("the other box", |tab| tab.map.only_in_area = true),
            ("the area", |tab| {
                tab.map.area = MapView::new(100.0, 100.0, 5.0);
            }),
            ("the list", |tab| tab.visible_change = Default::default()),
        ];
        for (what, change) in changes {
            change(&mut tab);
            summary.follow_tab(&tab, None);
            assert!(counted(&mut summary, &tab, false), "{what}");
            assert!(!counted(&mut summary, &tab, false), "{what}");
        }
    }

    #[test]
    fn the_tab_and_the_images_follow_a_renamed_folder() {
        let root = std::env::temp_dir();
        let (old, new) = (root.join("Before"), root.join("After"));
        let outcomes = |folder: &Path| {
            ["a.jpg", "sub/b.jpg"]
                .map(|name| (folder.join(name), written()))
                .into_iter()
                .collect::<Vec<_>>()
        };
        let mut images = outcomes(&old);
        let beside = root.join("Before 2").join("c.jpg");
        images.push((beside.clone(), written()));
        let tab_in = |folder: &Path| Tab {
            folder: Some(folder.to_owned()),
            ..tab_of(&["a.jpg", "sub/b.jpg", "c.jpg"].map(|name| folder.join(name)))
        };
        let mut summary = MatchedSummary::new(images, Some(MatchedTab::of(&tab_in(&old))));
        summary.follow_tab(&tab_in(&old), None);
        assert_eq!(summary.to_mark(), [0, 1]);

        summary.folder_moved(&old, &new);
        assert!(summary.to_mark().is_empty(), "until the tab is followed");
        assert!(summary.tab.as_ref().unwrap().is(&tab_in(&new)));
        assert!(!summary.tab.as_ref().unwrap().is(&tab_in(&old)));
        let paths = |summary: &MatchedSummary| {
            let paths = summary.written().map(Path::to_owned);
            paths.collect::<Vec<_>>()
        };
        let moved = [new.join("a.jpg"), new.join("sub").join("b.jpg"), beside];
        assert_eq!(paths(&summary), moved);
        summary.follow_tab(&tab_in(&new), None);
        assert_eq!(summary.to_mark(), [0, 1]);

        // Another folder, and a catalog tab, which has none: its images follow all the same.
        summary.folder_moved(&old, &root.join("Third"));
        assert_eq!(paths(&summary), moved);
        assert!(summary.tab.as_ref().unwrap().is(&tab_in(&new)));
        let search = MatchedTab {
            folder: None,
            catalog_id: Some(1),
        };
        let mut summary = MatchedSummary::new(outcomes(&old), Some(search.clone()));
        summary.folder_moved(&old, &new);
        assert_eq!(paths(&summary), moved[..2]);
        assert_eq!(summary.tab, Some(search));
    }
}
