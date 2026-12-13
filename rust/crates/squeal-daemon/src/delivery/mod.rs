//! Private hook delivery. Project under a reservation, release SQL, then finish the
//! independent side reads. No mutation here, including on an accepted silent handoff.
mod registration;

pub use registration::{Debt, at_stop, debt, registration};

use crate::settlement::Bundle;
use rusqlite::Error;
use squeal_hooks::PiRegistration;
use squeal_json::JsString as J;

fn invalid<T>(_: T) -> Error {
    Error::InvalidQuery
}

/// Even an empty text can require a receipt (Pi retrying a handed clear).
pub struct Prepared {
    pub text: Option<J>,
    pub bundle: Bundle,
    pub vote: bool,
    pub pi: Option<PiRegistration>,
}
