//! `new Date(year, month, day, hours, minutes, seconds)` in the local time zone, as `darwin.ts`'s
//! `localTime` builds a `ps` start (`lstart`) and checks its day and month.
//!
//! The zone is injected ([`Zone`]): the golden cases record the zone each case ran in, and the
//! machine's is [`LocalZone`], the C library's `localtime_r`, which reads the same `TZ` and
//! `/etc/localtime` as Node. A local time a zone skips (a daylight-saving gap) takes the offset
//! before the change, and one it repeats takes the earlier instant: ECMAScript's `UTC(t)`, which
//! V8 implements with ICU's `UCAL_TZ_LOCAL_FORMER` for both.

const DAY_MS: f64 = 86_400_000.0;

/// A time zone: its offset from UTC at an instant, in milliseconds (`+3_600_000` for UTC+1).
pub trait Zone {
    fn offset_ms(&self, epoch_ms: f64) -> f64;
}

/// The machine's zone, through `localtime_r`.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalZone;

// POSIX `tzset`, which the `libc` crate does not bind.
#[cfg(unix)]
#[allow(unsafe_code)] // A declaration of one C library function without arguments.
unsafe extern "C" {
    fn tzset();
}

#[cfg(unix)]
impl Zone for LocalZone {
    #[allow(unsafe_code)] // `tzset`, and `localtime_r` filling a struct this function owns.
    fn offset_ms(&self, epoch_ms: f64) -> f64 {
        static TZSET: std::sync::Once = std::sync::Once::new();
        // SAFETY: `tzset` reads `TZ` and the zone files into the C library's own state, once,
        // as POSIX asks before `localtime_r`, which need not read them itself.
        TZSET.call_once(|| unsafe { tzset() });
        let seconds = (epoch_ms / 1000.0).floor() as libc::time_t;
        // SAFETY: `tm` is plain old data; zeroed is a valid value, and the call only writes it.
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        // SAFETY: both pointers are valid for the call; `localtime_r` is the reentrant form.
        let read = unsafe { libc::localtime_r(&seconds, &mut tm) };
        if read.is_null() {
            return 0.0;
        }
        tm.tm_gmtoff as f64 * 1000.0
    }
}

/// `new Date(year, month, day, hours, minutes, seconds)` then `getDate()`, `getMonth()`: the
/// epoch milliseconds, with the local day of the month and month (0 to 11) of the result. A
/// year from 0 to 99 is 1900 plus it, as ECMAScript reads two-digit years.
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
        civil_from_days((epoch + zone.offset_ms(epoch)).div_euclid(DAY_MS));
    (epoch, local_day, local_month)
}

/// ECMAScript `UTC(t)`: of the instants whose local time is `t`, the earliest; in a gap, `t`
/// less the offset before it. One change per day either side is assumed, as every zone has.
fn utc_of_local(zone: &dyn Zone, local: f64) -> f64 {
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

/// `MakeDay(year, month, date)`: days since the epoch.
fn make_day(year: f64, month: f64, date: f64) -> f64 {
    let year = year + (month / 12.0).floor();
    let month = month.rem_euclid(12.0);
    days_from_civil(year, month + 1.0) + date - 1.0
}

/// Days since 1970-01-01 of the first of `month` (1 to 12) in `year` (proleptic Gregorian).
fn days_from_civil(year: f64, month: f64) -> f64 {
    let y = if month <= 2.0 { year - 1.0 } else { year };
    let era = (y / 400.0).floor();
    let yoe = y - era * 400.0;
    let mp = (month + 9.0) % 12.0;
    let doy = (153.0 * mp + 2.0) / 5.0;
    let doy = doy.floor();
    let doe = yoe * 365.0 + (yoe / 4.0).floor() - (yoe / 100.0).floor() + doy;
    era * 146_097.0 + doe - 719_468.0
}

/// The year, month (0 to 11) and day of the month of a day since the epoch.
fn civil_from_days(days: f64) -> (f64, f64, f64) {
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

    struct Fixed(f64);
    impl Zone for Fixed {
        fn offset_ms(&self, _: f64) -> f64 {
            self.0
        }
    }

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
    fn agrees_with_v8_in_utc() {
        let (t, day, month) = local_time_ms(&Fixed(0.0), [2026.0, 9.0, 21.0, 9.0, 40.0, 7.0]);
        assert_eq!(t, 1_792_575_607_000.0);
        assert_eq!((day, month), (21.0, 9.0));
        // February 30 is March 2; two-digit years are 19xx.
        let (_, day, month) = local_time_ms(&Fixed(0.0), [2026.0, 1.0, 30.0, 1.0, 0.0, 0.0]);
        assert_eq!((day, month), (2.0, 2.0));
        assert_eq!(
            local_time_ms(&Fixed(0.0), [26.0, 0.0, 1.0, 0.0, 0.0, 0.0]).0,
            -1_388_534_400_000.0
        );
    }

    #[test]
    fn a_gap_takes_the_offset_before_and_an_overlap_the_earlier_instant() {
        // Node, TZ=Europe/Warsaw: `new Date(2026, 2, 29, 2, 30)` is 01:30Z,
        // `new Date(2026, 9, 25, 2, 30)` is 00:30Z, `new Date(2026, 1, 30, 1)` is 2026-03-02.
        assert_eq!(
            local_time_ms(&Warsaw, [2026.0, 2.0, 29.0, 2.0, 30.0, 0.0]).0,
            1_774_747_800_000.0
        );
        assert_eq!(
            local_time_ms(&Warsaw, [2026.0, 9.0, 25.0, 2.0, 30.0, 0.0]).0,
            1_792_888_200_000.0
        );
        assert_eq!(
            local_time_ms(&Warsaw, [2026.0, 1.0, 30.0, 1.0, 0.0, 0.0]).0,
            1_772_409_600_000.0
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_local_zone_reads_an_offset() {
        let offset = LocalZone.offset_ms(1_792_575_607_000.0);
        assert!(offset.abs() <= 14.0 * 3_600_000.0);
    }
}
