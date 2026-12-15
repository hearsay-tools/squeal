use crate::{
    provider::*,
    providers::config::{recorded_places, recorded_target},
};
use std::sync::atomic::AtomicBool;
struct Unusable {
    provider: String,
    id: String,
    target: SshTarget,
    places: RemotePlaces,
    caps: MachineCapabilities,
    why: String,
}
impl RemoteMachine for Unusable {
    fn id(&self) -> &str {
        &self.id
    }
    fn provider(&self) -> &str {
        &self.provider
    }
    fn ssh(&self) -> &SshTarget {
        &self.target
    }
    fn places(&self) -> &RemotePlaces {
        &self.places
    }
    fn capabilities(&self) -> MachineCapabilities {
        self.caps
    }
    fn wake(&mut self, _: Option<&AtomicBool>) -> MachineResult<Option<SshTarget>> {
        Err(self.why.clone().into())
    }
    fn sleep(&mut self) -> MachineResult<()> {
        Err(self.why.clone().into())
    }
    fn release(&mut self, _: ReleaseReason, _: Option<&AtomicBool>) -> MachineResult<()> {
        Err(self.why.clone().into())
    }
}
pub fn unusable(
    provider: &str,
    record: &MachineRecord,
    why: impl Into<String>,
) -> Box<dyn RemoteMachine> {
    Box::new(Unusable {
        provider: provider.into(),
        id: record.id.to_string_lossy().into_owned(),
        target: recorded_target(record, None),
        places: recorded_places(record),
        caps: record.capabilities,
        why: why.into(),
    })
}
