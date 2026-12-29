//! 032-1136. A second timed rest for the same reason at one key gets a single
//! late retry. The refused path may be ignored and a build may still be writing.

/// Why a completed run at unchanged inputs could not be saved. Temporary
/// names can differ on every run: compare causes, not diagnostic strings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RestCause {
    ChangedInputs,
    NewReads,
    LeftFiles,
}

/// The scheduler and the message written before its acknowledgement must agree.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Retry {
    #[default]
    Ordinary,
    First(RestCause),
    InAnHour(RestCause),
    OnRequest,
}

impl Retry {
    pub fn after(self, cause: Option<RestCause>) -> Self {
        match (self, cause) {
            (_, None) => Self::Ordinary,
            (Self::First(before), Some(now)) if before == now => Self::InAnHour(now),
            (Self::InAnHour(before), Some(now)) if before == now => Self::OnRequest,
            (_, Some(now)) => Self::First(now),
        }
    }
}
