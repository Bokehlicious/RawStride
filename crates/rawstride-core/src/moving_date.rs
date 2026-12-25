//! Capture dates that follow the calendar: this year, last year and the last days (ADR 0030 K-Q194).

use std::fmt;

use crate::{
    dates::{SECONDS_PER_DAY, civil_date, day_number},
    filter::{Condition, Field, Row},
};

/// Beyond this many seconds from 1970 a row's `f64` bounds no longer hold every second.
const LAST_EXACT_SECOND: i64 = 1 << 53;

/// A stretch of days that moves with today. It is kept as it is and made into a row when it is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovingDate {
    /// The whole calendar year, also its days after today.
    ThisYear,
    /// The whole calendar year before.
    LastYear,
    /// Today and the days before it, as many as the count in all.
    LastDays(DayCount),
}

/// A number of days from 1 to [`DayCount::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayCount(u16);

impl DayCount {
    /// A hundred years.
    pub const MAX: u16 = 36_500;

    /// Refuses a number below 1 or above the largest.
    pub fn new(days: i64) -> Result<Self, DayCountError> {
        match u16::try_from(days) {
            Ok(days @ 1..=Self::MAX) => Ok(Self(days)),
            _ if days < 1 => Err(DayCountError::TooFew),
            _ => Err(DayCountError::TooMany),
        }
    }

    /// The number of days.
    pub fn get(self) -> u16 {
        self.0
    }
}

/// Why a number of days was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayCountError {
    /// Less than one day.
    TooFew,
    /// More than [`DayCount::MAX`].
    TooMany,
}

impl fmt::Display for DayCountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFew => f.write_str("the number of days must be at least 1"),
            Self::TooMany => write!(f, "the number of days must be at most {}", DayCount::MAX),
        }
    }
}

impl std::error::Error for DayCountError {}

impl MovingDate {
    /// The Capture Date row for `today`, the local date as days from 1970-01-01, from the first
    /// second of the first day to the last second of the last. `None` for a day too far off to
    /// be counted exactly.
    pub fn row(self, today: i64) -> Option<Row> {
        let (first, last) = self.days(today)?;
        let start = first.checked_mul(SECONDS_PER_DAY)?;
        let end = last
            .checked_mul(SECONDS_PER_DAY)?
            .checked_add(SECONDS_PER_DAY - 1)?;
        if start < -LAST_EXACT_SECOND || end > LAST_EXACT_SECOND {
            return None;
        }
        Row::new(
            Field::CaptureDate,
            Condition::Between(start as f64, end as f64),
        )
        .ok()
    }

