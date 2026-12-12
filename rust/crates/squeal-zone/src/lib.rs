//! Local time as Node's `Date` reads it (spec 032, rows 032-17 and 032-18; review Wave 3 B3,
//! N1). One home for the zone the status texts (`squeal-text`) and `ps` (`squeal-ps`) read.
//!
//! [`Zone`] answers the offset of local time at an instant; [`Local`] is the host's, resolved
//! from `TZ` and `/etc/localtime` as ICU resolves it for V8 ([`icu`]), and read from the host's
//! TZif files ([`tzif`], [`posix`]). Tests inject a recorded or fixed zone ([`Offset`]).
//! [`date`] holds the inverse: local fields to an instant, as `new Date(y, m, d, h, mi, s)`.
//!
//! No C library call and no process-environment change: `TZ` is read once, as Node reads it
//! at start.

pub mod date;
pub mod icu;
pub mod iso;
pub mod posix;
pub mod tzif;

use std::sync::OnceLock;

pub use date::{local_time_ms, time_value, utc_of_local};

/// A time zone: the offset of local time from UTC at an instant.
pub trait Zone {
    /// Local time minus UTC, in milliseconds (`+3_600_000` for UTC+1), at `t`, milliseconds
    /// since the epoch.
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

/// The host's zone, as Node reads it: `TZ` (read once) resolved as ICU resolves it, else
/// `/etc/localtime`, over the host's TZif files. `NOTES.md` states the rule and its limits.
#[derive(Debug, Clone, Copy, Default)]
pub struct Local;

fn host() -> &'static icu::HostZone {
    static HOST: OnceLock<icu::HostZone> = OnceLock::new();
    HOST.get_or_init(|| {
        let tz = std::env::var_os("TZ");
        let tz = tz.as_ref().map(|t| t.as_encoded_bytes());
        icu::resolve(tz, &icu::Files::host())
    })
}

impl Zone for Local {
    fn offset_ms(&self, t: f64) -> f64 {
        let seconds = (t / 1000.0).floor() as i64;
        host().offset_at(seconds) as f64 * 1000.0
    }
}
