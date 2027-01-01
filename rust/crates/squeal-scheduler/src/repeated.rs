//! 032-1136. A second timed rest for the same reason at one key starts a
//! longer backoff. The refused path may be ignored and a build may still be writing.

/// Why a completed run at unchanged inputs could not be saved. Temporary
/// names can differ on every run: compare causes, not diagnostic strings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RestCause {
    ChangedInputs,
    NewReads,
    LeftFiles,
    /// Nothing but what the run can have written itself moved the key, and these
    /// names of it (032-1324). The same ones again are no build and no install.
    OwnWrites(u64),
}

/// The scheduler and the message written before its acknowledgement must agree.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Retry {
    #[default]
    Ordinary,
    First(RestCause),
    Hours(RestCause, u8),
}

impl Retry {
    pub fn after(self, cause: Option<RestCause>) -> Self {
        match (self, cause) {
            (_, None) => Self::Ordinary,
            (Self::First(before), Some(now)) if before == now => Self::Hours(now, 1),
            (Self::Hours(before, hours), Some(now)) if before == now => {
                Self::Hours(now, hours.saturating_mul(2).min(24))
            }
            (_, Some(now)) => Self::First(now),
        }
    }
}
