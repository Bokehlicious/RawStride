//! The summary of a run that wrote the positions matched to a GPX track (ADR 0028 L7, T688): its
//! lines, from what happened to each image, and the tab it belongs to. No egui: `main.rs` draws it.

use std::path::PathBuf;

use rawstride::{
    MatchGpxSummaryLine as Line, Tab, Tabs, match_gpx_summary_line, same_folder_lexically,
};

use crate::metadata::{FileAfterFailure, MatchedOutcome, StatusLine, matched_failure_text};

/// How many failed images are named. Tasks' error list keeps as many lines.
const NAMED_FAILURES: usize = 200;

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
}

pub(crate) struct MatchedSummary {
    /// Every image of the run, in its order.
    outcomes: Vec<(PathBuf, MatchedOutcome)>,
    pub tab: Option<MatchedTab>,
    /// The button OK, from the frame the window is first drawn in and as long as it is shown.
    pub ok_button: Option<egui::Id>,
}

impl MatchedSummary {
    pub fn new(outcomes: Vec<(PathBuf, MatchedOutcome)>, tab: Option<MatchedTab>) -> Self {
        Self {
            outcomes,
            tab,
            ok_button: None,
        }
    }

    /// Whether the run's tab exists, in either library mode, and is not the active one (L7-Q49).
    pub fn waits_for_tab(&self, tabs: &Tabs) -> bool {
        let Some(own) = &self.tab else {
            return false;
        };
        !tabs.active().is_some_and(|tab| own.is(tab)) && tabs.tabs_all().any(|tab| own.is(tab))
    }

    /// The lines in their order. The numbers of the first five kinds add up to the run's images.
    pub fn lines(&self) -> Vec<StatusLine> {
        let (mut got, mut kept, mut changed, mut not_reached) = (0, 0, 0, 0);
        let (mut failed, mut may_have) = (0_usize, 0);
        let mut named = Vec::new();
        for (path, outcome) in &self.outcomes {
            match outcome {
                MatchedOutcome::Written { .. } => got += 1,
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
        [
            (Line::GotPosition, got),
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
                .map(line(false)),
        )
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rawstride_metadata::WriteError;
    use rawstride_metadata::write_plan::WriteNotice;

    fn written() -> MatchedOutcome {
        MatchedOutcome::Written {
            notices: Vec::new(),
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
                "1 image was left out: its position was changed in the metadata window.",
                "2 images were left out: their position was changed in the metadata window.",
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
        };
        assert_eq!(
            lines(vec![with_notice]),
            [("1 image got a position.".to_owned(), false)]
        );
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
                "4 images were left out: their position was changed in the metadata window.",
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
            (vec![Replaced], Some("1 of them may have got the position.")),
            (vec![NotKnown], Some("1 of them may have got the position.")),
            (
                vec![Replaced, Unchanged, NotKnown, AtBackup],
                Some("2 of them may have got the position."),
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
            assert_eq!(texts.next(), Some("1 of them may have got the position."));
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
}
