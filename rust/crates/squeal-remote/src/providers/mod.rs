// Existing login profiles can predate the shared Node installer (029 D2.3).
macro_rules! legacy_path_marker {
    () => {
        "agent37"
    };
}
pub mod agent37;
pub mod bootstrap;
pub mod command;
pub mod config;
pub mod hook;
pub mod http;
pub mod proxmox;
pub mod proxy;
pub mod ssh;

use crate::provider::RemoteMachineProvider;

use std::sync::{Arc, OnceLock};

// Both the borrowed lifecycle lookup and prune's owned resolver use one registry.
fn built_ins() -> &'static [Arc<dyn RemoteMachineProvider>] {
    static PROVIDERS: OnceLock<[Arc<dyn RemoteMachineProvider>; 4]> = OnceLock::new();
    PROVIDERS.get_or_init(|| {
        [
            Arc::new(ssh::SshProvider),
            Arc::new(command::CommandProvider),
            Arc::new(agent37::Agent37Provider),
            Arc::new(proxmox::ProxmoxProvider),
        ]
    })
}
/// Diagnostic order is part of the provider lookup contract (026 D6.3).
pub const PROVIDER_KINDS: &[&str] = &["ssh", "command", "agent37", "proxmox"];

fn find(kind: &str) -> Option<&'static Arc<dyn RemoteMachineProvider>> {
    built_ins().iter().find(|p| p.traits().kind == kind)
}
pub fn provider_of(kind: &str) -> Option<&'static dyn RemoteMachineProvider> {
    find(kind).map(Arc::as_ref)
}
pub fn provider_arc(kind: &str) -> Option<Arc<dyn RemoteMachineProvider>> {
    find(kind).cloned()
}
