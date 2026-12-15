use super::{GuestType, PROXMOX, ProxmoxApi, api::id_of, tls::encode};
use crate::{
    provider::{MachineGone, MachineResult, SshTarget},
    providers::config::env_value,
    registry::machines_path,
};
use squeal_json::{Value, object};
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct ProxmoxState {
    pub node: String,
    pub vmid: i64,
    pub guest_type: GuestType,
    pub pool: String,
    pub known_hosts_path: PathBuf,
    pub bootstrap: String,
}
impl ProxmoxState {
    pub fn from_value(v: &Value) -> Option<Self> {
        let text = |k: &str| v[k].as_str().filter(|s| !s.is_empty());
        let path = Path::new(text("knownHostsPath")?);
        if !path.is_absolute() || v["vmid"].as_str().is_some() {
            return None;
        }
        Some(Self {
            node: text("node")?.into(),
            vmid: id_of(&v["vmid"]).ok()?,
            guest_type: GuestType::parse(text("guestType")?)?,
            pool: text("pool")?.into(),
            known_hosts_path: path.into(),
            bootstrap: v["bootstrap"].as_str().unwrap_or("").into(),
        })
    }
    pub fn value(&self) -> Value {
        object! {
            "node" => &self.node, "vmid" => self.vmid, "guestType" => self.guest_type.as_str(),
            "pool" => &self.pool, "knownHostsPath" => self.known_hosts_path.to_string_lossy().as_ref(),
            "bootstrap" => &self.bootstrap,
        }
    }
    pub fn id(&self) -> String {
        format!("{PROXMOX}:{}:{}:{}", self.node, self.guest_type, self.vmid)
    }
    pub(super) fn path(&self) -> String {
        format!(
            "/nodes/{}/{}/{}",
            encode(&self.node),
            self.guest_type,
            self.vmid
        )
    }
    pub(super) fn gone(&self) -> MachineGone {
        MachineGone(format!(
            "Proxmox guest {} is gone (deleted, or no longer in pool \"{}\")",
            self.id(),
            self.pool
        ))
    }
    fn hosts_dir(&self) -> Option<&Path> {
        self.known_hosts_path
            .parent()
            .filter(|d| d.ends_with("known-hosts"))
    }
    pub(super) fn forget_keys(&self) -> MachineResult<()> {
        if self.hosts_dir().is_some()
            && let Err(e) = fs::remove_file(&self.known_hosts_path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            return Err(e.into());
        }
        Ok(())
    }
}
fn ensure(dir: &Path) -> MachineResult<()> {
    Ok(fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?)
}
impl ProxmoxApi {
    pub fn guest(&self, vmid: i64) -> MachineResult<ProxmoxState> {
        let s = &self.settings;
        let dir = machines_path(
            env_value(&self.env, "XDG_STATE_HOME").map(Path::new),
            self.env.home(),
        )
        .with_file_name("known-hosts");
        ensure(&dir)?;
        let mut state = ProxmoxState {
            node: s.pve_node.clone(),
            guest_type: s.guest_type,
            vmid,
            pool: s.pool.clone(),
            known_hosts_path: dir,
            bootstrap: s.bootstrap.clone(),
        };
        let file = state.id().replace(
            |c: char| !c.is_ascii_alphanumeric() && !"._-".contains(c),
            "_",
        );
        state.known_hosts_path.push(file);
        Ok(state)
    }
    pub fn target(&self, state: &ProxmoxState, ip: &str) -> MachineResult<SshTarget> {
        if let Some(dir) = state.hosts_dir() {
            ensure(dir)?;
        }
        let s = &self.settings;
        let mut args = vec![
            "-o".into(),
            "StrictHostKeyChecking=accept-new".into(),
            "-o".into(),
            format!("UserKnownHostsFile={}", state.known_hosts_path.display()),
            "-o".into(),
            "ServerAliveInterval=15".into(),
            "-o".into(),
            "ServerAliveCountMax=3".into(),
            "-o".into(),
            "LogLevel=ERROR".into(),
        ];
        if let Some(key) = &s.ssh_key_path {
            args.extend([
                "-i".into(),
                key.to_string_lossy().into_owned(),
                "-o".into(),
                "IdentitiesOnly=yes".into(),
            ]);
        }
        if let Some(jump) = &s.ssh_jump_host {
            args.extend(["-J".into(), jump.clone()]);
        }
        Ok(SshTarget {
            destination: format!("{}@{ip}", s.ssh_user),
            args,
            env: Some(self.env.vars().clone()),
            ssh: None,
        })
    }
}
