//! Before dispatch a spent deadline means no run. After dispatch it is a timeout.
use super::runner::Evidence;
use squeal_wire::ClientError;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub(crate) enum Stop {
    Budget,
    Setup(String),
}
impl Stop {
    pub fn left(end: Instant) -> Result<Duration, Self> {
        if super::cancel::interrupted() {
            return Err("interrupted".into());
        }
        end.checked_duration_since(Instant::now())
            .ok_or(Self::Budget)
    }
    pub fn evidence(&self) -> Evidence {
        match self {
            Self::Budget => Evidence {
                waiting: true,
                ..Evidence::unknown("not run (budget)")
            },
            Self::Setup(e) => Evidence::unknown(e),
        }
    }
    pub fn message(self) -> String {
        match self {
            Self::Budget => "budget".into(),
            Self::Setup(e) => e,
        }
    }
}
impl From<ClientError> for Stop {
    fn from(e: ClientError) -> Self {
        match e {
            ClientError::Lost {
                timed_out: true, ..
            } => Self::Budget,
            _ => Self::Setup(e.to_string()),
        }
    }
}
impl From<String> for Stop {
    fn from(s: String) -> Self {
        Self::Setup(s)
    }
}
impl From<&str> for Stop {
    fn from(s: &str) -> Self {
        Self::Setup(s.into())
    }
}
impl From<std::io::Error> for Stop {
    fn from(e: std::io::Error) -> Self {
        Self::Setup(e.to_string())
    }
}
