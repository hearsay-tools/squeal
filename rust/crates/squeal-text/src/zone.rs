//! Clock texts in a time zone, as `Date#getHours` reads them (row 032-17).
//!
//! TypeScript formats a local clock with `Date#getHours`, `getMinutes` and `getSeconds`, so its
//! text depends on the `TZ` variable and `/etc/localtime`. Every text helper here takes the zone
//! as a [`Zone`]: [`Local`] in production, which asks the C library's `localtime_r` (the same
//! `TZ` and `/etc/localtime`), and [`Offset`] or a recorded zone in tests.

use crate::js::{js_floor, pad2};

/// A time zone: the offset of local time from UTC at an instant.
pub trait Zone {
    /// Local time minus UTC, in milliseconds, at `t`, a time value (whole milliseconds since the
    /// epoch, within ±8.64e15, as [`time_value`] gives it).
    fn offset_ms(&self, t: f64) -> f64;
}

/// One fixed offset from UTC, in milliseconds; `Offset(0.0)` is UTC.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Offset(pub f64);

impl Zone for Offset {
    fn offset_ms(&self, _t: f64) -> f64 {
        self.0
    }
}

/// UTC, as `getUTCHours` reads it.
pub const UTC: Offset = Offset(0.0);

/// The host's zone, as Node reads it: `localtime_r` from `TZ` and `/etc/localtime`. An unknown
/// `TZ` name and an empty one read UTC in both (the child-process test in `tests/zone.rs`
/// compares them). Where `localtime_r` cannot convert the instant, UTC.
#[derive(Debug, Clone, Copy, Default)]
pub struct Local;

#[cfg(unix)]
impl Zone for Local {
    fn offset_ms(&self, t: f64) -> f64 {
        sys::gmtoff((t / 1000.0).floor() as i64).map_or(0.0, |s| s as f64 * 1000.0)
    }
}

#[cfg(unix)]
mod sys {
    use std::sync::Once;

    static TZSET: Once = Once::new();

    // POSIX's `tzset`, which the `libc` crate does not declare.
    #[allow(unsafe_code)] // A declaration of a C library function without arguments.
    unsafe extern "C" {
        fn tzset();
    }

    /// `tm_gmtoff` of `localtime_r(seconds)`, in seconds; `None` where it fails.
    #[allow(unsafe_code)] // Two libc calls: `tzset` without arguments, `localtime_r` filling a struct this function owns.
    pub fn gmtoff(seconds: i64) -> Option<i64> {
        // POSIX does not require `localtime_r` to read `TZ`; `tzset` does.
        TZSET.call_once(|| unsafe { tzset() });
        let t = libc::time_t::try_from(seconds).ok()?;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        let done = unsafe { libc::localtime_r(&t, &mut tm) };
        if done.is_null() {
            return None;
        }
        // `c_long` is `i64` on every 64-bit target and `i32` on a 32-bit one.
        #[allow(clippy::useless_conversion)]
        Some(i64::from(tm.tm_gmtoff))
    }
}

/// `new Date(at).getTime()` (`TimeClip`): `None` for an invalid date, past ±8.64e15 ms or not
/// finite; else `at` truncated toward zero, `-0` as `+0`.
pub fn time_value(at: f64) -> Option<f64> {
    if !at.is_finite() || at.abs() > 8.64e15 {
        return None;
    }
    Some(at.trunc() + 0.0)
}

/// The hours, minutes and seconds `getHours`, `getMinutes`, `getSeconds` give at `at` in `zone`;
/// `NaN` each for an invalid date. The zone is asked only for a valid one.
fn clock(at: f64, zone: &dyn Zone) -> [f64; 3] {
    let Some(t) = time_value(at) else {
        return [f64::NAN; 3];
    };
    let local = t + zone.offset_ms(t);
    let part = |unit: f64, of: f64| js_floor(local / unit).rem_euclid(of);
    [
        part(3_600_000.0, 24.0),
        part(60_000.0, 60.0),
        part(1000.0, 60.0),
    ]
}

/// `timeText(at)`: `HH:MM:SS` in `zone` (`src/core/text.ts`).
pub fn time_text(at: f64, zone: &dyn Zone) -> String {
    let [h, m, s] = clock(at, zone);
    format!("{}:{}:{}", pad2(h), pad2(m), pad2(s))
}

/// `utcTimeText(at)`: `HH:MM:SS UTC` (`src/core/text.ts`).
pub fn utc_time_text(at: f64) -> String {
    format!("{} UTC", time_text(at, &UTC))
}

/// `clockText(at)`: `HH:MM` in `zone` (`src/core/state/slow-text.ts`).
pub fn clock_text(at: f64, zone: &dyn Zone) -> String {
    let [h, m, _] = clock(at, zone);
    format!("{}:{}", pad2(h), pad2(m))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invalid_date_reads_nan_without_asking_the_zone() {
        struct Never;
        impl Zone for Never {
            fn offset_ms(&self, _t: f64) -> f64 {
                panic!("asked")
            }
        }
        assert_eq!(time_text(8.64e15 + 1.0, &Never), "NaN:NaN:NaN");
        assert_eq!(clock_text(f64::NAN, &Never), "NaN:NaN");
    }

    #[test]
    fn a_negative_instant_reads_the_day_before() {
        assert_eq!(time_text(-1.0, &UTC), "23:59:59");
        assert_eq!(time_text(-0.5, &UTC), "00:00:00");
        assert_eq!(clock_text(0.0, &Offset(-12_652_000.0)), "20:29");
    }
}
