//! One labelled idle container per worktree, target, runner and project.
use super::{
    MANAGED_LABEL, Refusal, State,
    docker::{Session, nonce},
    leftover::GIT_LABEL,
};
use rustix::process::{Pid, getgid, getuid, test_kill_process};
use squeal_json::{object, to_string};
use squeal_keys::{digest::sha256_text, js::compare_utf16};
use std::{collections::BTreeMap, path::Path};

const PS: &str = concat!(
    "--format={{.ID}}\t{{.Names}}\t{{.State}}\t",
    "{{.Label \"org.squeal.worktree\"}}\t{{.Label \"org.squeal.target\"}}\t",
    "{{.Label \"org.squeal.image\"}}\t{{.Label \"org.squeal.pid\"}}\t{{.Label \"org.squeal.config\"}}"
);

pub(super) fn alive(label: &str) -> bool {
    label
        .parse::<i32>()
        .ok()
        .filter(|n| *n > 0)
        .and_then(Pid::from_raw)
        .is_some_and(|p| test_kill_process(p) != Err(rustix::io::Errno::SRCH))
}

fn safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "_.-".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect()
}

struct Launch {
    stamp: String,
    options: Vec<String>,
}

impl Session<'_, '_> {
    fn launch(&self) -> Result<Launch, Refusal> {
        let o = &self.host.opts;
        let root = self.host.env.root();
        let mut env = BTreeMap::from([
            ("HOME".to_owned(), "/tmp".to_owned()),
            (
                "PYTHONPYCACHEPREFIX".to_owned(),
                format!("{}/pycache", o.cache.display()),
            ),
        ]);
        env.extend(self.target.env.clone());
        let mut env: Vec<_> = env.into_iter().collect();
        env.sort_by(|a, b| compare_utf16(&a.0, &b.0));
        let mut options = vec![
            "--detach".into(),
            "--init".into(),
            "--pull=never".into(),
            format!("--user={}:{}", getuid().as_raw(), getgid().as_raw()),
            "--entrypoint=sleep".into(),
        ];
        let mut mounts = Vec::new();
        let mut missing = Vec::new();
        for (src, dst, readonly) in [
            (root, Path::new(&self.target.workdir), false),
            (&o.bundle, &o.bundle, true),
            (&o.cache, &o.cache, false),
            (&o.log_root, &o.log_root, false),
        ] {
            if !src.is_absolute() || !src.is_dir() {
                missing.push(src.display().to_string())
            }
            let path = |p: &Path| {
                p.to_str()
                    .filter(|s| !s.contains([',', '"', '\n', '\r']))
                    .map(str::to_owned)
                    .ok_or_else(|| {
                        self.refusal(
                            State::StartFailed,
                            format!("squeal mounts no path holding , or \": {}", p.display()),
                        )
                    })
            };
            let (source, target) = (path(src)?, path(dst)?);
            let suffix = if readonly { ",readonly" } else { "" };
            options.push(format!(
                "--mount=type=bind,source={source},target={target}{suffix}"
            ));
            mounts.push(if readonly {
                object! {"source"=>source,"target"=>target,"readonly"=>true}
            } else {
                object! {"source"=>source,"target"=>target}
            });
        }
        if !missing.is_empty() {
            return Err(self.refusal(
                State::MountSourceMissing,
                format!(
                    "{} does not exist on the host; Squeal mounts no missing path",
                    missing.join(", ")
                ),
            ));
        }
        if let Some(network) = &self.target.network {
            options.push(format!("--network={network}"))
        }
        options.extend(env.iter().map(|(k, v)| format!("--env={k}={v}")));
        let stamp = sha256_text(&to_string(&object! {
            "mounts"=>mounts,"network"=>self.target.network.as_deref(),
            "workdir"=>self.target.config["workdir"].clone(),"env"=>env
        }));
        Ok(Launch {
            stamp: stamp[..16].to_owned(),
            options,
        })
    }

    fn listings(&self, name: &str) -> Result<String, Refusal> {
        self.probe(
            "ps",
            &[
                "--all",
                "--no-trunc",
                "--filter=label=org.squeal.managed=true",
                &format!(
                    "--filter=label=org.squeal.worktree={}",
                    self.host.opts.worktree_id
                ),
                &format!("--filter=label=org.squeal.target={name}"),
                PS,
            ],
            &[],
        )
    }

    pub fn ensure(
        &self,
        image: &str,
        pending: &mut Option<String>,
    ) -> Result<(String, String), Refusal> {
        let o = &self.host.opts;
        let name = format!("{}.{}.{}", o.target, o.runner, o.project);
        let pid = std::process::id().to_string();
        let wt = &o.worktree_id;
        let mut launch = self.launch()?;
        let mut reused = None;
        for line in self.listings(&name)?.lines() {
            let fields: Vec<_> = line.split('\t').collect();
            let [id, _, state, tree, target, old, owner, stamp] = fields[..] else {
                continue;
            };
            if tree != wt || target != name || id.is_empty() || (owner != pid && alive(owner)) {
                continue;
            }
            if reused.is_none()
                && owner == pid
                && state == "running"
                && old == image
                && stamp == launch.stamp
            {
                reused = Some(id.to_owned());
            } else {
                self.remove(id)?;
            }
        }
        if let Some(id) = reused {
            // Do not take ownership from a listing returned after revocation.
            self.authorize()?;
            return Ok((id, launch.stamp));
        }
        let prefix: String = wt.chars().take(8).collect();
        let unique = format!(
            "squeal-ct-{}-{}-{}",
            safe(&prefix),
            safe(&name),
            &nonce()[..6]
        );
        launch.options.push(format!("--name={unique}"));
        for (key, value) in [
            (MANAGED_LABEL, "true"),
            ("org.squeal.worktree", wt),
            ("org.squeal.target", &name),
            ("org.squeal.image", image),
            ("org.squeal.pid", &pid),
            ("org.squeal.config", &launch.stamp),
        ] {
            launch.options.push(format!("--label={key}={value}"));
        }
        if let Some(git) = o.git_dir.to_str() {
            launch.options.push(format!("--label={GIT_LABEL}={git}"));
        }
        let options: Vec<_> = launch.options.iter().map(String::as_str).collect();
        match self.probe("run", &options, &[image, "infinity"]) {
            Ok(text)
                if !text.trim().is_empty()
                    && text.trim().chars().all(|c| c.is_ascii_hexdigit()) =>
            {
                self.remove_leftovers();
                Ok((text.trim().to_owned(), launch.stamp))
            }
            result => {
                let mut err = result.err().unwrap_or_else(|| {
                    self.refusal(State::StartFailed, "docker run gave no container ID")
                });
                if err.state == State::DockerUnreachable {
                    err.state = State::StartFailed;
                }
                // The daemon may have created it before the CLI stopped.
                // Transfer the lookup to the runner's retryable close path.
                if err.state != State::Unconsented {
                    *pending = Some(unique);
                }
                Err(err)
            }
        }
    }
}
