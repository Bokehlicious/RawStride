//! The computer's time zone as on an image's own date (ADR 0028 L7-Q5, L7-Q18, L7-Q19) and at a
//! moment in UTC (L7-Q25).

use std::fmt;

use rawstride_map::GpxTime;
use rawstride_metadata::ImageTime;

/// The time zone at one local time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneAtTime {
    /// Minutes east of UTC.
    pub minutes: i16,
    /// The local time is in the hour that a clock change repeats or skips.
    pub in_clock_change: bool,
}

/// Gives the zone at an image's local date and time, `None` when it cannot be had.
pub type ZoneAt = Box<dyn Fn(&ImageTime) -> Option<ZoneAtTime> + Send>;

/// Gives the zone at a moment, in minutes east of UTC, `None` when it cannot be had.
pub type OffsetAt = Box<dyn Fn(GpxTime) -> Option<i16> + Send>;

/// One zone in both directions.
pub struct ComputerZone {
    pub at_local: ZoneAt,
    pub offset_at: OffsetAt,
}

impl fmt::Debug for ComputerZone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComputerZone").finish_non_exhaustive()
    }
}

/// The computer's zone as it is set now, with each year's own rules.
#[cfg(windows)]
pub fn computer_zone() -> ComputerZone {
    let zone = windows::Zone::current();
    let same = zone.clone();
    ComputerZone {
        at_local: Box::new(move |local| zone.as_ref()?.at(local)),
        offset_at: Box::new(move |moment| same.as_ref()?.offset_at(moment)),
    }
}

/// Not known outside Windows: no zone is ever guessed.
#[cfg(not(windows))]
pub fn computer_zone() -> ComputerZone {
    ComputerZone {
        at_local: Box::new(|_| None),
        offset_at: Box::new(|_| None),
    }
}

/// The offset at `moment`. `to_local` converts whole seconds counted from 1601, as Windows does.
#[cfg(any(windows, test))]
fn offset_at(moment: GpxTime, to_local: impl Fn(i64) -> Option<i64>) -> Option<i16> {
    /// Seconds from 1601-01-01 to 1970-01-01.
    const FROM_1601_TO_1970: i64 = 11_644_473_600;

    let utc = moment.seconds.checked_add(FROM_1601_TO_1970)?;
    whole_minutes(to_local(utc)? - utc)
}

#[cfg(any(windows, test))]
fn whole_minutes(seconds: i64) -> Option<i16> {
    if seconds % 60 != 0 {
        return None;
    }
    i16::try_from(seconds / 60).ok()
}

/// The zone at `local`. `to_utc` and `to_local` convert whole seconds counted from any one moment.
#[cfg(any(windows, test))]
fn zone_at(
    local: i64,
    to_utc: impl Fn(i64) -> Option<i64>,
    to_local: impl Fn(i64) -> Option<i64>,
) -> Option<ZoneAtTime> {
    const DAY: i64 = 86_400;

    let utc = to_utc(local)?;
    let offset = local - utc;
    // In a skipped hour the way back gives another time. In a repeated one, the offset from the
    // other side of the change gives the same time too.
    let mut in_clock_change = to_local(utc)? != local;
    for near in [utc - DAY, utc + DAY] {
        let other = to_local(near)? - near;
        in_clock_change |= other != offset && to_local(local - other)? == local;
    }
    Some(ZoneAtTime {
        minutes: whole_minutes(offset)?,
        in_clock_change,
    })
}

#[cfg(windows)]
mod windows {
    use rawstride_map::GpxTime;
    use rawstride_metadata::ImageTime;
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::Time::{
        DYNAMIC_TIME_ZONE_INFORMATION, FileTimeToSystemTime, GetDynamicTimeZoneInformation,
        SystemTimeToFileTime, SystemTimeToTzSpecificLocalTimeEx, TIME_ZONE_ID_INVALID,
        TzSpecificLocalTimeToSystemTimeEx,
    };

    use super::{ZoneAtTime, offset_at, zone_at};

    /// File-time units (100 ns) per second.
    const UNITS: i64 = 10_000_000;

    #[derive(Clone)]
    pub(super) struct Zone(pub(super) DYNAMIC_TIME_ZONE_INFORMATION);

