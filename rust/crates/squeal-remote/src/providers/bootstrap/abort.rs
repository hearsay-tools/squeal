use crate::provider::MachineResult;
use std::{
    fmt,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Debug)]
pub struct BootstrapAborted(pub String);
impl fmt::Display for BootstrapAborted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} acquire stopped: the daemon's exit began", self.0)
    }
}
impl std::error::Error for BootstrapAborted {}
pub(super) fn check(cancel: Option<&AtomicBool>) -> MachineResult<()> {
    if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
        return Err(BootstrapAborted("remote".into()).into());
    }
    Ok(())
}
