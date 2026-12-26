//! Never dispatch a payload until the idle container proves it sees the live tree.
use super::docker::Session;
use squeal_json::{Value, parse};
use std::{os::unix::fs::MetadataExt, path::Path};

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
    /// The file of a JS host's Node now. None if nobody can tell.
    pub program: Option<String>,
}

// Check at preflight and again in the payload shell, where the command may have changed.
// Keep $p and the original argv intact. Relative shebang paths are relative to
// the container cwd, not PATH. Allow five Linux script hops then a binary;
// exhausting the bound also rejects cycles. Only env looks up a command by name.
// Read just the magic bytes of binaries when dd is available. Do not trim CR.
pub(super) const EXECUTABLE: &str = concat!(
    r#"p=$(command -v "$1") && ( set -f; target=$p; "#,
    r#"for depth in 0 1 2 3 4 5; do "#,
    r#"[ -f "$target" ] && [ -x "$target" ] || exit 1; "#,
    r#"{ magic=$(command -p dd bs=2 count=1 2>/dev/null) || magic=; "#,
    r#"case "$magic" in '#!'|'') ;; *) exit 0 ;; esac; "#,
    r#"IFS= read -r rest || :; } < "$target" || exit 1; "#,
    r#"line=$magic$rest; case "$line" in '#!'*) ;; *) exit 0 ;; esac; "#,
    r#"set -- ${line#??}; target=${1-}; "#,
    r#"if [ "$target" = /usr/bin/env ]; then "#,
    r#"case ${2-} in ''|-*|*=*) : ;; *) command -v "$2" >/dev/null || exit 1 ;; esac; "#,
    r#"fi; done; exit 1; )"#,
);

/// The device and inode of a path here, as `stat -Lc %d:%i` prints them there.
pub(super) fn node(path: &Path) -> Option<String> {
    let s = path.metadata().ok()?;
    Some(format!("{}:{}", s.dev(), s.ino()))
}

impl Session<'_, '_> {
    pub fn inspect(&self, image: &str) -> Result<ImageInfo, Refusal> {
        let text = self.probe("image inspect", &["--format={{json .}}"], &["--", image])?;
        let value = parse(text.trim()).map_err(|e| self.unclear(&e.to_string()))?;
        self.image_info(&value)
    }

    pub(super) fn unclear(&self, why: &str) -> Refusal {
        self.refusal(
            State::DockerUnreachable,
            format!("docker image inspect {why}"),
        )
    }

    pub(super) fn image_info(&self, value: &Value) -> Result<ImageInfo, Refusal> {
        let invalid = |why: &str| self.unclear(why);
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

    pub fn verify(&self, id: &str, command: &str) -> Result<(), Refusal> {
        let seen = self.inside(id, &["stat", "-Lc", "%d:%i", "."])?;
        let root = self.host.env.root();
        let own = node(root).unwrap_or_else(|| "unreadable".into());
        let seen = seen.trim();
        if own == "unreadable" || seen != own {
            let seen = if seen.is_empty() { "none" } else { seen };
            let note = format!(
                "its {} is device:inode {seen}, the worktree's is {own}; \
                 it is not the worktree mounted live, so its tests did not run",
                root.display()
            );
            return Err(self.refusal(State::MountMismatch, note));
        }
        // Never interpolate a command or project path in shell source.
        let resolve = format!(r#"{EXECUTABLE} && echo "$p"; exit 0"#);
        let command = self.translate(command)?;
        let resolved = self.inside(id, &["sh", "-c", &resolve, "squeal", &command])?;
        if command.is_empty() || command.starts_with('-') || resolved.trim().is_empty() {
            return Err(self.refusal(
                State::CommandMissing,
                format!("{command} is not executable inside the container"),
            ));
        }
        Ok(())
    }

    pub fn start(
        &self,
        pending: &mut Option<String>,
    ) -> Result<(ImageInfo, String, String), Refusal> {
        self.probe("version", &["--format={{.Server.Version}}"], &[])?;
        let image = self.inspect(&self.target.image)?;
        let (id, stamp) = self.ensure(&image.id, pending)?;
        Ok((image, id, stamp))
    }
}

// Spec 027 D5.2 applies only to a JavaScript runner host. Native commands
// require no Node probe, inside the container or on the worktree PATH.
pub(super) fn node_admitted(version: &str) -> bool {
    let version = version.trim();
    let mut parts = version.strip_prefix('v').unwrap_or(version).split('.');
    let mut numbers = [0_u32; 3];
    for (i, n) in numbers.iter_mut().enumerate() {
        let Some(mut part) = parts.next() else {
            return false;
        };
        if i == 2 {
            part = part
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .unwrap_or_default()
        }
        if !part.bytes().all(|c| c.is_ascii_digit()) {
            return false;
        }
        let Ok(value) = part.parse() else {
            return false;
        };
        *n = value;
    }
    numbers >= [22, 19, 0]
}
