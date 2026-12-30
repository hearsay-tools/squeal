use super::*;
use crate::{
    environment::{DifferenceOptions, EnvironmentSide, allowed_variables, environment_differences},
    git_version::{LocalGit, RemoteGit, git_version_refusal},
    tree::tree_paths_for,
    tree_wire::HostCore,
};
use squeal_keys::{
    environment::{CoreEnvironment, RunnerEnvironment},
    js::js_trim,
};
use std::{fs, path::Path};
fn pins(root: &Path) -> Vec<String> {
    let mut pins = vec![];
    for name in [".node-version", ".nvmrc"] {
        if let Ok(text) = fs::read_to_string(root.join(name))
            && let Some(line) = text
                .lines()
                .map(|l| js_trim(l.split('#').next().unwrap()))
                .find(|s| !s.is_empty())
        {
            pins.push(line.into());
            break;
        }
    }
    if let Ok(pkg) = fs::read_to_string(root.join("package.json"))
        && let Ok(v) = squeal_json::parse(&pkg)
        && let Some(s) = v["engines"]["node"]
            .as_str()
            .map(js_trim)
            .filter(|s| !s.is_empty())
    {
        pins.push(s.into())
    }
    pins
}
fn runners(v: &Value) -> Result<Vec<RunnerEnvironment>> {
    v.as_array()
        .ok_or("expected runner environments")?
        .iter()
        .map(|r| {
            let text = |key: &str| {
                r[key]
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| format!("invalid runner {key}"))
            };
            Ok(RunnerEnvironment {
                project: text("project")?,
                runner_name: text("runnerName")?,
                runner_version: text("runnerVersion")?,
                adapter_version: text("adapterVersion")?,
                resolved_config: text("resolvedConfig")?,
                files: r["files"]
                    .as_array()
                    .ok_or("expected runner files")?
                    .iter()
                    .map(|f| f.as_str().map(str::to_owned).ok_or("invalid runner file"))
                    .collect::<std::result::Result<_, _>>()?,
            })
        })
        .collect()
}
struct Compared {
    reasons: Vec<String>,
    files: Vec<JsString>,
    core: HostCore,
}
pub(super) struct Snapshot {
    pub machine: MachineCore,
    pub core: Value,
    pub label: String,
}
impl Lane {
    pub(super) fn blobs(&self, paths: &[JsString]) -> Object {
        let now = (self.o.now)() as f64;
        let mut cache = self.blobs.lock().unwrap();
        paths
            .iter()
            .map(|p| (p, p.as_str().and_then(|p| cache.blob_at(p.as_bytes(), now))))
            .collect()
    }
    pub(super) fn local_core(&self) -> Value {
        let m = &self.o.machine;
        object! {"nodeVersion"=>&m.node_version,"platform"=>&m.platform,"arch"=>&m.arch,"squealVersion"=>&self.o.version,"installedDependencies"=>"","env"=>object!{}}
    }
    fn compared(&self, h: &RemoteHost, likely: &[JsString]) -> Result<Compared> {
        let env = &self.o.env;
        let p = (self.o.policy)();
        let names = paths(&p.policy.get("env").unwrap()["allowlist"]);
        let mut asks = vec![
            (Method::CoreEnvironment, vec![names.as_slice().into()]),
            (Method::Environment, vec![]),
        ];
        if !likely.is_empty() {
            asks.push((Method::Blobs, vec![likely.into()]));
        }
        let mut answers = h.call_together(asks)?.into_iter();
        let core = HostCore::from_json(&answers.next().unwrap())?;
        let there = answers.next().unwrap();
        let mut remote = runners(&there)?;
        let mut unsent = self.unsent(&there)?;
        let mut local = if self.o.config.planning == Planning::Remote {
            remote.clone()
        } else {
            let here = self.o.local.call(Method::Environment, vec![])?;
            let local = runners(&here)?;
            unsent.extend(self.unsent(&here)?);
            local
        };
        for runner in remote.iter_mut().chain(&mut local) {
            (runner.files).retain(|f| !unsent.contains(&JsString::from(f)));
        }
        let mut files = vec![];
        for path in remote.iter().chain(&local).flat_map(|r| &r.files) {
            let name = JsString::from(path);
            if !files.contains(&name) {
                files.push(name)
            }
        }
        // Only if the environments name others does this take one more turn.
        let there = match answers.next() {
            Some(Value::Object(blobs)) if files.iter().all(|f| likely.contains(f)) => blobs,
            // No speculative request was sent, and neither side names a file.
            None if likely.is_empty() && files.is_empty() => Object::new(),
            _ => h.blobs(&files)?,
        };
        let here = self.blobs(&files);
        let string = |s: &JsString| {
            s.as_str()
                .map(str::to_owned)
                .ok_or("invalid environment text")
        };
        let theirs = CoreEnvironment {
            node_version: string(&core.node_version)?,
            platform: string(&core.platform)?,
            arch: string(&core.arch)?,
            installed_dependencies: string(&core.installed_dependencies)?,
            env: core
                .env
                .iter()
                .map(|(k, v)| Ok((string(k)?, string(v.as_js_str().unwrap())?)))
                .collect::<Result<_>>()?,
        };
        let m = &self.o.machine;
        let ours = CoreEnvironment {
            node_version: m.node_version.clone(),
            platform: m.platform.clone(),
            arch: m.arch.clone(),
            installed_dependencies: self.installed.lock().unwrap().fingerprint()?,
            env: allowed_variables(
                env,
                &names
                    .iter()
                    .map(string)
                    .collect::<std::result::Result<Vec<_>, _>>()?,
            ),
        };
        let blob = |o: &Object, p: &str| o.get(p).and_then(Value::as_str).map(str::to_owned);
        let pins = if self.keyed() {
            pins(env.root())
        } else {
            vec![]
        };
        let mut reasons = environment_differences(
            &EnvironmentSide {
                core: &theirs,
                runners: &remote,
                blob: &|p| blob(&there, p),
            },
            &EnvironmentSide {
                core: &ours,
                runners: &local,
                blob: &|p| blob(&here, p),
            },
            DifferenceOptions {
                mode: Some(self.o.config.environment_mode),
                node_pins: &pins.iter().map(String::as_str).collect::<Vec<_>>(),
            },
        )
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
        files.retain(|p| {
            p.as_str()
                .is_some_and(|p| blob(&there, p) != blob(&here, p))
        });
        if !self.keyed() || remote_key::same_machine(&theirs, &ours) {
            let git = match &h.git_version {
                None => RemoteGit::Unreported,
                Some(None) => RemoteGit::Missing,
                Some(Some(s)) => RemoteGit::Reported(string_ref(s)?),
            };
            if let Some(why) = git_version_refusal(git, LocalGit::new(env).version()) {
                reasons.push(why)
            }
        }
        Ok(Compared {
            reasons,
            files,
            core,
        })
    }
    /// `likely` are the files that the environments named a moment ago.
    pub(super) fn compare(&self, session: &Session, likely: &[JsString]) -> Result<Snapshot> {
        let read = || {
            session
                .call(|h| self.compared(h, likely))
                .map_err(|e| match e {
                    Error::Lost { .. } => e,
                    _ => Error::RemoteRefusal(e.to_string().into()),
                })
        };
        let mut c = read()?;
        if c.reasons.iter().any(|s| {
            matches!(
                s.as_str(),
                "installed dependencies differ" | "no installed dependencies on the remote"
            )
        }) {
            match session.call(|h| h.install()) {
                Ok(a) if a.ran => {
                    (self.o.log)(&format!(
                        "remote {}: {}; installed again with {}",
                        self.target(),
                        c.reasons.join("; "),
                        a.command.unwrap_or_default()
                    ));
                    c = read()?
                }
                Err(e) => c.reasons.push(e.to_string()),
                _ => {}
            }
        }
        let mut sent: Vec<JsString> = vec![];
        for _ in 0..2 {
            let files = c
                .files
                .iter()
                .filter(|f| !sent.contains(*f))
                .cloned()
                .collect::<Vec<_>>();
            if files.is_empty() {
                break;
            }
            let tree = tree_paths_for(&self.o.env, &files)?;
            let here = self.blobs(&files);
            let ignored = files
                .iter()
                .filter(|p| {
                    !tree.contains(p)
                        && p.as_str()
                            .is_some_and(|s| here.get(s).is_some_and(|v| !v.is_null()))
                })
                .cloned()
                .collect::<Vec<_>>();
            if !ignored.is_empty() {
                c.reasons.push(format!("config and setup files {} are git-ignored here and never synced to remote; stop ignoring them, or list the test files that need them in remote.alwaysLocal",shown(&ignored)));
                break;
            }
            (self.o.log)(&format!(
                "remote {}: config and setup files differ at {}; sending again",
                self.target(),
                shown(&files)
            ));
            self.resend(&files);
            self.flush(session)?;
            sent.extend(files);
            c = read()?;
        }
        let stayed = c
            .files
            .iter()
            .filter(|p| sent.contains(p))
            .cloned()
            .collect::<Vec<_>>();
        if !stayed.is_empty() {
            c.reasons.push(format!("config and setup files stayed different after one resend at {}; something on the remote rewrites them: list the test files that need them in remote.alwaysLocal",shown(&stayed)))
        }
        if !c.reasons.is_empty() {
            return Err(Error::RemoteRefusal(c.reasons.join("; ").into()));
        }
        let mut core = c.core.json();
        set(&mut core, "squealVersion", &self.o.version);
        *session.core.lock().unwrap() = Some(core.clone());
        let label = self
            .o
            .share
            .as_ref()
            .and_then(|s| s.current())
            .map_or_else(|| self.target().to_owned(), |m| m.id);
        Ok(Snapshot {
            core,
            label,
            machine: MachineCore {
                node_version: string_ref(&c.core.node_version)?.into(),
                platform: string_ref(&c.core.platform)?.into(),
                arch: string_ref(&c.core.arch)?.into(),
            },
        })
    }
}
fn string_ref(s: &JsString) -> Result<&str> {
    s.as_str().ok_or_else(|| "invalid host text".into())
}
