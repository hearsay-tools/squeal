//! Spec 027 D7. Keep machine-local launch stamps out of the portable descriptor.
use super::{ImageInfo, Refusal, State, docker::Session, read_bytes};
use crate::identity::NativeIdentity;
use squeal_json::{Object, Value, array, object, parse, to_string};
use squeal_keys::{
    digest::{sha256_hex, sha256_text},
    environment::{CoreEnvironment, RunnerEnvironment},
    js::{compare_utf16, js_trim, sort_utf16},
};
use squeal_wire::{HostStarted, RUNNER_HOST_PROTOCOL};
use std::collections::BTreeMap;

pub(super) const SLOTS: [&str; 3] = ["SQUEAL_SLOT", "SQUEAL_WORKTREE_SLOT", "TOX_PARALLEL_ENV"];
const PACKAGES: &str = concat!(
    "if command -v dpkg-query >/dev/null 2>&1; then echo dpkg; dpkg-query -W -f='${Package}=${Version}\\n'; ",
    "elif command -v apk >/dev/null 2>&1; then echo apk; apk info -vv 2>/dev/null; else echo none; fi"
);

/// The file that a command names, by what changes when it does. No answer for a
/// script: what that starts is another file.
const FILE: &str = concat!(
    r#"p=$(command -v "$1") && [ "$(command -p dd if="$p" bs=2 count=1 2>/dev/null)" != '#!' ]"#,
    r#" && stat -Lc '%d:%i:%s:%Y:%Z' "$p" 2>/dev/null || echo; "#,
);

/// What `docker exec` can change in a container that runs, whatever its image.
#[derive(Default)]
pub(super) struct Contents {
    packages: Option<Value>,
    pub program: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ContainerKey {
    pub descriptor: Value,
    pub core: CoreEnvironment,
}

impl ContainerKey {
    /// Pair the resulting runner with `core` in the existing environment encoding.
    pub fn apply(&self, runner: &mut RunnerEnvironment) {
        let mut fields = match parse(&runner.resolved_config) {
            Ok(Value::Object(obj)) => obj,
            _ => {
                let mut obj = Object::new();
                obj.insert("config", &runner.resolved_config);
                obj
            }
        };
        fields.insert("container", self.descriptor.clone());
        runner.resolved_config = to_string(&fields.into());
    }

    /// Only the exact bundle handshake may replace the native machine identity (032 D14).
    pub fn for_js_host(&self, started: &HostStarted, version: &str) -> Result<Self, &'static str> {
        if started.protocol != RUNNER_HOST_PROTOCOL || started.version != version {
            return Err("container runner host version mismatch");
        }
        let host = &started.host;
        let mut js = self.clone();
        js.core.node_version = host
            .node_version
            .as_str()
            .ok_or("invalid Node version")?
            .into();
        if !super::preflight::node_admitted(&js.core.node_version) {
            return Err("Squeal's runner host needs Node >= 22.19.0 inside the image");
        }
        js.core.platform = host.platform.as_str().ok_or("invalid platform")?.into();
        js.core.arch = host.arch.as_str().ok_or("invalid architecture")?.into();
        Ok(js)
    }
}

fn keyed_env(image: &[String], target: &BTreeMap<String, String>) -> Vec<(String, String)> {
    let mut vars = BTreeMap::new();
    for (name, value) in image
        .iter()
        .filter_map(|s| s.split_once('='))
        .filter(|(k, _)| !k.is_empty())
    {
        vars.insert(name.to_owned(), value.to_owned());
    }
    vars.extend(target.clone());
    for skip in SLOTS.into_iter().chain(["HOME", "PYTHONPYCACHEPREFIX"]) {
        vars.remove(skip);
    }
    let mut entries: Vec<_> = vars.into_iter().collect();
    entries.sort_by(|a, b| compare_utf16(&a.0, &b.0));
    entries
}

fn packages(text: &str) -> Value {
    let mut lines = text.lines().map(js_trim);
    let (manager, mut entries) = match lines.next() {
        Some(name @ ("dpkg" | "apk")) => {
            (name, lines.filter(|s| !s.is_empty()).collect::<Vec<_>>())
        }
        _ => ("none", vec![]),
    };
    sort_utf16(&mut entries);
    object! {"manager"=>manager,"hash"=>sha256_text(&entries.join("\n"))}
}

