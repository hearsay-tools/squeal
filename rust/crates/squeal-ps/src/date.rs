//! `new Date(year, month, day, hours, minutes, seconds)` in the local time zone, as `darwin.ts`'s
//! `localTime` builds a `ps` start (`lstart`) and checks its day and month: `squeal-zone`'s, the
//! one home of the zone the status texts read too (review Wave 3 B3, N1). The production zone,
//! [`LocalZone`], resolves `TZ` as ICU does for Node; tests inject a recorded [`Zone`].

pub use squeal_zone::Local as LocalZone;
pub use squeal_zone::{Zone, local_time_ms};
