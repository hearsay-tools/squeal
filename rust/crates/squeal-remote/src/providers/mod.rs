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
