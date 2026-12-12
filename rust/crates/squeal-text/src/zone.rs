//! Clock texts in a time zone, as `Date#getHours` reads them (row 032-17).
//!
//! TypeScript formats a local clock with `Date#getHours`, `getMinutes` and `getSeconds`, so its
//! text depends on `TZ` and `/etc/localtime`. Every text helper here takes the zone as a
//! [`Zone`]: [`Local`] in production, `squeal-zone`'s resolution of `TZ` as ICU does it for
//! Node (review Wave 3 B3), and [`Offset`] or a recorded zone in tests.

use crate::js::{js_floor, pad2};

pub use squeal_zone::{Local, Offset, UTC, Zone, time_value};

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
