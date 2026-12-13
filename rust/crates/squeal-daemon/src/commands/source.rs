//! Server-side recognition inputs. Resolve against the supplied session, never daemon cwd.
use super::*;
use before::{Context, Jest, NodeProject, Policy, Project, Python, Resolved};
use squeal_json::parse;
use squeal_keys::js::js_trim;
use squeal_policy::{ConfigFile, LoadedPolicy, POLICY_FILE};
use squeal_text::posix::normalize;
use std::{fs::OpenOptions, io::Read, os::unix::fs::OpenOptionsExt, path::PathBuf};

fn text(path: &Path) -> Option<String> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut value = String::new();
    file.take(1_048_577).read_to_string(&mut value).ok()?;
    (value.len() <= 1_048_576).then_some(value)
}
fn absolute(base: &Path, path: &str) -> Option<PathBuf> {
    let path = base.join(path);
    path.is_absolute().then_some(())?;
    let value = normalize(path.to_str()?);
    Some(PathBuf::from(
        value
            .strip_suffix('/')
            .filter(|s| !s.is_empty())
            .unwrap_or(&value),
    ))
}
fn parent(path: &Path) -> &Path {
    path.parent().unwrap_or(path)
}

fn environment(root: &Path, dir: &Path, p: &Value) -> Option<PathBuf> {
    if let Some(s) = p["python"].as_str() {
        let declared = absolute(dir, s)?;
        return if declared.is_dir() {
            Some(declared)
        } else if declared.exists() {
            Some(parent(parent(&declared)).into())
        } else {
            None
        };
    }
    let venv = dir.join(".venv");
    if venv.join("pyvenv.cfg").exists() {
        return Some(venv);
    }
    let saved = text(&dir.join(".pdm-python"))?;
    let python = Path::new(js_trim(&saved));
    if !python.is_absolute()
        || !absolute(root, python.to_str()?)?.starts_with(root)
        || !python.exists()
    {
        return None;
    }
    Some(parent(parent(python)).into())
}

fn discovers(dir: &Path, config: &Path, manifest: &Value) -> bool {
    let mut candidates = ["js", "ts", "mjs", "cjs", "mts", "cts", "json"]
        .into_iter()
        .map(|ext| dir.join(format!("jest.config.{ext}")))
        .filter(|c| c.is_file())
        .chain(manifest.get("jest").map(|_| dir.join("package.json")));
    let Some(found) = candidates.next().and_then(|p| p.canonicalize().ok()) else {
        return false;
    };
    candidates.next().is_none() && config.canonicalize().ok().as_ref() == Some(&found)
}

#[derive(PartialEq)]
struct Runner {
    key: &'static str,
    index: usize,
    dir: String,
    environment: Option<String>,
}

#[derive(PartialEq)]
pub(super) struct Facts {
    pub root: String,
    pub policy: Value,
    cwd: String,
    runners: Vec<Runner>,
    scripts: Vec<(String, String)>,
    pub configured: Vec<String>,
}

fn strings(v: &Value) -> Option<Vec<&str>> {
    v.as_array()?.iter().map(Value::as_str).collect()
}
fn utf8(p: &Path) -> Option<String> {
    Some(p.to_str()?.into())
}

