use crate::{
    provider::{MachineCapabilities, valid_target},
    providers::config::{argument_list, plain_string, string},
    ssh::quoted_prefix,
};
use squeal_json::Value;

pub struct Acquired {
    pub id: String,
    pub destination: String,
    pub ssh_args: Vec<String>,
    pub node: Option<String>,
    pub cache: Option<String>,
    pub capabilities: MachineCapabilities,
    pub state: Option<Value>,
}
pub fn parse_acquired(stdout: &str) -> Result<Acquired, String> {
    let line = stdout.trim().lines().next_back().unwrap_or_default().trim();
    let answer = squeal_json::parse(line).map_err(|_| {
        format!(
            "the acquire hook printed no JSON line: {}",
            quoted_prefix(line, 200)
        )
    })?;
    let bad = |why: &str| format!("the acquire hook's answer {why}");
    let c = answer
        .as_object()
        .filter(|c| c.get("v").and_then(crate::settings::number) == Some(1.))
        .ok_or_else(|| bad("must be an object with \"v\": 1"))?;
    let text = |key: &str| string(c, key).filter(|s| plain_string(s) && !s.is_empty());
    let id = text("id").ok_or_else(|| bad("needs \"id\", a non-empty string"))?;
    let destination = text("destination")
        .filter(|s| valid_target(s))
        .ok_or_else(|| bad("needs \"destination\", an SSH destination"))?;
    let args = c
        .get("sshArgs")
        .map(|v| {
            argument_list(v, false)
                .ok_or_else(|| bad("has \"sshArgs\" that is not an array of strings"))
        })
        .transpose()?
        .unwrap_or_default();
    let place = |key: &str| {
        c.get(key)
            .map(|_| {
                text(key)
                    .map(str::to_owned)
                    .ok_or_else(|| bad(&format!("has \"{key}\" that is not a non-empty string")))
            })
            .transpose()
    };
    let flag = |key: &str| {
        c.get(key).map_or(Ok(false), |v| {
            v.as_bool()
                .ok_or_else(|| bad(&format!("has \"{key}\" that is not a boolean")))
        })
    };
    Ok(Acquired {
        id: id.into(),
        destination: destination.into(),
        ssh_args: args,
        node: place("node")?,
        cache: place("cache")?,
        capabilities: MachineCapabilities {
            has_git_repository: flag("hasGitRepository")?,
            sleep_on_idle: flag("sleepOnIdle")?,
            ephemeral_host_key: flag("ephemeralHostKey")?,
        },
        state: c.get("state").cloned(),
    })
}
