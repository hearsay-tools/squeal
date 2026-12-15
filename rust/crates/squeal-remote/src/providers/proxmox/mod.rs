//! Proxmox VE (029 D4-D7). Policy and the template digest belong to the
//! settings registry. Only acquisition and lifecycle operations need I/O.
mod acquire;
mod api;
mod config;
mod disk;
mod ip;
mod machine;
mod peer_text;
mod state;
mod task;
mod timing;
mod tls;

pub use config::{GuestType, ProxmoxSettings, ProxmoxTiming};
pub use disk::{root_disk_of, size_gb_of};
pub use ip::pick_ip;
pub use peer_text::{ProxmoxError, ProxmoxTaskError, is_retryable_race};
pub use state::ProxmoxState;
pub use tls::ProxmoxApi;

use crate::{
    provider::{
        MachineRecord, MachineRequest, MachineResult, ProviderTraits, RemoteMachine,
        RemoteMachineProvider, provider_of,
    },
    providers::bootstrap::unusable,
};
use squeal_json::Object;
use squeal_worktree::WorktreeEnv;

pub const PROXMOX: &str = "proxmox";
pub struct ProxmoxProvider;
struct Timed(ProxmoxTiming);
impl ProxmoxProvider {
    pub fn with_timing(timing: ProxmoxTiming) -> impl RemoteMachineProvider {
        Timed(timing)
    }
}
impl RemoteMachineProvider for ProxmoxProvider {
    fn traits(&self) -> &ProviderTraits {
        provider_of(PROXMOX).unwrap()
    }
    fn acquire(&self, r: &MachineRequest<'_>, c: &Object) -> MachineResult<Box<dyn RemoteMachine>> {
        Self::with_timing(Default::default()).acquire(r, c)
    }
    fn reattach(&self, r: &MachineRecord, c: &Object, env: &WorktreeEnv) -> Box<dyn RemoteMachine> {
        Self::with_timing(Default::default()).reattach(r, c, env)
    }
}
impl RemoteMachineProvider for Timed {
    fn traits(&self) -> &ProviderTraits {
        ProxmoxProvider.traits()
    }
    fn acquire(&self, r: &MachineRequest<'_>, c: &Object) -> MachineResult<Box<dyn RemoteMachine>> {
        timing::check(r.cancelled)?;
        let api = ProxmoxApi::with_timing(c, r.env, self.0)?;
        let result = api.acquire(r);
        if result.is_err() {
            timing::check(r.cancelled)?;
        }
        result
    }
    fn reattach(&self, r: &MachineRecord, c: &Object, env: &WorktreeEnv) -> Box<dyn RemoteMachine> {
        let bad = |why: &str| unusable(PROXMOX, r, format!("{}: {why}", r.id.to_string_lossy()));
        let Some(state) = r.state.as_ref().and_then(ProxmoxState::from_value) else {
            return bad("its record names no Proxmox guest");
        };
        match ProxmoxApi::with_timing(c, env, self.0)
            .and_then(|api| machine::reattach(api, state, r))
        {
            Ok(m) => m,
            Err(e) => bad(&e.to_string()),
        }
    }
}
