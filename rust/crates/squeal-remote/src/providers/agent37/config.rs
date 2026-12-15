use super::{API_KEY_ENV, TUNNEL_HOST_TEMPLATE, net::random, tunnel_host};
use crate::{
    connect::repository_hash,
    provider::{MachineResult, SshTarget},
    providers::{
        config::string,
        proxy::{ProxyChoice, proxy_choice_of},
    },
    settings::number,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use squeal_json::{Object, Value, object};
use squeal_worktree::WorktreeEnv;

pub(super) const BASE: &str = "agent37-base";
pub fn default_ssh_user(template: &str, mount: Option<&str>) -> &'static str {
    if mount == Some("/root")
        || template == "agent37-ubuntu"
        || template.starts_with("agent37-ubuntu@")
    {
        "root"
    } else {
        "node"
    }
}
pub(super) struct Settings<'a> {
    pub config: &'a Object,
    pub template: &'a str,
    pub region: &'a str,
    pub kind: &'a str,
    pub bootstrap: &'a str,
    pub user: Option<&'a str>,
}
impl<'a> Settings<'a> {
    pub fn new(c: &'a Object) -> Self {
        Self {
            config: c,
            template: string(c, "template").unwrap_or(BASE),
            region: string(c, "region").unwrap_or("eu"),
            kind: string(c, "type").unwrap_or("vm"),
            bootstrap: string(c, "bootstrap").unwrap_or("git-bundle"),
            user: string(c, "sshUser"),
        }
    }
    pub fn body(&self, repo: &str) -> MachineResult<Value> {
        let n = |k, d| self.config.get(k).and_then(number).unwrap_or(d);
        let suffix = URL_SAFE_NO_PAD.encode(random::<6>()?)[..6]
            .to_lowercase()
            .replace(['-', '_'], "0");
        let resources = object! {
            "cpu" => n("vcpu", 4.),
            "memory" => n("memoryGb", 8.),
            "disk" => n("diskGb", 10.),
        };
        Ok(object! {
            "template" => self.template,
            "region" => self.region,
            "type" => self.kind,
            "resources" => resources,
            "auto_sleep" => true,
            "idle_timeout_seconds" => n("autoSleepMinutes", 10.) * 60.,
            "name" => format!("squeal-{}-{suffix}", &repository_hash(repo)[..8]),
        })
    }
    pub fn target(&self, id: &str, user: &str, env: &WorktreeEnv) -> MachineResult<SshTarget> {
        // The native executable replaces Node + script. Never expand a proxy
        // variable or a key here: the record persists args but not env.
        let cli = std::env::current_exe()?
            .into_os_string()
            .into_string()
            .map_err(|_| "invalid Squeal executable path")?;
        let mut words = vec![cli, "remote-tunnel".into(), "agent37".into(), id.into()];
        let c = self.config;
        if let Some(name) = string(c, "apiKeyEnv").filter(|&v| v != API_KEY_ENV) {
            words.extend(["--api-key-env".into(), name.into()]);
        }
        if let Some(t) = string(c, "tunnelHostTemplate").filter(|&v| v != TUNNEL_HOST_TEMPLATE) {
            words.extend(["--host".into(), tunnel_host(t, id)]);
        }
        match proxy_choice_of(c)? {
            ProxyChoice::Direct => words.push("--no-proxy".into()),
            ProxyChoice::Literal(s) => words.extend(["--proxy".into(), s]),
            ProxyChoice::Variable(s) => words.extend(["--proxy-env".into(), s]),
            ProxyChoice::Environment => (),
        }
        let proxy = words
            .iter()
            .map(|w| crate::ssh::shell_quote(w).replace('%', "%%"))
            .collect::<Vec<_>>()
            .join(" ");
        let mut args = vec!["-o".into(), format!("ProxyCommand={proxy}")];
        ephemeral_args(&mut args, string(c, "sshKeyPath"));
        Ok(SshTarget {
            destination: format!("{user}@{id}.agent37.app"),
            args,
            env: Some(env.vars().clone()),
            ssh: None,
        })
    }
}

/// Both the short-lived loopback listener and the ProxyCommand reach an
/// ephemeral host. Neither may add the key to the user's known_hosts.
pub(super) fn ephemeral_args(args: &mut Vec<String>, key: Option<&str>) {
    for option in [
        "StrictHostKeyChecking=no",
        "UserKnownHostsFile=/dev/null",
        "LogLevel=ERROR",
    ] {
        args.extend(["-o".into(), option.into()]);
    }
    if let Some(key) = key {
        args.extend([
            "-i".into(),
            key.into(),
            "-o".into(),
            "IdentitiesOnly=yes".into(),
        ]);
    }
}
