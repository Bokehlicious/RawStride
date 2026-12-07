//! The visible list with the keep-current rule and the nearest visible image (ADR 0014
//! §2.2–§2.3). The star and label model is in `rawstride_core::rating_filter`; the texts of the
//! drop-down lists are in `rating_text.rs` (T116). Plain Rust, no I/O (GR11).

pub use rawstride_core::rating_filter::{
    Filter, LABEL_CHOICES, LabelChoice, LabelFilter, STAR_CONDITIONS, STAR_FILTERS, StarCondition,
    StarFilter,
};
use rawstride_metadata::Rating;

/// Whether an image with `rating` passes `filter`. No rating and a rating without stars count as
/// unrated.
pub fn matches(filter: &Filter, rating: Option<&Rating>) -> bool {
    let stars = rating.and_then(|rating| rating.stars);
    let label = rating.and_then(|rating| rating.label.as_deref());
    rawstride_core::rating_filter::matches(filter, stars, label)
}

/// The indexes `0..count` that match, in order, plus `keep` when it is `< count` (the keep-current
/// rule, ADR 0014 §2.2).
pub fn visible(count: usize, keep: Option<usize>, is_match: impl Fn(usize) -> bool) -> Vec<usize> {
    let keep = keep.filter(|keep| *keep < count);
    (0..count)
        .filter(|index| Some(*index) == keep || is_match(*index))
        .collect()
}