impl Session<'_, '_> {
    fn sorted(&self, key: &str) -> Result<Vec<&str>, Refusal> {
        let mut items = self.target.config[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                s.as_str()
                    .ok_or_else(|| self.refusal(State::StartFailed, format!("invalid {key}")))
            })
            .collect::<Result<Vec<_>, _>>()?;
        sort_utf16(&mut items);
        Ok(items)
    }

    fn hash_inputs(&self) -> Result<Vec<(String, String)>, Refusal> {
        let mut hashes = vec![];
        for path in self.sorted("dockerfileInputs")? {
            let hash = match read_bytes(&self.host.env.root().join(path), 64 << 20) {
                Ok(bytes) => sha256_hex(&[&bytes]),
                Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                    return Err(self.refusal(State::StartFailed, format!("{path}: {e}")));
                }
                Err(_) => "missing".into(),
            };
            hashes.push((path.to_owned(), hash));
        }
        Ok(hashes)
    }

    fn services(&self, pinned: bool) -> Result<Vec<Value>, Refusal> {
        let mut services = vec![];
        for name in self.sorted("dependencyServices")? {
            let label = format!("--filter=label=com.docker.compose.service={name}");
            let mut opts = vec![
                label.as_str(),
                "--filter=status=running",
                "--format={{.Image}}",
            ];
            let project;
            if let Some(compose) = &self.target.compose {
                project = format!("--filter=label=com.docker.compose.project={compose}");
                opts.push(&project);
            }
            let listed = self.probe("ps", &opts, &[])?;
            let tag = listed.lines().next().unwrap_or_default().trim();
            let info = if tag.is_empty() {
                None
            } else {
                match self.inspect(tag) {
                    Ok(info) => Some(info),
                    Err(e) if e.state == State::ImageMissing => None,
                    Err(e) => return Err(e),
                }
            };
            services.push(if pinned {
                array![
                    name,
                    info.map(|i| i.id).unwrap_or_else(|| "not-running".into())
                ]
            } else {
                let mut digests = info.map(|i| i.repo_digests).unwrap_or_default();
                sort_utf16(&mut digests);
                array![
                    name,
                    if tag.is_empty() { "not-running" } else { tag },
                    digests
                ]
            });
        }
        Ok(services)
    }

    /// Asked anew for each key: the packages where the key names them, and the
    /// Node of a JS host, whose version it gets later. Empty: nothing to ask.
    pub fn contents_script(&self, command: &str) -> String {
        let listed = self.target.config["keyMode"] != "image-id";
        let file = if command == "node" { FILE } else { "" };
        format!("{file}{}", if listed { PACKAGES } else { "" })
    }

    pub fn contents_said(&self, said: &str, command: &str) -> Contents {
        let listed = self.target.config["keyMode"] != "image-id";
        let (program, rest) = match command {
            "node" => said.split_once('\n').unwrap_or((said, "")),
            _ => ("", said),
        };
        Contents {
            packages: listed.then(|| packages(rest)),
            program: Some(program.trim().to_owned()).filter(|p| !p.is_empty()),
        }
    }

    /// With a command of its own in the container.
    pub fn contents(&self, id: &str, command: &str) -> Result<Contents, Refusal> {
        let script = self.contents_script(command);
        if script.is_empty() {
            return Ok(Contents::default());
        }
        let said = self.inside(id, &["sh", "-c", &script, "squeal", command])?;
        Ok(self.contents_said(&said, command))
    }

    pub fn key(&self, image: &ImageInfo, contents: &Contents) -> Result<ContainerKey, Refusal> {
        let mut core = NativeIdentity::current().core_environment("container", vec![]);
        if image.os.is_empty() || image.architecture.is_empty() {
            return Err(self.refusal(
                State::DockerUnreachable,
                "image inspect gave no machine identity",
            ));
        }
        core.platform.clone_from(&image.os);
        core.arch = match image.architecture.as_str() {
            "amd64" | "x86_64" => "x64",
            "aarch64" => "arm64",
            other => other,
        }
        .into();
        let descriptor = if self.target.config["keyMode"] == "image-id" {
            let digest = match &image.repo_digests[..] {
                [single] => Some(single),
                _ => None,
            };
            object! {
                "keyMode" => "image-id", "imageId" => &image.id, "repoDigest" => digest,
                "env" => keyed_env(&image.env,&self.target.env), "services" => self.services(true)?
            }
        } else {
            object! {
                "keyMode" => "build-content", "packages" => contents.packages.clone(),
                "dockerfileInputs" => self.hash_inputs()?, "env" => keyed_env(&[],&self.target.env),
                "services" => self.services(false)?
            }
        };
        Ok(ContainerKey { descriptor, core })
    }
}
