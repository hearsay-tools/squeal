//! Keep the original TS files across consecutive native upgrades. A saved
//! path can only restore the exact wrapper we installed, never a later edit.
use super::{
    Paths, Result,
    bundle::{Bundle, digest},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use squeal_json::{Value, object, parse, to_string};
use std::{
    collections::BTreeMap,
    fs, io,
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
};

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Node {
    Missing,
    Link(PathBuf),
    File(Vec<u8>, u32),
}
use Node::*;
// Do not let a plugin's bin/, dist/ or a version directory redirect writes.
fn parents(path: &Path) -> Result<()> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return Err(format!("unsafe install path {}", path.display()).into());
    }
    for dir in path.ancestors().skip(1) {
        match dir.symlink_metadata() {
            Ok(m) if m.is_dir() => (),
            #[cfg(target_os = "macos")]
            Ok(_) if dir == Path::new("/tmp") || dir == Path::new("/var") => (),
            Ok(_) => return Err(format!("unsafe install directory {}", dir.display()).into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
impl Node {
    fn read(path: &Path) -> Result<Self> {
        parents(path)?;
        match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Missing),
            Err(e) => Err(e.into()),
            Ok(m) if m.is_symlink() => Ok(Link(path.read_link()?)),
            Ok(m) if m.is_file() && m.nlink() == 1 => Ok(File(fs::read(path)?, m.mode() & 0o777)),
            _ => Err(format!("unsafe install target {}", path.display()).into()),
        }
    }
    fn encode(&self) -> Value {
        match self {
            Missing => Value::Null,
            Link(path) => object! {"link"=>path.to_string_lossy().as_ref()},
            File(bytes, mode) => object! {"file"=>STANDARD.encode(bytes),"mode"=>i64::from(*mode)},
        }
    }
    fn decode(value: &Value) -> Result<Self> {
        if value.is_null() {
            return Ok(Missing);
        }
        if let Some(link) = value["link"].as_str() {
            return Ok(Link(link.into()));
        }
        let mode = value["mode"]
            .as_i64()
            .filter(|n| (0..=0o777).contains(n))
            .ok_or("invalid rollback mode")?;
        Ok(File(
            STANDARD.decode(value["file"].as_str().ok_or("missing original file")?)?,
            mode as u32,
        ))
    }
    fn fingerprint(&self) -> String {
        digest(to_string(&self.encode()).as_bytes())
    }
    fn replace(&self, path: &Path) -> Result<()> {
        if *self == Missing {
            fs::remove_file(path)?;
            return Ok(());
        }
        let parent = path.parent().ok_or("missing install parent")?;
        fs::create_dir_all(parent)?;
        let temp = tempfile::tempdir_in(parent)?;
        let file = temp.path().join("new");
        match self {
            Link(target) => symlink(target, &file)?,
            File(bytes, mode) => {
                fs::write(&file, bytes)?;
                fs::set_permissions(&file, fs::Permissions::from_mode(*mode))?;
            }
            Missing => unreachable!(),
        }
        fs::rename(file, path)?;
        Ok(())
    }
}

pub(super) type Plan = BTreeMap<PathBuf, Node>;
struct Change {
    path: PathBuf,
    before: Node,
    after: Node,
}
impl Change {
    fn apply(&self) -> Result<()> {
        if Node::read(&self.path)? != self.before {
            return Err(format!("{} changed during update", self.path.display()).into());
        }
        self.after.replace(&self.path)
    }
}
fn commit(changes: &[Change]) -> Result<()> {
    for (i, c) in changes.iter().enumerate() {
        if let Err(e) = c.apply() {
            let mut errors = format!("{}: {e}", c.path.display());
            for undo in changes[..i].iter().rev() {
                if let Err(e) = undo.before.replace(&undo.path) {
                    errors.push_str(&format!("; restoring {}: {e}", undo.path.display()));
                }
            }
            return Err(errors.into());
        }
    }
    Ok(())
}

fn history(previous: &Node, active: bool) -> Result<Plan> {
    if !active {
        return Ok(Plan::new());
    }
    let File(bytes, _) = previous else {
        return Err("no rollback state".into());
    };
    let record = parse(std::str::from_utf8(bytes)?)?;
    if record["schemaVersion"] != 1 {
        return Err("unknown rollback state".into());
    }
    let mut originals = Plan::new();
    for entry in record["originals"]
        .as_array()
        .ok_or("invalid rollback record")?
    {
        let path = PathBuf::from(entry["path"].as_str().ok_or("invalid rollback path")?);
        if !path.is_absolute() || entry["installed"] != Node::read(&path)?.fingerprint().as_str() {
            return Err(format!(
                "{} changed since installation; refusing overwrite",
                path.display()
            )
            .into());
        }
        originals.insert(path, Node::decode(&entry["original"])?);
    }
    Ok(originals)
}

pub(super) fn quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "'\\''"))
}
impl Paths {
    pub fn launcher_script(&self) -> Node {
        let bin = quote(&self.native.join("current/bin/squeal"));
        File(
            format!("#!/bin/sh\n# squeal-launcher format 11\nexec {bin} \"$@\"\n").into_bytes(),
            0o755,
        )
    }
    pub fn switch(
        &self,
        bundle: Option<&Bundle>,
        mut plan: Plan,
        stop: impl FnOnce() -> Result<super::stop::Guards>,
    ) -> Result<()> {
        let current = self.native.join("current");
        parents(&current)?;
        if bundle.is_none() && !current.is_symlink() {
            return Err("no native installation to roll back".into());
        }
        fs::create_dir_all(&self.native)?;
        let lock = fs::File::open(&self.native)?;
        lock.try_lock().map_err(|_| "another update in progress")?;
        let active = Node::read(&current)?;
        if !matches!(active, Link(_) | Missing) {
            return Err("expected a current symlink".into());
        }
        let state = self.native.join("previous.json");
        let before = Node::read(&state)?;
        // install.sh owns its own rollback records. A native install with
        // no previous.json can be upgraded but is not a TS backup.
        let mut originals = history(&before, active != Missing && before != Missing)?;
        let mut changes = vec![];
        let mut publish = None;
        let (after, target) = if let Some(bundle) = bundle {
            let versions = self.native.join("versions");
            fs::create_dir_all(&versions)?;
            if !versions.symlink_metadata()?.is_dir() {
                return Err("unsafe versions directory".into());
            }
            let dir = versions.join(&bundle.version);
            let stage = tempfile::tempdir_in(&versions)?;
            bundle.write(stage.path())?;
            bundle.check_version(stage.path())?;
            if dir.try_exists()? {
                identical(stage.path(), &dir)?;
            } else {
                publish = Some((stage, dir));
            }
            plan.insert(self.launcher.clone(), self.launcher_script());
            for (path, after) in plan {
                let before = Node::read(&path)?;
                if path == self.launcher && !originals.contains_key(&path) {
                    if before != Missing && !recognized(&path, &before) {
                        return Err(format!(
                            "refusing to overwrite unrecognized launcher at {}",
                            path.display()
                        )
                        .into());
                    }
                    if active != Missing {
                        originals.insert(path.clone(), Missing);
                    }
                }
                originals
                    .entry(path.clone())
                    .or_insert_with(|| before.clone());
                if before != after {
                    changes.push(Change {
                        path,
                        before,
                        after,
                    });
                }
            }
            let mut records = vec![];
            for (path, value) in originals {
                let installed = match changes.iter().find(|c| c.path == path) {
                    Some(c) => c.after.fingerprint(),
                    None => Node::read(&path)?.fingerprint(),
                };
                records.push(object!{"path"=>path.to_string_lossy().as_ref(),"original"=>value.encode(),"installed"=>installed});
            }
            let record =
                object! {"schemaVersion"=>1,"version"=>&bundle.version,"originals"=>records};
            (
                File(to_string(&record).into_bytes(), 0o600),
                Link(Path::new("versions").join(&bundle.version)),
            )
        } else {
            if matches!(originals.get(&self.launcher), None | Some(Missing)) {
                return Err("no TypeScript launcher backup to restore".into());
            }
            for (path, after) in originals {
                changes.push(Change {
                    before: Node::read(&path)?,
                    path,
                    after,
                });
            }
            (Missing, Missing)
        };
        changes.push(Change {
            path: state,
            before,
            after,
        });
        changes.push(Change {
            path: current,
            before: active,
            after: target,
        });
        let _guards = stop()?;
        if let Some((stage, dir)) = &publish {
            fs::rename(stage.path(), dir)?;
        }
        if let Err(e) = commit(&changes) {
            if let Some((stage, dir)) = publish {
                fs::rename(dir, stage.path())?;
            }
            return Err(e);
        }
        Ok(())
    }
}

