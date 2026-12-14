//! Never dispatch a payload until the idle container proves it sees the live tree.
use super::docker::Session;
use squeal_json::{Value, parse};
use std::os::unix::fs::MetadataExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Unconsented,
    DockerUnreachable,
    ImageMissing,
    MountSourceMissing,
    MountMismatch,
    StartFailed,
    CommandMissing,
    Cancelled,
    Rekey,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub state: State,
    pub note: String,
}
impl Refusal {
    pub(super) fn new(state: State, target: &str, message: impl AsRef<str>) -> Self {
        Self {
            state,
            note: format!("container {target}: {}", message.as_ref()),
        }
    }
    pub(super) fn append_cleanup(&mut self, err: Self) {
        self.note
            .push_str(&format!("; cleanup failed: {}", err.note));
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImageInfo {
    pub id: String,
    pub repo_digests: Vec<String>,
    pub env: Vec<String>,
    pub architecture: String,
    pub os: String,
}

#[derive(Debug, Clone)]
pub struct Ready {
    pub key: super::ContainerKey,
    pub id: String,
    pub image: ImageInfo,
    pub workdir: String,
    pub launch_stamp: String,
}

impl Session<'_, '_> {
    pub fn inspect(&self, image: &str) -> Result<ImageInfo, Refusal> {
        let text = self.probe("image inspect", &["--format={{json .}}"], &["--", image])?;
        let invalid = |why: &str| {
            self.refusal(
                State::DockerUnreachable,
                format!("docker image inspect {why}"),
            )
        };
        let value = parse(text.trim()).map_err(|e| invalid(&e.to_string()))?;
        let id = value["Id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| invalid("gave no Id"))?;
        let strings = |v: &Value| -> Result<Vec<String>, Refusal> {
            if v.is_null() {
                return Ok(vec![]);
            }
            v.as_array()
                .ok_or_else(|| invalid("gave invalid image metadata"))?
                .iter()
                .map(|s| {
                    s.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| invalid("gave invalid image metadata"))
                })
                .collect()
        };
        Ok(ImageInfo {
            id: id.to_owned(),
            repo_digests: strings(&value["RepoDigests"])?,
            env: strings(&value["Config"]["Env"])?,
            architecture: value["Architecture"].as_str().unwrap_or_default().into(),
            os: value["Os"].as_str().unwrap_or_default().into(),
        })
    }

    pub fn inside(&self, id: &str, args: &[&str]) -> Result<String, Refusal> {
        let mut words = vec![id];
        words.extend_from_slice(args);
        self.probe(
            "exec",
            &[
                "--interactive",
                &format!("--workdir={}", self.target.workdir),
            ],
            &words,
        )
    }

    fn verify(&self, id: &str, command: &str) -> Result<(), Refusal> {
        let seen = self.inside(id, &["stat", "-Lc", "%d:%i", "."])?;
        let root = self.host.env.root();
        let own = root
            .metadata()
            .map(|s| format!("{}:{}", s.dev(), s.ino()))
            .unwrap_or_else(|_| "unreadable".into());
        let seen = seen.trim();
        if own == "unreadable" || seen != own {
            let seen = if seen.is_empty() { "none" } else { seen };
            return Err(self.refusal(State::MountMismatch,format!("its {} is device:inode {seen}, the worktree's is {own}; it is not the worktree mounted live, so its tests did not run",root.display())));
        }
        // Never interpolate a command or project path in shell source.
        let resolve = r#"p=$(command -v "$1") && [ -f "$p" ] && [ -x "$p" ] && echo "$p"; exit 0"#;
        let command = self.translate(command)?;
        let resolved = self.inside(id, &["sh", "-c", resolve, "squeal", &command])?;
        if command.is_empty() || command.starts_with('-') || resolved.trim().is_empty() {
            return Err(self.refusal(
                State::CommandMissing,
                format!("{command} is not executable inside the container"),
            ));
        }
        Ok(())
    }

    pub fn start(&self, command: &str) -> Result<Ready, Refusal> {
        self.probe("version", &["--format={{.Server.Version}}"], &[])?;
        let image = self.inspect(&self.target.image)?;
        let (id, launch_stamp) = self.ensure(&image.id)?;
        let key = match self
            .verify(&id, command)
            .and_then(|_| self.key(&id, &image))
        {
            Ok(key) => key,
            Err(mut e) => {
                if let Err(cleanup) = self.remove(&id) {
                    e.append_cleanup(cleanup)
                }
                return Err(e);
            }
        };
        Ok(Ready {
            key,
            id,
            image,
            workdir: self.target.workdir.clone(),
            launch_stamp,
        })
    }
}