impl Facts {
    pub fn read(env: &WorktreeEnv, session: &Path, event: &Event) -> Option<Self> {
        let root = env.root();
        if !session.is_absolute() || root.canonicalize().ok()?.as_os_str() != root.as_os_str() {
            return None;
        }
        let Event::Before { cwd, command, .. } = event else {
            return None;
        };
        if cwd.is_empty()
            || cwd.len_utf16() > 4096
            || command.as_ref().is_some_and(|c| c.len_utf16() > 128 * 1024)
        {
            return None;
        }
        let cwd = absolute(session, cwd.as_str()?)?.canonicalize().ok()?;
        if !cwd.is_dir() || !cwd.starts_with(root) {
            return None;
        }
        let Value::Object(object) = parse(&text(&root.join(POLICY_FILE))?).ok()? else {
            return None;
        };
        let loaded = LoadedPolicy::of(&ConfigFile::Object(object));
        if !loaded.problems.is_empty() {
            return None;
        }
        let policy = Value::Object(loaded.policy);
        let package = cwd.join("package.json");
        let manifest = if package.is_file() {
            text(&package).and_then(|text| parse(&text).ok())
        } else {
            Some(Value::Null)
        };
        let mut scripts = vec![];
        if let Some(obj) = manifest.as_ref().and_then(|v| v["scripts"].as_object()) {
            for (key, value) in obj.iter() {
                if let Some(s) = value.as_js_str() {
                    scripts.push((key.as_str()?.into(), s.as_str()?.into()));
                }
            }
        }
        let mut runners = vec![];
        let mut configured = vec![];
        for key in ["nodeTest", "pytest", "jest"] {
            for (index, p) in policy[key].as_array()?.iter().enumerate() {
                if configured.len() >= 2048 {
                    return None;
                }
                configured.push(p["name"].as_str()?.into());
                for field in ["cwd", "node", "python"] {
                    if !p[field].is_null() {
                        p[field].as_str()?;
                    }
                }
                let mut dir = absolute(root, p["cwd"].as_str().unwrap_or("."))?;
                if key == "jest" {
                    let config = absolute(root, p["config"].as_str()?)?;
                    if !p["project"].is_null()
                        || parent(&config).canonicalize().ok().as_ref() != Some(&cwd)
                    {
                        continue;
                    }
                    if p["cwd"].is_null() {
                        dir = parent(&config).to_owned();
                    }
                    if dir.canonicalize().ok().as_ref() != Some(&cwd)
                        || !manifest
                            .as_ref()
                            .is_some_and(|m| discovers(&dir, &config, m))
                    {
                        continue;
                    }
                }
                let mut python = None;
                if key == "pytest" {
                    if dir.canonicalize().ok().as_ref() != Some(&cwd) {
                        continue;
                    }
                    if let Some(found) = environment(root, &dir, p) {
                        python = Some(utf8(&found)?);
                    }
                }
                runners.push(Runner {
                    key,
                    index,
                    dir: utf8(&dir)?,
                    environment: python,
                });
            }
        }
        Some(Self {
            root: utf8(root)?,
            policy,
            cwd: utf8(&cwd)?,
            scripts,
            runners,
            configured,
        })
    }

    pub fn plan<T>(
        &self,
        harness: Harness,
        event: &Event,
        f: impl FnOnce(before::Plan<'_>, Resolved<'_>) -> Option<T>,
    ) -> Option<T> {
        let Event::Before { cwd, .. } = event else {
            return None;
        };
        let policy = Policy {
            on_regression: self.policy["interrupt"]["onRegression"].as_bool()?,
            deny_when_current: self.policy["testCommand"]["denyWhenCurrent"].as_bool()?,
        };
        let scripts: Vec<_> = self
            .scripts
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let mut args = Vec::new();
        for r in &self.runners {
            let p = &self.policy[r.key][r.index];
            args.push((
                strings(if r.key == "nodeTest" {
                    &p["argv"]
                } else {
                    &p["args"]
                })?,
                strings(&p["include"])?,
            ));
        }
        let (mut node, mut pytest, mut jest) = (vec![], vec![], vec![]);
        for (r, (args, include)) in self.runners.iter().zip(&args) {
            let p = &self.policy[r.key][r.index];
            let name = p["name"].as_str()?;
            let has_env = !p["env"].as_object()?.is_empty();
            let project = Project {
                name,
                dir: &r.dir,
                real_dir: &self.cwd,
                args,
                has_env,
            };
            match r.key {
                "nodeTest" => node.push(NodeProject {
                    name,
                    cwd: p["cwd"].as_str(),
                    node: p["node"].as_str(),
                    argv: args,
                    include,
                    has_env,
                }),
                "pytest" => pytest.push(Python {
                    project,
                    environment: r.environment.as_deref(),
                }),
                _ => jest.push(Jest {
                    project,
                    discoverable: true,
                    filtered: !include.is_empty() || !p["exclude"].as_array()?.is_empty(),
                    scripts: &scripts,
                }),
            }
        }
        let context = Context {
            root: &self.root,
            cwd: &self.cwd,
            scripts: &scripts,
            node: &node,
            pytest: &pytest,
            jest: &jest,
        };
        let source = Resolved {
            input: cwd,
            context: &context,
        };
        f(before::plan(harness, event, policy, Some(source)), source)
    }
}
