//! The words of `render-units.ts` the flags' reasons use: `sentenceDuration`, `dateOf` and
//! `NO_BOOT`. The column words are the text form's, out of scope (row 032-23).

use squeal_json::number;

/// `NO_BOOT`.
pub const NO_BOOT: &str = "the boot time cannot be read, so no process has an age";

/// `sentenceDuration(ms)`: `45 s`, `12m`, `3h 05m`.
pub fn sentence_duration(ms: f64) -> String {
    let s = (ms / 1000.0).floor();
    if s < 120.0 {
        return format!("{} s", number(s));
    }
    let m = (s / 60.0).floor();
    if m < 120.0 {
        return format!("{}m", number(m));
    }
    // `String(m % 60).padStart(2, "0")`: `%` keeps the sign and the fraction of `m`, which is
    // a whole number here.
    let rest = number(m % 60.0);
    format!("{}h {rest:0>2}m", number((m / 60.0).floor()))
}

/// `dateOf(ms)`: `YYYY-MM-DD HH:MM UTC`. `Err` holds the message `toISOString` throws for a time
/// it cannot hold (`Invalid time value`), which ends the snapshot as TypeScript's throw does.
pub fn date_of(ms: f64) -> Result<String, String> {
    let iso = squeal_zone::iso::iso_string(ms).map_err(|_| "Invalid time value".to_owned())?;
    // `slice(0, 16)` of ASCII text, then the first `T` as a space.
    let head: String = iso.chars().take(16).collect();
    Ok(format!("{} UTC", head.replacen('T', " ", 1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_as_typescript_writes_them() {
        assert_eq!(sentence_duration(0.0), "0 s");
        assert_eq!(sentence_duration(119_999.0), "119 s");
        assert_eq!(sentence_duration(120_000.0), "2m");
        assert_eq!(sentence_duration(7_199_999.0), "119m");
        assert_eq!(sentence_duration(7_200_000.0), "2h 00m");
        assert_eq!(sentence_duration(11_100_000.0), "3h 05m");
        assert_eq!(sentence_duration(-1.0), "-1 s");
    }

    #[test]
    fn dates_in_utc() {
        assert_eq!(date_of(0.0).unwrap(), "1970-01-01 00:00 UTC");
        assert_eq!(
            date_of(1_792_600_000_123.9).unwrap(),
            "2026-10-21 16:26 UTC"
        );
        assert_eq!(date_of(f64::NAN).unwrap_err(), "Invalid time value");
    }
}