// A version is immutable. Reinstallation may reuse only identical bytes.
fn identical(stage: &Path, dir: &Path) -> Result<()> {
    if !dir.symlink_metadata()?.is_dir() || stage.read_dir()?.count() != dir.read_dir()?.count() {
        return Err("existing version differs".into());
    }
    for item in stage.read_dir()? {
        let entry = item?;
        let other = dir.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            identical(&entry.path(), &other)?;
        } else if Node::read(&entry.path())? != Node::read(&other)? {
            return Err(format!("existing {} differs", other.display()).into());
        }
    }
    Ok(())
}

fn recognized(path: &Path, node: &Node) -> bool {
    let script = |bytes: &[u8]| {
        let Ok(text) = std::str::from_utf8(bytes) else {
            return false;
        };
        text.lines().any(|line| {
            if let Some(v) = line.strip_prefix("# squeal-launcher format ") {
                return !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit());
            }
            let command = line
                .trim_start()
                .strip_prefix("exec ")
                .unwrap_or(line.trim_start());
            let program = command
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .trim_matches(['\'', '"']);
            Path::new(program).ends_with("bin/squeal")
                || (Path::new(program).ends_with("node")
                    && command
                        .split_whitespace()
                        .any(|s| Path::new(s.trim_matches(['\'', '"'])).ends_with("squeal.mjs")))
        })
    };
    match node {
        File(bytes, _) => script(bytes),
        Link(target) => {
            target.ends_with("bin/squeal")
                || target.ends_with("squeal.mjs")
                || path
                    .metadata()
                    .is_ok_and(|m| m.is_file() && m.len() <= 1 << 20)
                    && fs::read(path).is_ok_and(|bytes| script(&bytes))
        }
        Missing => false,
    }
}
