use super::{Scratch, remove};
use crate::{
    consumers::Pin,
    lifecycle::{Fence, Scope},
    socket::Refusal,
};
use std::time::Instant;

/// Live Fence::departed hook. Attempt every committed departure under the
/// lifecycle owner's exclusion. Startup sweeps deliberately do not call it.
pub fn departed(scratch: &Scratch, pins: &[Pin]) -> Result<(), Refusal> {
    let mut result = Ok(());
    for pin in pins {
        if remove(scratch, pin.key()).is_err() {
            result = Err(Refusal::Failed);
        }
    }
    result
}

/// Only for the offline lifetime owner. No engine authority to drain or enroll.
pub struct Offline<'a>(pub &'a Scratch);

impl Fence for Offline<'_> {
    fn revoke_and_drain(&mut self, _: Scope<'_>, _: Instant) -> Result<(), Refusal> {
        Ok(())
    }

    fn bind(&mut self, _: &Pin) -> Result<(), Refusal> {
        Ok(())
    }

    fn departed(&mut self, pins: &[Pin]) -> Result<(), Refusal> {
        departed(self.0, pins)
    }
}
