//! Day arithmetic in the proleptic Gregorian calendar, counting days from 1970-01-01.

pub const SECONDS_PER_DAY: i64 = 86_400;

/// Returns the day offset from 1970-01-01 for a valid calendar date.
pub fn day_number(year: i64, month: i64, day: i64) -> Option<i64> {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last_day = match month {
        2 => 28 + i64::from(leap),
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => return None,
    };
    if !(1..=last_day).contains(&day) {
        return None;
    }
    // Count from March so the leap day is at the end of its year.
    let year = i128::from(year) - i128::from(month <= 2);
    let march_month = i128::from(if month <= 2 { month + 9 } else { month - 3 });
    let days = year * 365 + year.div_euclid(4) - year.div_euclid(100)
        + year.div_euclid(400)
        + (153 * march_month + 2) / 5
        + i128::from(day)
        - 1
        - 719_468;
    i64::try_from(days).ok()
}

/// Inverts the day offset by counting complete 400-year cycles from March.
pub fn civil_date(day: i64) -> (i64, i64, i64) {
    let shifted = i128::from(day) + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    (
        (year + i128::from(month <= 2)) as i64,
        month as i64,
        day as i64,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_round_trip_over_leap_day_and_epoch() {
        for (year, month, day, offset) in [
            (1969, 12, 31, -1),
            (1970, 1, 1, 0),
            (2024, 2, 28, 19_781),
            (2024, 2, 29, 19_782),
            (2024, 3, 1, 19_783),
        ] {
            assert_eq!(day_number(year, month, day), Some(offset));
            assert_eq!(civil_date(offset), (year, month, day));
        }
        for offset in [i64::MIN, i64::MAX] {
            let (year, month, day) = civil_date(offset);
            assert_eq!(day_number(year, month, day), Some(offset));
        }
    }
}