    /// The first and the last day covered.
    fn days(self, today: i64) -> Option<(i64, i64)> {
        let year = civil_date(today).0;
        let whole_year = |year| Some((day_number(year, 1, 1)?, day_number(year, 12, 31)?));
        match self {
            Self::ThisYear => whole_year(year),
            Self::LastYear => whole_year(year - 1),
            Self::LastDays(days) => Some((today.checked_sub(i64::from(days.0) - 1)?, today)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::{Filter, ImageValues, Value};

    type Date = (i64, i64, i64);

    fn day((year, month, day): Date) -> i64 {
        day_number(year, month, day).unwrap()
    }

    fn last(days: i64) -> MovingDate {
        MovingDate::LastDays(DayCount::new(days).unwrap())
    }

    fn matches(row: &Row, capture: Option<i64>) -> bool {
        let mut image = ImageValues::new("a.raw");
        image.set_exif(
            capture
                .map(|seconds| (Field::CaptureDate, Value::Date(seconds)))
                .into_iter()
                .collect(),
        );
        let mut filter = Filter::default();
        filter.push(row.clone());
        filter.matches(&image)
    }

    /// The row covers exactly the days from `first` to `last`, to the second.
    fn check(moving: MovingDate, today: Date, first: Date, last: Date) {
        let row = moving.row(day(today)).unwrap();
        let start = day(first) * 86_400;
        let end = day(last) * 86_400 + 86_399;
        assert_eq!(row.field(), Field::CaptureDate);
        assert_eq!(
            row.condition(),
            &Condition::Between(start as f64, end as f64),
            "{moving:?} on {today:?}"
        );
        for (capture, found) in [
            (Some(start - 1), false),
            (Some(start), true),
            (Some(end), true),
            (Some(end + 1), false),
            (None, false),
        ] {
            assert_eq!(matches(&row, capture), found, "{moving:?} on {today:?}");
        }
    }

    #[test]
    fn this_year_and_last_year_are_whole_calendar_years() {
        for today in [
            (2025, 1, 1),
            (2025, 7, 14),
            (2025, 12, 31),
            (2024, 1, 1),
            (2024, 2, 29),
            (2024, 12, 31),
            (2000, 2, 29),
            (1970, 1, 1),
            (1969, 12, 31),
            (1901, 3, 1),
        ] {
            let year = today.0;
            check(MovingDate::ThisYear, today, (year, 1, 1), (year, 12, 31));
            check(
                MovingDate::LastYear,
                today,
                (year - 1, 1, 1),
                (year - 1, 12, 31),
            );
        }
    }

    #[test]
    fn the_last_days_count_today_and_end_with_it() {
        for (days, today, first) in [
            (1, (2025, 7, 14), (2025, 7, 14)),
            (7, (2025, 7, 14), (2025, 7, 8)),
            (7, (2025, 5, 3), (2025, 4, 27)),
            (7, (2025, 1, 1), (2024, 12, 26)),
            (7, (2025, 12, 31), (2025, 12, 25)),
            (7, (2024, 3, 1), (2024, 2, 24)),
            (7, (2025, 3, 1), (2025, 2, 23)),
            (1, (2024, 2, 29), (2024, 2, 29)),
            (366, (2024, 12, 31), (2024, 1, 1)),
            (366, (2025, 12, 31), (2024, 12, 31)),
            (7, (1970, 1, 3), (1969, 12, 28)),
            (7, (1965, 3, 1), (1965, 2, 23)),
        ] {
            check(last(days), today, first, today);
        }
        check(last(36_500), (2025, 7, 14), (1925, 8, 9), (2025, 7, 14));
    }

    /// The bounds as fixed seconds, not worked out by `dates.rs`. 1900 is no leap year.
    #[test]
    fn the_bounds_are_the_known_seconds() {
        for (moving, today, start, end) in [
            (
                MovingDate::ThisYear,
                20_283,
                1_735_689_600.0,
                1_767_225_599.0,
            ),
            (
                MovingDate::LastYear,
                20_283,
                1_704_067_200.0,
                1_735_689_599.0,
            ),
            (last(7), 20_283, 1_751_932_800.0, 1_752_537_599.0),
            (last(2), -25_508, -2_203_977_600.0, -2_203_804_801.0),
            (
                MovingDate::ThisYear,
                -25_508,
                -2_208_988_800.0,
                -2_177_452_801.0,
            ),
        ] {
            let row = moving.row(today).unwrap();
            assert_eq!(
                row.condition(),
                &Condition::Between(start, end),
                "{moving:?}"
            );
        }
    }

    #[test]
    fn a_number_of_days_is_from_one_to_a_hundred_years() {
        for days in [i64::MIN, -1, 0] {
            assert_eq!(DayCount::new(days), Err(DayCountError::TooFew));
        }
        for days in [1, 36_500] {
            assert_eq!(
                DayCount::new(days).map(|count| i64::from(count.get())),
                Ok(days)
            );
        }
        for days in [36_501, 65_536, 65_537, i64::MAX] {
            assert_eq!(DayCount::new(days), Err(DayCountError::TooMany));
        }
        assert_eq!(
            DayCountError::TooFew.to_string(),
            "the number of days must be at least 1"
        );
        assert_eq!(
            DayCountError::TooMany.to_string(),
            "the number of days must be at most 36500"
        );
    }

    #[test]
    fn a_day_that_cannot_be_counted_exactly_gives_no_row() {
        for today in [i64::MIN, i64::MIN + 1, i64::MAX - 1, i64::MAX] {
            for moving in [MovingDate::ThisYear, MovingDate::LastYear, last(7)] {
                assert_eq!(moving.row(today), None, "{moving:?} on {today}");
            }
        }
        // The outermost whole days within 2^53 seconds of 1970.
        let (earliest, latest) = (-104_249_991_374, 104_249_991_373);
        for (today, given) in [
            (earliest - 1, false),
            (earliest, true),
            (latest, true),
            (latest + 1, false),
        ] {
            let row = last(1).row(today);
            assert_eq!(row.is_some(), given, "{today}");
            if let Some(row) = row {
                let (start, end) = (today * 86_400, today * 86_400 + 86_399);
                assert!(matches(&row, Some(start)) && matches(&row, Some(end)));
                assert!(!matches(&row, Some(start - 1)) && !matches(&row, Some(end + 1)));
            }
        }
        assert_eq!(last(2).row(earliest), None);
    }
}