/// `current` when it is visible; otherwise the first visible index after it; otherwise the last
/// visible one; `None` when nothing is visible (ADR 0014 §2.3).
pub fn nearest_visible(visible: &[usize], current: usize) -> Option<usize> {
    if visible.contains(&current) {
        return Some(current);
    }
    visible
        .iter()
        .copied()
        .find(|index| *index > current)
        .or_else(|| visible.last().copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rating_text::{
        label_choice_text, label_filter_text, star_condition_text, star_filter_text,
    };

    fn stars_only(stars: StarFilter) -> Filter {
        Filter {
            stars,
            condition: StarCondition::default(),
            label: LabelFilter::all(),
        }
    }

    fn label_only(label: LabelFilter) -> Filter {
        Filter {
            stars: StarFilter::All,
            condition: StarCondition::default(),
            label,
        }
    }

    /// The expected results for unrated, 1, 3, 5 and rejected, in `STAR_FILTERS` order.
    const STAR_EXPECTED: [[bool; 5]; 9] = [
        // All
        [true, true, true, true, true],
        // ≥ 1
        [false, true, true, true, false],
        // ≥ 2
        [false, false, true, true, false],
        // ≥ 3
        [false, false, true, true, false],
        // ≥ 4
        [false, false, false, true, false],
        // 5
        [false, false, false, true, false],
        // Unrated
        [true, false, false, false, false],
        // Rejected
        [false, false, false, false, true],
        // NotRejected
        [true, true, true, true, false],
    ];

    #[test]
    fn no_rating_counts_as_unrated() {
        for (filter, expected) in STAR_FILTERS.iter().zip(STAR_EXPECTED.iter()) {
            assert_eq!(
                matches(&stars_only(*filter), None),
                expected[0],
                "{filter:?} against no rating"
            );
        }
        assert!(matches(
            &label_only(LabelFilter::only(LabelChoice::NoLabel)),
            None
        ));
        assert!(!matches(
            &label_only(LabelFilter::only(LabelChoice::Label("Red"))),
            None
        ));
    }

    #[test]
    fn a_rating_passes_its_stars_and_label_to_the_filter() {
        let red_three = Rating {
            stars: Some(3),
            label: Some("Red".to_owned()),
        };
        let red_unrated = Rating {
            stars: None,
            label: Some("Red".to_owned()),
        };
        assert!(matches(&stars_only(StarFilter::Stars(3)), Some(&red_three)));
        assert!(!matches(
            &stars_only(StarFilter::Stars(3)),
            Some(&red_unrated)
        ));
        assert!(matches(
            &stars_only(StarFilter::Unrated),
            Some(&red_unrated)
        ));
        let red = label_only(LabelFilter::only(LabelChoice::Label("Red")));
        let blue = label_only(LabelFilter::only(LabelChoice::Label("Blue")));
        let no_label = label_only(LabelFilter::only(LabelChoice::NoLabel));
        assert!(matches(&red, Some(&red_three)));
        assert!(matches(&red, Some(&red_unrated)));
        assert!(!matches(&blue, Some(&red_three)));
        assert!(!matches(&no_label, Some(&red_unrated)));
    }

    #[test]
    fn visible_without_keep_lists_the_matches_in_order() {
        assert_eq!(visible(6, None, |index| index % 2 == 1), vec![1, 3, 5]);
        assert_eq!(visible(6, None, |_| false), Vec::<usize>::new());
        assert_eq!(visible(0, None, |_| true), Vec::<usize>::new());
    }

    #[test]
    fn visible_with_keep_adds_the_kept_index_in_order() {
        assert_eq!(
            visible(6, Some(2), |index| index % 2 == 1),
            vec![1, 2, 3, 5]
        );
        assert_eq!(visible(6, Some(3), |index| index % 2 == 1), vec![1, 3, 5]);
        assert_eq!(visible(6, Some(0), |_| false), vec![0]);
    }

    #[test]
    fn visible_ignores_keep_out_of_range() {
        assert_eq!(visible(6, Some(6), |index| index % 2 == 1), vec![1, 3, 5]);
        assert_eq!(visible(6, Some(usize::MAX), |_| false), Vec::<usize>::new());
        assert_eq!(visible(0, Some(0), |_| true), Vec::<usize>::new());
    }

    #[test]
    fn nearest_visible_keeps_a_visible_current() {
        assert_eq!(nearest_visible(&[1, 3, 5], 3), Some(3));
    }

    #[test]
    fn nearest_visible_takes_the_following_index() {
        assert_eq!(nearest_visible(&[1, 3, 5], 2), Some(3));
        assert_eq!(nearest_visible(&[1, 3, 5], 0), Some(1));
    }

    #[test]
    fn nearest_visible_takes_the_last_when_only_earlier_ones_are_visible() {
        assert_eq!(nearest_visible(&[1, 3, 5], 6), Some(5));
        assert_eq!(nearest_visible(&[1, 3, 5], usize::MAX), Some(5));
    }

    #[test]
    fn nearest_visible_is_none_when_nothing_is_visible() {
        assert_eq!(nearest_visible(&[], 0), None);
        assert_eq!(nearest_visible(&[], 4), None);
    }

    #[test]
    fn star_filter_list_and_texts() {
        assert_eq!(STAR_FILTERS.len(), 9);
        let texts: Vec<&str> = STAR_FILTERS.iter().map(|f| star_filter_text(*f)).collect();
        assert_eq!(
            texts,
            vec![
                "All ratings",
                "1 star",
                "2 stars",
                "3 stars",
                "4 stars",
                "5 stars",
                "Unrated",
                "Rejected",
                "All but rejected",
            ]
        );
    }

    #[test]
    fn star_condition_list_texts_and_default() {
        assert_eq!(
            STAR_CONDITIONS,
            [
                StarCondition::AtLeast,
                StarCondition::Exactly,
                StarCondition::AtMost
            ]
        );
        let texts: Vec<&str> = STAR_CONDITIONS
            .iter()
            .map(|c| star_condition_text(*c))
            .collect();
        assert_eq!(texts, vec!["≥", "=", "≤"]);
        assert_eq!(StarCondition::default(), StarCondition::AtLeast);
        assert_eq!(Filter::default().condition, StarCondition::AtLeast);
    }

    #[test]
    fn label_filter_list_and_texts() {
        assert_eq!(LABEL_CHOICES.len(), 6);
        let labels: Vec<&str> = LABEL_CHOICES
            .iter()
            .filter_map(|choice| match choice {
                LabelChoice::Label(label) => Some(*label),
                LabelChoice::NoLabel => None,
            })
            .collect();
        assert_eq!(labels, rawstride_metadata::LABELS);
        assert_eq!(LABEL_CHOICES.last(), Some(&LabelChoice::NoLabel));

        assert_eq!(label_filter_text(&LabelFilter::all()), "All labels");
        let texts: Vec<&str> = LABEL_CHOICES
            .iter()
            .map(|c| label_choice_text(*c))
            .collect();
        assert_eq!(
            texts,
            vec!["Red", "Yellow", "Green", "Blue", "Purple", "No label"]
        );
    }

    const RED: LabelChoice = LabelChoice::Label("Red");
    const YELLOW: LabelChoice = LabelChoice::Label("Yellow");
    const GREEN: LabelChoice = LabelChoice::Label("Green");

    /// A set with the given choices ticked.
    fn set_of(choices: &[LabelChoice]) -> LabelFilter {
        let mut filter = LabelFilter::all();
        for choice in choices {
            filter.toggle(*choice);
        }
        filter
    }

    #[test]
    fn label_filter_text_for_zero_one_two_and_three_choices() {
        assert_eq!(label_filter_text(&LabelFilter::all()), "All labels");
        assert_eq!(label_filter_text(&set_of(&[RED])), "Red");
        assert_eq!(
            label_filter_text(&set_of(&[LabelChoice::NoLabel])),
            "No label"
        );
        // Two names in list order, whatever order they were ticked in.
        assert_eq!(label_filter_text(&set_of(&[GREEN, RED])), "Red, Green");
        assert_eq!(
            label_filter_text(&set_of(&[RED, LabelChoice::NoLabel])),
            "Red, No label"
        );
        assert_eq!(
            label_filter_text(&set_of(&[RED, YELLOW, GREEN])),
            "3 labels"
        );
        let five: Vec<LabelChoice> = LABEL_CHOICES.into_iter().take(5).collect();
        assert_eq!(label_filter_text(&set_of(&five)), "5 labels");
    }
}
