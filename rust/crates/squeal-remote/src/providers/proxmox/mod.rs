//! Proxmox VE remote provider (row 032-298).
mod config;
mod peer_text;
mod tls;
pub use config::{GuestType, ProxmoxSettings, ProxmoxTiming};
pub use peer_text::ProxmoxError;
pub use tls::ProxmoxApi;

pub const PROXMOX: &str = "proxmox";