    impl Zone {
        pub(super) fn current() -> Option<Self> {
            let mut zone = DYNAMIC_TIME_ZONE_INFORMATION::default();
            // SAFETY: the pointer is to a value that lives through the call.
            let answer = unsafe { GetDynamicTimeZoneInformation(&mut zone) };
            (answer != TIME_ZONE_ID_INVALID).then_some(Self(zone))
        }

        /// The fraction of the second is left out: no clock changes within a second.
        pub(super) fn at(&self, local: &ImageTime) -> Option<ZoneAtTime> {
            let local = seconds(&SYSTEMTIME {
                wYear: local.year,
                wMonth: local.month.into(),
                wDayOfWeek: 0,
                wDay: local.day.into(),
                wHour: local.hour.into(),
                wMinute: local.minute.into(),
                wSecond: local.second.into(),
                wMilliseconds: 0,
            })?;
            zone_at(local, |time| self.to_utc(time), |time| self.to_local(time))
        }

        /// The fraction of the second is left out here too.
        pub(super) fn offset_at(&self, moment: GpxTime) -> Option<i16> {
            offset_at(moment, |time| self.to_local(time))
        }

        fn to_utc(&self, local: i64) -> Option<i64> {
            let local = system_time(local)?;
            let mut utc = SYSTEMTIME::default();
            // SAFETY: the pointers are to values that live through the call.
            let done = unsafe { TzSpecificLocalTimeToSystemTimeEx(&self.0, &local, &mut utc) };
            (done != 0).then_some(utc).as_ref().and_then(seconds)
        }

        fn to_local(&self, utc: i64) -> Option<i64> {
            let utc = system_time(utc)?;
            let mut local = SYSTEMTIME::default();
            // SAFETY: the pointers are to values that live through the call.
            let done = unsafe { SystemTimeToTzSpecificLocalTimeEx(&self.0, &utc, &mut local) };
            (done != 0).then_some(local).as_ref().and_then(seconds)
        }
    }

    /// Whole seconds since 1601-01-01 in the time's own zone.
    fn seconds(time: &SYSTEMTIME) -> Option<i64> {
        let mut file_time = FILETIME::default();
        // SAFETY: the pointers are to values that live through the call.
        let done = unsafe { SystemTimeToFileTime(time, &mut file_time) };
        if done == 0 {
            return None;
        }
        let units =
            (u64::from(file_time.dwHighDateTime) << 32) | u64::from(file_time.dwLowDateTime);
        Some(i64::try_from(units).ok()? / UNITS)
    }

