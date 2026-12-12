//! `new Date(ms).toISOString()` (ECMA-262 `Date.prototype.toISOString`), always in UTC: the one
//! port for the crates that print an instant as ISO text (spec 032, row 032-19).

use crate::date::time_value;

/// JavaScript's `RangeError: Invalid time value`, thrown for a time value `TimeClip` makes `NaN`:
/// not finite, or beyond ±8.64e15 ms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTime;

impl std::fmt::Display for InvalidTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RangeError: Invalid time value")
    }
}

impl std::error::Error for InvalidTime {}

/// The ISO text of the time value `ms` after `TimeClip` (truncated toward zero):
/// `YYYY-MM-DDTHH:mm:ss.sssZ`, the year as `±YYYYYY` outside 0 to 9999.
pub fn iso_string(ms: f64) -> Result<String, InvalidTime> {
    let t = time_value(ms).ok_or(InvalidTime)?;
    // Within ±8.64e15 the truncated value is an exact integer.
    #[allow(clippy::cast_possible_truncation)]
    let t = t as i64;
    let day = t.div_euclid(86_400_000);
    let in_day = t.rem_euclid(86_400_000);
    let (year, month, date) = civil_from_days(day);
    let (h, m, s, milli) = (
        in_day / 3_600_000,
        in_day / 60_000 % 60,
        in_day / 1000 % 60,
        in_day % 1000,
    );
    let year = if (0..=9999).contains(&year) {
        format!("{year:04}")
    } else if year < 0 {
        format!("-{:06}", -year)
    } else {
        format!("+{year:06}")
    };
    Ok(format!(
        "{year}-{month:02}-{date:02}T{h:02}:{m:02}:{s:02}.{milli:03}Z"
    ))
}

/// The proleptic Gregorian date of `days` since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::{InvalidTime, iso_string};

    /// Each pair as Node 26 prints `new Date(ms).toISOString()`.
    #[test]
    fn as_javascript_prints_it() {
        let cases = [
            (0.0, "1970-01-01T00:00:00.000Z"),
            (1_765_402_400_000.0, "2025-12-10T21:33:20.000Z"),
            (-1.5, "1969-12-31T23:59:59.999Z"),
            (-0.5, "1970-01-01T00:00:00.000Z"),
            (0.9, "1970-01-01T00:00:00.000Z"),
            (8.64e15, "+275760-09-13T00:00:00.000Z"),
            (-8.64e15, "-271821-04-20T00:00:00.000Z"),
            (-62_198_755_200_000.0, "-000001-01-01T00:00:00.000Z"),
            (-62_167_219_200_001.0, "-000001-12-31T23:59:59.999Z"),
            (253_402_300_800_000.0, "+010000-01-01T00:00:00.000Z"),
        ];
        for (ms, text) in cases {
            assert_eq!(iso_string(ms).as_deref(), Ok(text), "{ms}");
        }
    }

    #[test]
    fn an_invalid_time_is_a_range_error() {
        for ms in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            8.64e15 + 1.0,
            -8.64e15 - 1.0,
        ] {
            assert_eq!(iso_string(ms), Err(InvalidTime), "{ms}");
        }
        assert_eq!(InvalidTime.to_string(), "RangeError: Invalid time value");
    }
}
