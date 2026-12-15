//! The static provider has no lifecycle side effects (026 D7.1).
use super::config::{argument_list, recorded_places, recorded_target, string};
use crate::{connect::slot_tree_dir, provider::*};
use squeal_json::Object;
use squeal_worktree::WorktreeEnv;
use std::sync::atomic::AtomicBool;

pub struct SshProvider;
struct Machine {
    target: SshTarget,
    places: RemotePlaces,
}
impl RemoteMachineProvider for SshProvider {
    fn traits(&self) -> &ProviderTraits {
        provider_of("ssh").unwrap()
    }
    fn acquire(&self, r: &MachineRequest<'_>, c: &Object) -> MachineResult<Box<dyn RemoteMachine>> {
        (self.traits().validate)(c)?;
        let cache = string(c, "cache").unwrap();
        Ok(Box::new(Machine {
            target: SshTarget {
                destination: string(c, "target").unwrap().into(),
                args: c
                    .get("args")
                    .and_then(|v| argument_list(v, false))
                    .unwrap_or_default(),
                env: Some(r.env.vars().clone()),
                ssh: None,
            },
            places: RemotePlaces {
                node: string(c, "node").unwrap().into(),
                cache: cache.into(),
                tree: r
                    .slot_index
                    .map(|slot| slot_tree_dir(cache, r.repository_key, slot)),
            },
        }))
    }
    fn reattach(&self, r: &MachineRecord, _: &Object, env: &WorktreeEnv) -> Box<dyn RemoteMachine> {
        Box::new(Machine {
            target: recorded_target(r, Some(env)),
            places: recorded_places(r),
        })
    }
}
impl RemoteMachine for Machine {
    fn id(&self) -> &str {
        &self.target.destination
    }
    fn provider(&self) -> &str {
        "ssh"
    }
    fn ssh(&self) -> &SshTarget {
        &self.target
    }
    fn places(&self) -> &RemotePlaces {
        &self.places
    }
    fn capabilities(&self) -> MachineCapabilities {
        STATIC_CAPABILITIES
    }
    fn wake(&mut self, _: Option<&AtomicBool>) -> MachineResult<Option<SshTarget>> {
        Ok(None)
    }
    fn sleep(&mut self) -> MachineResult<()> {
        Ok(())
    }
    fn release(&mut self, _: ReleaseReason, _: Option<&AtomicBool>) -> MachineResult<()> {
        Ok(())
    }
}
