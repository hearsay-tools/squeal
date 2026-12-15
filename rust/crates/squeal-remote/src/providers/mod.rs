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

/// Diagnostic order is part of the provider lookup contract (026 D6.3).
pub const PROVIDER_KINDS: &[&str] = &["ssh", "command", "agent37", "proxmox"];

pub fn provider_of(kind: &str) -> Option<&'static dyn RemoteMachineProvider> {
    match kind {
        "ssh" => Some(&ssh::SshProvider),
        "command" => Some(&command::CommandProvider),
        "agent37" => Some(&agent37::Agent37Provider),
        "proxmox" => Some(&proxmox::ProxmoxProvider),
        _ => None,
    }
}
