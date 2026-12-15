use super::{RunOptions, local_probe, quoted_prefix, shell_quote, ssh_failure, ssh_run};
use crate::{
    commands_there::CommandLook,
    provider::{RemotePlaces, SshTarget},
};
use squeal_json::JsString;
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
    commands: &[JsString],
    deadline_ms: u64,
) -> Result<Vec<JsString>, String> {
    if commands.is_empty() {
        return Ok(vec![]);
    }
    let command = [places.node.as_str(), "-e", MISSING_SCRIPT]
        .into_iter()
        .map(shell_quote)
        // Encode only at the argv boundary, as Node does. Match the reply against
        // the original JS strings, not the possibly lossy argv spelling.
        .chain(
            commands
                .iter()
                .map(|name| shell_quote(&name.to_string_lossy())),
        )
        .collect::<Vec<_>>()
        .join(" ");
    let looked = ssh_run(env, target, &command, RunOptions::new(deadline_ms));
    let what = format!(
        "could not look for {} on {}",
        commands
            .iter()
            .map(JsString::to_string_lossy)
            .collect::<Vec<_>>()
            .join(", "),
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
                    let name = v.as_js_str()?;
                    commands.contains(name).then(|| name.clone())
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

fn first_line(out: &str, err: &JsString) -> JsString {
    if let Some(line) = out.lines().map(js_trim).find(|line| !line.is_empty()) {
        return line.into();
    }
    // collect already trimmed stderr, so it starts at the first nonempty line.
    let line: Vec<_> = err
        .units()
        .take_while(|&unit| unit != u16::from(b'\n'))
        .collect();
    super::run::trimmed(&line)
}

impl CommandLook for Look<'_> {
    fn missing(&mut self, commands: &[JsString]) -> Result<Vec<JsString>, String> {
        missing_there(
            self.env,
            self.target,
            self.places,
            commands,
            self.deadline_ms,
        )
    }
    fn version_here(&mut self, command: &JsString, version: &JsString) -> Option<JsString> {
        let mut cmd = Command::new(command.to_string_lossy().as_ref());
        cmd.arg(version.to_string_lossy().as_ref())
            .current_dir(self.env.root())
            .env_clear()
            .envs(self.env.vars());
        let result = local_probe(&mut cmd, false)?;
        Some(first_line(&result.stdout, &result.stderr))
    }
    fn version(&mut self, command: &JsString, version: &JsString) -> Result<JsString, String> {
        let remote = format!(
            "{} {}",
            shell_quote(&command.to_string_lossy()),
            shell_quote(&version.to_string_lossy())
        );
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
