use super::{RunOptions, local_probe, quoted_prefix, shell_quote, ssh_failure, ssh_run};
use crate::{
    commands_there::CommandLook,
    provider::{RemotePlaces, SshTarget},
};
use squeal_keys::js::js_trim;
use squeal_worktree::WorktreeEnv;
use std::process::Command;

const MISSING_SCRIPT: &str = concat!(
    r#"const fs=require("fs"),path=require("path");"#,
    r#"const dirs=(process.env.PATH||"").split(path.delimiter).filter((d)=>d!=="");"#,
    "const ok=(p)=>{try{fs.accessSync(p,fs.constants.X_OK);return fs.statSync(p).isFile();}catch{return false;}};",
    "process.stdout.write(JSON.stringify(process.argv.slice(1).filter((c)=>!dirs.some((d)=>ok(path.join(d,c))))));",
);

pub fn missing_there(
    env: &WorktreeEnv,
    target: &SshTarget,
    places: &RemotePlaces,
    commands: &[String],
    deadline_ms: u64,
) -> Result<Vec<String>, String> {
    if commands.is_empty() {
        return Ok(vec![]);
    }
    let command = [places.node.as_str(), "-e", MISSING_SCRIPT]
        .into_iter()
        .chain(commands.iter().map(String::as_str))
        .map(shell_quote)
        .collect::<Vec<_>>()
        .join(" ");
    let looked = ssh_run(env, target, &command, RunOptions::new(deadline_ms));
    let what = format!(
        "could not look for {} on {}",
        commands.join(", "),
        target.destination
    );
    if looked.code != Some(0) {
        return Err(ssh_failure(&what, &looked));
    }
    let printed = squeal_json::parse(&looked.stdout).ok();
    let names = printed
        .as_ref()
        .and_then(|v| v.as_array())
        .and_then(|items| {
            items
                .iter()
                .map(|v| {
                    let name = v.as_str()?;
                    commands.iter().find(|c| c.as_str() == name).cloned()
                })
                .collect()
        });
    names.ok_or_else(|| {
        format!(
            "{what}: its Node printed {}",
            quoted_prefix(&looked.stdout, 200)
        )
    })
}

struct Look<'a> {
    env: &'a WorktreeEnv,
    target: &'a SshTarget,
    places: &'a RemotePlaces,
    deadline_ms: u64,
}

pub fn ssh_look<'a>(
    env: &'a WorktreeEnv,
    target: &'a SshTarget,
    places: &'a RemotePlaces,
    deadline_ms: u64,
) -> impl CommandLook + 'a {
    Look {
        env,
        target,
        places,
        deadline_ms,
    }
}

fn first_line(out: &str, err: &str) -> String {
    out.lines()
        .chain(err.lines())
        .map(js_trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .into()
}

impl CommandLook for Look<'_> {
    fn missing(&mut self, commands: &[String]) -> Result<Vec<String>, String> {
        missing_there(
            self.env,
            self.target,
            self.places,
            commands,
            self.deadline_ms,
        )
    }
    fn version_here(&mut self, command: &str, version: &str) -> Option<String> {
        let mut cmd = Command::new(command);
        cmd.arg(version)
            .current_dir(self.env.root())
            .env_clear()
            .envs(self.env.vars());
        let result = local_probe(&mut cmd, false)?;
        Some(first_line(&result.stdout, &result.stderr))
    }
    fn version(&mut self, command: &str, version: &str) -> Result<String, String> {
        let remote = format!("{} {}", shell_quote(command), shell_quote(version));
        let ran = ssh_run(
            self.env,
            self.target,
            &remote,
            RunOptions::new(self.deadline_ms),
        );
        if matches!(ran.code, None | Some(255)) {
            let what = format!(
                "could not run {command} {version} on {}",
                self.target.destination
            );
            return Err(ssh_failure(&what, &ran));
        }
        Ok(first_line(&ran.stdout, &ran.stderr))
    }
}
