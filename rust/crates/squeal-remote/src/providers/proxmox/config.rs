use super::PROXMOX;
use crate::{
    provider::{MachineResult, provider_of},
    providers::{
        bootstrap::BootstrapDeadlines,
        config::string,
        http::Trust,
        proxy::{ProxyChoice, proxy_choice_of},
    },
};
use squeal_json::{Object, Value};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    path::{Path, PathBuf},
};

names!(GuestType { Qemu => "qemu", Lxc => "lxc" });

#[derive(Clone, Copy)]
pub struct ProxmoxTiming {
    pub call_ms: u64,
    pub log_budget_ms: u64,
    pub task_poll_ms: (u64, u64),
    pub task_limit_ms: u64,
    pub qemu_ip_ms: u64,
    pub lxc_ip_ms: u64,
    pub ip_poll_ms: (u64, u64),
    pub ssh_poll_ms: (u64, u64),
    pub clone_retries: u32,
    pub clone_jitter_ms: (u64, u64),
    pub config_retries: u32,
    pub retry_jitter_ms: (u64, u64),
    pub bootstrap: BootstrapDeadlines,
}
impl Default for ProxmoxTiming {
    fn default() -> Self {
        Self {
            call_ms: 30000,
            log_budget_ms: 10000,
            task_poll_ms: (500, 2000),
            task_limit_ms: 600000,
            qemu_ip_ms: 120000,
            lxc_ip_ms: 60000,
            ip_poll_ms: (500, 2000),
            ssh_poll_ms: (500, 2000),
            clone_retries: 6,
            clone_jitter_ms: (200, 1500),
            config_retries: 3,
            retry_jitter_ms: (100, 500),
            bootstrap: BootstrapDeadlines::default(),
        }
    }
}

/// Validated template and connection policy. Never contains the token secret.
pub struct ProxmoxSettings {
    pub api_url: String,
    pub pve_node: String,
    pub token_id: Option<String>,
    pub token_secret_env: String,
    pub proxy: ProxyChoice,
    pub guest_type: GuestType,
    pub template: Value,
    pub pool: String,
    pub full: bool,
    pub storage: Option<String>,
    pub cores: Option<i64>,
    pub memory_mb: Option<i64>,
    pub disk_gb: Option<i64>,
    pub cpu: Option<String>,
    pub ssh_user: String,
    pub ssh_key_path: Option<PathBuf>,
    pub ssh_public_key_path: Option<PathBuf>,
    pub ssh_jump_host: Option<String>,
    pub ip_filter: Option<String>,
    pub sleep: String,
    pub bootstrap: String,
    pub node: String,
    pub cache: String,
    pub insecure: bool,
    ca_file: Option<PathBuf>,
    server_name: Option<String>,
    fingerprint: Option<String>,
}

fn expand(path: &str, env: &WorktreeEnv) -> PathBuf {
    if path == "~" {
        env.home().into()
    } else if let Some(s) = path.strip_prefix("~/") {
        env.home().join(s.trim_start_matches('/'))
    } else {
        path.into()
    }
}
fn read(path: &Path, env: &WorktreeEnv, what: &str) -> MachineResult<String> {
    fs::read_to_string(env.root().join(path)).map_err(|e| {
        let code = match e.kind() {
            std::io::ErrorKind::NotFound => "ENOENT",
            std::io::ErrorKind::PermissionDenied => "EACCES",
            std::io::ErrorKind::IsADirectory => "EISDIR",
            _ => "unreadable",
        };
        format!("Proxmox {what} {} cannot be read ({code})", path.display()).into()
    })
}
impl ProxmoxSettings {
    pub fn new(c: &Object, env: &WorktreeEnv) -> MachineResult<Self> {
        (provider_of(PROXMOX).unwrap().validate)(c)?;
        let s = |k| string(c, k).map(str::to_owned);
        let n = |k| {
            c.get(k)
                .and_then(crate::settings::whole)
                .and_then(|n| i64::try_from(n).ok())
        };
        let guest_type = string(c, "guestType")
            .and_then(GuestType::parse)
            .unwrap_or(GuestType::Qemu);
        let vm = guest_type == GuestType::Qemu;
        let tls = c.get("tls").unwrap_or(&Value::Null);
        Ok(Self {
            api_url: string(c, "apiUrl").unwrap().trim_end_matches('/').into(),
            pve_node: s("pveNode").unwrap(),
            token_id: s("tokenId"),
            token_secret_env: s("tokenSecretEnv").unwrap_or_else(|| "PROXMOX_TOKEN_SECRET".into()),
            proxy: proxy_choice_of(c)?,
            guest_type,
            template: c.get("template").unwrap().clone(),
            pool: s("pool").unwrap(),
            full: string(c, "clone") == Some("full"),
            storage: s("storage"),
            cores: n("cores"),
            memory_mb: n("memoryMb"),
            disk_gb: n("diskGb"),
            cpu: s("cpu"),
            ssh_user: string(c, "sshUser")
                .unwrap_or(if vm { "ubuntu" } else { "root" })
                .into(),
            ssh_key_path: string(c, "sshKeyPath").map(|p| expand(p, env)),
            ssh_public_key_path: string(c, "sshPublicKeyPath").map(|p| expand(p, env)),
            ssh_jump_host: s("sshJumpHost"),
            ip_filter: s("ipFilter"),
            sleep: string(c, "sleep")
                .unwrap_or(if vm { "hibernate" } else { "stop" })
                .into(),
            bootstrap: string(c, "bootstrap").unwrap_or("git-bundle").into(),
            node: string(c, "node").unwrap_or("node").into(),
            cache: string(c, "cache").unwrap_or(".squeal-remote").into(),
            insecure: tls["insecure"].as_bool() == Some(true),
            ca_file: tls["caFile"].as_str().map(|p| expand(p, env)),
            server_name: tls["serverName"].as_str().map(str::to_owned),
            fingerprint: tls["fingerprint"].as_str().map(|s| {
                let hex = s.replace(':', "").to_ascii_uppercase();
                (0..64)
                    .step_by(2)
                    .map(|i| &hex[i..i + 2])
                    .collect::<Vec<_>>()
                    .join(":")
            }),
        })
    }
    pub fn load_trust(&self, env: &WorktreeEnv) -> MachineResult<Trust> {
        Ok(if let Some(p) = &self.ca_file {
            Trust::Ca {
                pem: read(p, env, "\"tls.caFile\"")?,
                server_name: self.server_name.clone(),
            }
        } else if let Some(pin) = &self.fingerprint {
            Trust::Fingerprint {
                sha256_colon_hex: pin.clone(),
            }
        } else if self.insecure {
            Trust::Insecure
        } else {
            Trust::System
        })
    }
    pub fn public_key(&self, env: &WorktreeEnv) -> MachineResult<Option<String>> {
        let path = self.ssh_public_key_path.clone().or_else(|| {
            let path = self.ssh_key_path.as_ref()?.as_os_str().to_owned();
            let public = PathBuf::from(path).with_added_extension("pub");
            env.root().join(&public).exists().then_some(public)
        });
        path.map(|p| read(&p, env, "SSH public key").map(|s| s.trim().into()))
            .transpose()
    }
}