    fn system_time(seconds: i64) -> Option<SYSTEMTIME> {
        let units = u64::try_from(seconds.checked_mul(UNITS)?).ok()?;
        let file_time = FILETIME {
            dwLowDateTime: units as u32,
            dwHighDateTime: (units >> 32) as u32,
        };
        let mut time = SYSTEMTIME::default();
        // SAFETY: the pointers are to values that live through the call.
        let done = unsafe { FileTimeToSystemTime(&file_time, &mut time) };
        (done != 0).then_some(time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3_600;
    /// The moments, in UTC, when the made-up zone goes over to +02:00 and back to +01:00.
    const SPRING: i64 = 100 * 86_400 + HOUR;
    const AUTUMN: i64 = 300 * 86_400 + HOUR;

    fn to_local(utc: i64) -> Option<i64> {
        let summer = (SPRING..AUTUMN).contains(&utc);
        Some(utc + if summer { 2 * HOUR } else { HOUR })
    }

    /// Answers as Windows documents it: summer time in the repeated hour, winter in the skipped.
    fn to_utc(local: i64) -> Option<i64> {
        let summer = (SPRING + 2 * HOUR..AUTUMN + 2 * HOUR).contains(&local);
        Some(local - if summer { 2 * HOUR } else { HOUR })
    }

    fn at(local: i64) -> (i16, bool) {
        let zone = zone_at(local, to_utc, to_local).unwrap();
        (zone.minutes, zone.in_clock_change)
    }

    #[test]
    fn only_the_repeated_and_the_skipped_hour_are_in_a_clock_change() {
        let skipped = SPRING + HOUR;
        assert_eq!(at(skipped - 1), (60, false));
        assert_eq!(at(skipped), (60, true));
        assert_eq!(at(skipped + HOUR - 1), (60, true));
        assert_eq!(at(skipped + HOUR), (120, false));

        let repeated = AUTUMN + HOUR;
        assert_eq!(at(repeated - 1), (120, false));
        assert_eq!(at(repeated), (120, true));
        assert_eq!(at(repeated + HOUR - 1), (120, true));
        assert_eq!(at(repeated + HOUR), (60, false));

        assert_eq!(at(0), (60, false));
        assert_eq!(at(200 * 86_400), (120, false));
    }

    #[test]
    fn a_failed_or_impossible_conversion_gives_no_zone() {
        assert_eq!(zone_at(0, |_| None, to_local), None);
        assert_eq!(zone_at(0, to_utc, |_| None), None);
        assert_eq!(
            zone_at(0, |time| Some(time - 30), |time| Some(time + 30)),
            None
        );
        let far = i64::from(i16::MAX) * 120;
        assert_eq!(
            zone_at(0, |time| Some(time - far), |time| Some(time + far)),
            None
        );
    }

    fn moment(seconds: i64) -> GpxTime {
        GpxTime {
            seconds,
            nanos: 999_999_999,
        }
    }

    #[test]
    fn the_offset_at_a_moment_changes_with_the_clock_and_counts_from_1970() {
        // `to_local` counts from 1601, where the made-up zone's summer lies in its first year.
        let at = |since_1601: i64| offset_at(moment(since_1601 - 11_644_473_600), to_local);
        assert_eq!(at(SPRING - 1), Some(60));
        assert_eq!(at(SPRING), Some(120));
        assert_eq!(at(AUTUMN - 1), Some(120));
        assert_eq!(at(AUTUMN), Some(60));

        let asked = std::cell::Cell::new(0);
        let far_west = |time| {
            asked.set(time);
            Some(time - 9 * HOUR - 30 * 60)
        };
        // 2000-01-01, which is day 145,731 since 1601.
        assert_eq!(offset_at(moment(946_684_800), far_west), Some(-570));
        assert_eq!(asked.get(), 145_731 * 86_400);
    }

    #[test]
    fn a_moment_that_cannot_be_converted_has_no_offset() {
        assert_eq!(offset_at(moment(0), |_| None), None);
        assert_eq!(offset_at(moment(0), |time| Some(time + 30)), None);
        assert_eq!(offset_at(moment(i64::MAX), Some), None);
    }

    #[cfg(not(windows))]
    #[test]
    fn outside_windows_the_zone_is_unknown() {
        let time = ImageTime {
            year: 2026,
            month: 7,
            day: 15,
            hour: 12,
            minute: 0,
            second: 0,
            nanosecond: 0,
            zone: rawstride_metadata::ImageZone::Missing,
        };
        let zone = computer_zone();
        assert_eq!((zone.at_local)(&time), None);
        assert_eq!((zone.offset_at)(moment(0)), None);
    }

    #[cfg(windows)]
    mod with_windows {
        use rawstride_metadata::ImageZone;
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Time::{
            DYNAMIC_TIME_ZONE_INFORMATION, EnumDynamicTimeZoneInformation,
        };

        use super::super::windows::Zone;
        use super::super::{ZoneAtTime, computer_zone};
        use super::{GpxTime, ImageTime, moment};

        /// The zone with this registry key name, by which Windows finds each year's rules.
        fn zone(key: &str) -> Zone {
            let mut found = Vec::new();
            for index in 0.. {
                let mut zone = DYNAMIC_TIME_ZONE_INFORMATION::default();
                // SAFETY: the pointer is to a value that lives through the call.
                if unsafe { EnumDynamicTimeZoneInformation(index, &mut zone) } != ERROR_SUCCESS {
                    break;
                }
                let name = zone.TimeZoneKeyName;
                let end = name.iter().position(|&unit| unit == 0).unwrap();
                let name = String::from_utf16(&name[..end]).unwrap();
                if name == key {
                    return Zone(zone);
                }
                found.push(name);
            }
            panic!("Windows has no zone {key}, only {found:?}");
        }

        fn time(date: (u16, u8, u8), clock: (u8, u8)) -> ImageTime {
            ImageTime {
                year: date.0,
                month: date.1,
                day: date.2,
                hour: clock.0,
                minute: clock.1,
                second: 30,
                nanosecond: 999_999_999,
                zone: ImageZone::Missing,
            }
        }

        fn at(zone: &Zone, date: (u16, u8, u8), clock: (u8, u8)) -> (i16, bool) {
            let ZoneAtTime {
                minutes,
                in_clock_change,
            } = zone.at(&time(date, clock)).unwrap();
            (minutes, in_clock_change)
        }

        #[test]
        fn western_europe_has_summer_and_winter_time_on_the_images_own_date() {
            let zone = zone("W. Europe Standard Time");
            assert_eq!(at(&zone, (2026, 7, 15), (12, 0)), (120, false));
            assert_eq!(at(&zone, (2026, 1, 15), (12, 0)), (60, false));
            assert_eq!(at(&zone, (2026, 12, 31), (23, 59)), (60, false));
        }

        #[test]
        fn western_europe_repeats_an_hour_as_summer_and_skips_one_as_winter_time() {
            let zone = zone("W. Europe Standard Time");
            let autumn = (2026, 10, 25);
            assert_eq!(at(&zone, autumn, (1, 58)), (120, false));
            assert_eq!(at(&zone, autumn, (2, 1)), (120, true));
            assert_eq!(at(&zone, autumn, (2, 30)), (120, true));
            assert_eq!(at(&zone, autumn, (2, 58)), (120, true));
            assert_eq!(at(&zone, autumn, (3, 1)), (60, false));

            let spring = (2026, 3, 29);
            assert_eq!(at(&zone, spring, (1, 58)), (60, false));
            assert_eq!(at(&zone, spring, (2, 1)), (60, true));
            assert_eq!(at(&zone, spring, (2, 30)), (60, true));
            assert_eq!(at(&zone, spring, (2, 58)), (60, true));
            assert_eq!(at(&zone, spring, (3, 1)), (120, false));
        }

        #[test]
        fn each_year_has_its_own_dates_and_rules() {
            // The last Sunday of October is the 26th in 2025 and the 25th in 2026.
            let europe = zone("W. Europe Standard Time");
            assert_eq!(at(&europe, (2025, 10, 25), (12, 0)), (120, false));
            assert_eq!(at(&europe, (2026, 10, 25), (12, 0)), (60, false));
            // From 2007 summer time began in March instead of April.
            let eastern = zone("Eastern Standard Time");
            assert_eq!(at(&eastern, (2006, 3, 20), (12, 0)), (-300, false));
            assert_eq!(at(&eastern, (2007, 3, 20), (12, 0)), (-240, false));
        }

        #[test]
        fn a_date_before_the_time_windows_counts_from_has_no_zone() {
            let zone = zone("W. Europe Standard Time");
            assert_eq!(zone.at(&time((1600, 7, 15), (12, 0))), None);
            // The last second of 1600.
            assert_eq!(zone.offset_at(moment(-11_644_473_601)), None);
            assert_eq!(zone.offset_at(moment(i64::MAX)), None);
        }

        #[test]
        fn the_offset_at_a_moment_is_that_of_its_side_of_the_clock_change() {
            let around = |zone: &Zone, change: i64| {
                [change - 60, change + 60].map(|time| zone.offset_at(moment(time)))
            };
            let europe = zone("W. Europe Standard Time");
            // 2026-03-29 and 2026-10-25, both at 01:00 UTC.
            assert_eq!(around(&europe, 1_774_746_000), [Some(60), Some(120)]);
            assert_eq!(around(&europe, 1_792_890_000), [Some(120), Some(60)]);
            // 2007-03-11 07:00 UTC; the year before, the change came in April.
            let eastern = zone("Eastern Standard Time");
            assert_eq!(around(&eastern, 1_173_596_400), [Some(-300), Some(-240)]);
            assert_eq!(eastern.offset_at(moment(1_142_856_000)), Some(-300));
        }

        #[test]
        fn the_computers_own_zone_is_known() {
            let zone = computer_zone();
            let at_local = (zone.at_local)(&time((2026, 7, 15), (12, 0))).unwrap();
            assert!(
                (-14 * 60..=14 * 60).contains(&at_local.minutes),
                "{} minutes",
                at_local.minutes
            );
            // 2026-07-15 12:00 in that zone.
            let noon = 1_784_116_800 - i64::from(at_local.minutes) * 60;
            let noon = GpxTime {
                seconds: noon,
                nanos: 0,
            };
            assert_eq!((zone.offset_at)(noon), Some(at_local.minutes));
        }
    }
}
