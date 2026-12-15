//! A TLS-inspecting proxy can inject a credential we never knew. Only
//! local classifications, not peer strings, may escape through errors.
use std::{error::Error, fmt};

pub(super) const WITHHELD: &str = "Proxmox's text is withheld on proxied calls";
pub(super) const TASK: &str = "{upid}";
pub(super) fn classify(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    [
        "already exists",
        "is locked",
        "can't lock file",
        "not running",
    ]
    .into_iter()
    .filter(|s| lower.contains(s))
    .collect::<Vec<_>>()
    .join("; ")
}
#[derive(Debug)]
pub struct ProxmoxError {
    pub method: String,
    pub path: String,
    pub status: u16,
    pub reason: String,
    pub via: Option<String>,
}
impl Error for ProxmoxError {}
impl fmt::Display for ProxmoxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Proxmox {} {} answered {}",
            self.method, self.path, self.status
        )?;
        if let Some(via) = &self.via {
            write!(f, " through proxy {via}; {WITHHELD}")?;
            if !self.reason.is_empty() {
                write!(f, " ({})", self.reason)?;
            }
        } else if !self.reason.is_empty() {
            write!(f, ": {}", self.reason)?;
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct ProxmoxTaskError {
    pub upid: String,
    pub exitstatus: String,
    pub log_tail: Vec<String>,
}
impl Error for ProxmoxTaskError {}
impl fmt::Display for ProxmoxTaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Proxmox task {} failed: {}", self.upid, self.exitstatus)?;
        for line in &self.log_tail {
            write!(f, "\n{line}")?;
        }
        Ok(())
    }
}

pub fn is_retryable_race(e: &(dyn Error + 'static)) -> bool {
    let words = if let Some(e) = e.downcast_ref::<ProxmoxError>() {
        classify(&e.reason)
    } else if let Some(e) = e.downcast_ref::<ProxmoxTaskError>() {
        classify(&format!("{}\n{}", e.exitstatus, e.log_tail.join("\n")))
    } else {
        return false;
    };
    !words.is_empty() && words != "not running"
}
