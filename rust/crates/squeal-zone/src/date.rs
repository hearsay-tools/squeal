//! The calendar, and JavaScript's `Date` over a [`Zone`]: `TimeClip`, and
//! `new Date(year, month, day, hours, minutes, seconds)` read back with `getDate`, `getMonth`.

use crate::Zone;

const DAY_MS: f64 = 86_400_000.0;

/// Days since 1970-01-01 of a proleptic Gregorian date, `month` 1 to 12 (Howard Hinnant's
/// `days_from_civil`).
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The year, month (1 to 12) and day of a day since 1970-01-01.
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// `new Date(at).getTime()` (`TimeClip`): `None` for an invalid date, past ±8.64e15 ms or not
/// finite; else `at` truncated toward zero, `-0` as `+0`.
pub fn time_value(at: f64) -> Option<f64> {
    if !at.is_finite() || at.abs() > 8.64e15 {
        return None;
    }
    Some(at.trunc() + 0.0)
}

/// `new Date(year, month, day, hours, minutes, seconds)` then `getDate()`, `getMonth()`: the
/// epoch milliseconds, with the local day of the month and month (0 to 11) of the result. A
/// year from 0 to 99 is 1900 plus it, as ECMAScript reads two-digit years. A local time the zone
/// skips (a gap) takes the offset before the change, and one it repeats takes the earlier
/// instant: ECMAScript's `UTC(t)`, which V8 asks of ICU with `UCAL_TZ_LOCAL_FORMER` for both.
pub fn local_time_ms(zone: &dyn Zone, fields: [f64; 6]) -> (f64, f64, f64) {
    let [year, month, day, hours, minutes, seconds] = fields;
    let year = if (0.0..=99.0).contains(&year.trunc()) {
        1900.0 + year.trunc()
    } else {
        year
    };
    let days = make_day(year, month, day);
    let local = days * DAY_MS + hours * 3_600_000.0 + minutes * 60_000.0 + seconds * 1000.0;
    let epoch = utc_of_local(zone, local);
    let (_, local_month, local_day) =
        civil_from_days_f64((epoch + zone.offset_ms(epoch)).div_euclid(DAY_MS));
    (epoch, local_day, local_month)
}

/// ECMAScript `UTC(t)`: of the instants whose local time is `t`, the earliest; in a gap, `t`
/// less the offset before it. One change per day either side is assumed, as every zone has.
pub fn utc_of_local(zone: &dyn Zone, local: f64) -> f64 {
    let before = zone.offset_ms(local - DAY_MS);
    let after = zone.offset_ms(local + DAY_MS);
    let fits = |offset: f64| {
        let instant = local - offset;
        (zone.offset_ms(instant) == offset).then_some(instant)
    };
    match (fits(before), fits(after)) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => local - before,
    }
}

/// `MakeDay(year, month, date)`: days since the epoch, over doubles as ECMAScript computes it.
fn make_day(year: f64, month: f64, date: f64) -> f64 {
    let year = year + (month / 12.0).floor();
    let month = month.rem_euclid(12.0);
    days_from_civil_f64(year, month + 1.0) + date - 1.0
}

/// Days since 1970-01-01 of the first of `month` (1 to 12) in `year`.
fn days_from_civil_f64(year: f64, month: f64) -> f64 {
    let y = if month <= 2.0 { year - 1.0 } else { year };
    let era = (y / 400.0).floor();
    let yoe = y - era * 400.0;
    let mp = (month + 9.0) % 12.0;
    let doy = ((153.0 * mp + 2.0) / 5.0).floor();
    let doe = yoe * 365.0 + (yoe / 4.0).floor() - (yoe / 100.0).floor() + doy;
    era * 146_097.0 + doe - 719_468.0
}

/// The year, month (0 to 11) and day of the month of a day since the epoch.
fn civil_from_days_f64(days: f64) -> (f64, f64, f64) {
    let z = days + 719_468.0;
    let era = (z / 146_097.0).floor();
    let doe = z - era * 146_097.0;
    let yoe = ((doe - (doe / 1460.0).floor() + (doe / 36_524.0).floor()
        - (doe / 146_096.0).floor())
        / 365.0)
        .floor();
    let doy = doe - (365.0 * yoe + (yoe / 4.0).floor() - (yoe / 100.0).floor());
    let mp = ((5.0 * doy + 2.0) / 153.0).floor();
    let day = doy - ((153.0 * mp + 2.0) / 5.0).floor() + 1.0;
    let month = if mp < 10.0 { mp + 3.0 } else { mp - 9.0 };
    let year = yoe + era * 400.0 + if month <= 2.0 { 1.0 } else { 0.0 };
    (year, month - 1.0, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Offset;

    /// Europe/Warsaw in 2026: +1, +2 from 2026-03-29T01:00Z, +1 from 2026-10-25T01:00Z.
    struct Warsaw;
    impl Zone for Warsaw {
        fn offset_ms(&self, t: f64) -> f64 {
            if (1_774_746_000_000.0..1_792_890_000_000.0).contains(&t) {
                7_200_000.0
            } else {
                3_600_000.0
            }
        }
    }

    #[test]
    fn the_calendar_round_trips() {
        for days in [-719_468, -1, 0, 1, 20_000, 2_932_896] {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
        assert_eq!(civil_from_days(0), (1970, 1, 1));
    }

    #[test]
    fn agrees_with_v8_in_utc() {
        let utc = Offset(0.0);
        let (t, day, month) = local_time_ms(&utc, [2026.0, 9.0, 21.0, 9.0, 40.0, 7.0]);
        assert_eq!(t, 1_792_575_607_000.0);
        assert_eq!((day, month), (21.0, 9.0));
        // February 30 is March 2; two-digit years are 19xx.
        let (_, day, month) = local_time_ms(&utc, [2026.0, 1.0, 30.0, 1.0, 0.0, 0.0]);
        assert_eq!((day, month), (2.0, 2.0));
        assert_eq!(
            local_time_ms(&utc, [26.0, 0.0, 1.0, 0.0, 0.0, 0.0]).0,
            -1_388_534_400_000.0
        );
    }

    #[test]
    fn a_gap_takes_the_offset_before_and_an_overlap_the_earlier_instant() {
        // Node, TZ=Europe/Warsaw: `new Date(2026, 2, 29, 2, 30)` is 01:30Z,
        // `new Date(2026, 9, 25, 2, 30)` is 00:30Z, `new Date(2026, 1, 30, 1)` is 2026-03-02.
        let at = |fields| local_time_ms(&Warsaw, fields).0;
        assert_eq!(at([2026.0, 2.0, 29.0, 2.0, 30.0, 0.0]), 1_774_747_800_000.0);
        assert_eq!(at([2026.0, 9.0, 25.0, 2.0, 30.0, 0.0]), 1_792_888_200_000.0);
        assert_eq!(at([2026.0, 1.0, 30.0, 1.0, 0.0, 0.0]), 1_772_409_600_000.0);
    }
}
