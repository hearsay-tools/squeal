//! Keep the original TS files across consecutive native upgrades. A saved
//! path can only restore the exact wrapper we installed, never a later edit.
mod history;
mod pending;
mod retained;
mod rollback;
mod seal;
mod settings;
use super::{
    Paths, Result,
    bundle::{Bundle, digest},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use pending::Journal;
use squeal_json::{Value, object, to_string};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
    sync::LazyLock,
    time::SystemTime,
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
    pub(super) fn read(path: &Path) -> Result<Self> {
        Self::read_with(path, |path| fs::read(path))
    }
    fn read_with(
        path: &Path,
        read_file: impl FnOnce(&Path) -> io::Result<Vec<u8>>,
    ) -> Result<Self> {
        parents(path)?;
        match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Missing),
            Err(e) => Err(e.into()),
            Ok(m) if m.is_symlink() => Ok(Link(path.read_link()?)),
            Ok(m) if m.is_file() && m.nlink() == 1 => Ok(File(read_file(path)?, m.mode() & 0o777)),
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
    pub(super) fn replace(&self, path: &Path) -> Result<()> {
        if *self == Missing {
            fs::remove_file(path)?;
            return Ok(());
        }
        let parent = path.parent().ok_or("missing install parent")?;
        fs::create_dir_all(parent)?;
        let temp = room(parent)?;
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

/// Every write of this process makes a folder of this one name beside its file.
/// The record of the switch holds it, so a repair finds what a kill left there
/// without a search: another name with the same start is the user's (032-1229).
fn temp() -> &'static str {
    static NAME: LazyLock<String> = LazyLock::new(|| {
        let id = format!("{} {:?}", std::process::id(), SystemTime::now());
        format!(".squeal-{}", &digest(id.as_bytes())[..32])
    });
    &NAME
}
/// Fails where the name is there already.
pub(super) fn room(parent: &Path) -> std::io::Result<tempfile::TempDir> {
    let mut exact = tempfile::Builder::new();
    exact.prefix(temp()).rand_bytes(0).tempdir_in(parent)
}

pub(super) enum Target {
    Launcher,
    /// Without the guard: Codex trusts its plugin by the bytes of its files.
    CodexLauncher,
    Write(Node),
    Settings {
        before: Node,
        after: Node,
    },
    /// `known` is stable's own file or ours. Any other is the user's.
    CodexRuntime {
        native: Node,
        known: bool,
        selected: bool,
    },
    /// Back to the original, and no longer ours. Nothing where it is not ours.
    Restore,
}
pub(super) type Plan = BTreeMap<PathBuf, Target>;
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
/// Tests end the process here, as a kill does. No release has this.
#[cfg(debug_assertions)]
fn crash(step: usize) {
    if std::env::var("SQUEAL_TEST_CRASH_AT").is_ok_and(|at| at == step.to_string()) {
        let me = std::process::id().to_string();
        let _ = std::process::Command::new("kill")
            .args(["-9", &me])
            .status();
    }
}

// The gate runs before the change at `at`: after the switched files are
// sealed, before native becomes usable (032-446). Its refusal undoes all.
fn commit(changes: &[Change], at: usize, gate: impl FnOnce() -> Result<()>) -> Result<()> {
    let mut gate = Some(gate);
    for i in 0..=changes.len() {
        #[cfg(debug_assertions)]
        crash(i);
        let step = match gate.take_if(|_| i == at.min(changes.len())) {
            Some(gate) => gate(),
            None => Ok(()),
        }
        .and_then(|()| {
            changes.get(i).map_or(Ok(()), |c| {
                c.apply()
                    .map_err(|e| format!("{}: {e}", c.path.display()).into())
            })
        });
        if let Err(e) = step {
            let mut errors = e.to_string();
            for undo in changes[..i].iter().rev() {
                if Node::read(&undo.path).is_ok_and(|now| now == undo.after)
                    && let Err(e) = undo.before.replace(&undo.path)
                {
                    errors.push_str(&format!("; restoring {}: {e}", undo.path.display()));
                }
            }
            return Err(errors.into());
        }
    }
    Ok(())
}

pub(super) fn quote(path: &Path) -> String {
    shell_quote(&path.to_string_lossy())
}
fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}
pub(super) fn launcher_status(path: &Path) -> Result<&'static str> {
    match Node::read_with(path, history::sample)? {
        Missing => Ok("none"),
        node if history::recognized(path, &node) => Ok("TypeScript"),
        _ => Ok("unrecognized"),
    }
}
pub(super) enum Outcome {
    Current,
    Activated { approve_codex: bool },
}

impl Paths {
    pub fn check_install(&self, io: &super::Io<'_>, rollback: bool) -> Result<()> {
        let current = self.native.join("current");
        let active = Node::read(&current)?;
        if !matches!(active, Link(_) | Missing) {
            return Err("expected a current symlink".into());
        }
        let originals = history::originals(
            self,
            &Node::read(&self.native.join("previous.json"))?,
            &Node::read(&self.owned)?,
            &current,
            active != Missing,
        )?;
        if rollback {
            if matches!(originals.get(&self.launcher), None | Some((Missing, _))) {
                return Err("no TypeScript launcher backup to restore".into());
            }
        } else {
            let mut plan = Plan::new();
            for (dir, harness) in self.plugin_dirs(io)? {
                self.wrappers(&mut plan, &dir, harness)?;
            }
            settings::plan(self, &mut plan, &originals)?;
            plan.insert(self.launcher.clone(), Target::Launcher);
            for (path, target) in plan {
                if matches!(target, Target::Launcher | Target::CodexLauncher)
                    && !originals.contains_key(&path)
                    && launcher_status(&path)? == "unrecognized"
                {
                    return Err(format!(
                        "refusing to overwrite unrecognized launcher at {}",
                        path.display()
                    )
                    .into());
                }
            }
        }
        Ok(())
    }

    fn missing_native(&self) -> String {
        let dir = self.native.to_string_lossy().replace(['\r', '\n'], " ");
        format!(
            "SQUEAL · The native program is missing. Mount {dir} at the same path or install Squeal in the container."
        )
    }

    fn missing_hook(&self, agy: bool) -> String {
        let message = self.missing_native();
        let output = if agy {
            object! {"injectSteps" => vec![object! {"systemMessage" => object! {"systemMessage" => message}}]}
        } else {
            object! {"hookSpecificOutput" => object! {"hookEventName" => "SessionStart", "additionalContext" => message}}
        };
        to_string(&output)
    }

    // A container can mount the plugin without the native installation.
    // Never run the old TypeScript code against a switched store. Claude's
    // cached SubagentStart command also names session-start.mjs.
    pub(super) fn native_exec(&self) -> String {
        let bin = quote(&self.native.join("current/bin/squeal"));
        format!(
            r#"[ -x {bin} ] && exec {bin} "$@"
if [ "$1" != hook ]; then
  printf '%s\n' {} >&2
  exit 1
fi
[ "$3" = session-start ] || exit 0
case "$2" in
  claude-code)
    if [ ! -t 0 ] && grep -q '"SubagentStart"'; then exit 0; fi
    printf '%s\n' {} ;;
  antigravity) printf '%s\n' {} ;;
esac
"#,
            shell_quote(&self.missing_native()),
            shell_quote(&self.missing_hook(false)),
            shell_quote(&self.missing_hook(true))
        )
    }

    pub(super) fn after(&self, target: Target) -> Node {
        let body = match target {
            Target::Settings { after: node, .. }
            | Target::Write(node)
            | Target::CodexRuntime { native: node, .. } => return node,
            Target::Restore => return Missing,
            Target::Launcher => self.native_exec(),
            Target::CodexLauncher => {
                let bin = quote(&self.native.join("current/bin/squeal"));
                format!("exec {bin} \"$@\"\n")
            }
        };
        File(
            format!("#!/bin/sh\n# squeal-launcher format 11\n{body}").into_bytes(),
            0o755,
        )
    }
    pub fn switch(
        &self,
        bundle: Option<&Bundle>,
        mut plan: Plan,
        rollback: Option<&rollback::Rollback>,
        stop: impl FnOnce() -> Result<super::stop::Guards>,
        gate: impl FnOnce() -> Result<()>,
    ) -> Result<Outcome> {
        let current = self.native.join("current");
        parents(&current)?;
        if bundle.is_none() && !current.is_symlink() {
            return Err("no native installation to roll back".into());
        }
        fs::create_dir_all(&self.native)?;
        let lock = fs::File::open(&self.native)?;
        // A hook probes this lock briefly in shared mode.
        let until = std::time::Instant::now() + std::time::Duration::from_millis(100);
        while lock.try_lock().is_err() {
            if std::time::Instant::now() >= until {
                return Err("another update in progress".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if self.native.join(pending::FILE).try_exists()? {
            return Err("interrupted installation; retry".into());
        }
        let active = Node::read(&current)?;
        if !matches!(active, Link(_) | Missing) {
            return Err("expected a current symlink".into());
        }
        let state = self.native.join("previous.json");
        let before = Node::read(&state)?;
        let owned = Node::read(&self.owned)?;
        let mut originals = history::originals(self, &before, &owned, &current, active != Missing)?;
        let mut changes = vec![];
        self.record_switch(&active, bundle, rollback, &mut changes)?;
        let mut restored = BTreeSet::new();
        let mut publish = None;
        let (after, target) = if let Some(bundle) = bundle {
            if rollback.is_none()
                && let Link(from) = &active
            {
                super::release::forward(from, &bundle.version)?;
            }
            settings::plan(self, &mut plan, &originals)?;
            if let (Some(_), Link(from)) = (rollback, &active) {
                self.give_back(&mut plan, &originals, from)?;
            }
            let versions = self.native.join("versions");
            fs::create_dir_all(&versions)?;
            if !versions.symlink_metadata()?.is_dir() {
                return Err("unsafe versions directory".into());
            }
            let dir = versions.join(&bundle.version);
            let stage = room(&versions)?;
            bundle.write(stage.path())?;
            bundle.check_version(stage.path())?;
            if dir.try_exists()? {
                identical(stage.path(), &dir)?;
            } else {
                publish = Some((stage, dir));
            }
            plan.insert(self.launcher.clone(), Target::Launcher);
            for (path, target) in plan {
                if matches!(target, Target::Restore) {
                    if let Some((after, before)) = originals.remove(&path) {
                        restored.insert(path.clone());
                        changes.push(Change {
                            before,
                            path,
                            after,
                        });
                    }
                    continue;
                }
                let before = Node::read(&path)?;
                if originals
                    .get(&path)
                    .is_some_and(|(_, live)| live != &before)
                    || matches!(&target, Target::Settings{before:live,..} if live!=&before)
                {
                    return Err(format!("{} changed during update", path.display()).into());
                }
                if let Target::CodexRuntime {
                    known, selected, ..
                } = target
                    && !known
                    && !originals.contains_key(&path)
                {
                    if selected {
                        return Err(format!("refusing to overwrite {}", path.display()).into());
                    }
                    continue;
                }
                if matches!(target, Target::Launcher | Target::CodexLauncher)
                    && !originals.contains_key(&path)
                {
                    if before != Missing && !history::recognized(&path, &before) {
                        return Err(format!(
                            "refusing to overwrite unrecognized launcher at {}",
                            path.display()
                        )
                        .into());
                    }
                    // A native-only PATH launcher is not a TS backup. Newly
                    // discovered harness launchers still need their originals.
                    if path == self.launcher && active != Missing {
                        originals.insert(path.clone(), (Missing, before.clone()));
                    }
                }
                let runtime = matches!(target, Target::CodexRuntime { .. });
                let after = self.after(target);
                // Our runtime without a record: stable's bytes are lost.
                // Without the file its adapter goes back to the plugin's
                // seed, and renews itself from there.
                originals.entry(path.clone()).or_insert_with(|| {
                    let original = if runtime && before == after {
                        Missing
                    } else {
                        before.clone()
                    };
                    (original, before.clone())
                });
                if before != after {
                    changes.push(Change {
                        path,
                        before,
                        after,
                    });
                }
            }
            (
                history::record(originals, &changes, &bundle.version)?,
                Link(Path::new("versions").join(&bundle.version)),
            )
        } else {
            if let Some(target) = rollback {
                let launcher = target.launcher(self)?;
                originals
                    .get_mut(&self.launcher)
                    .ok_or("missing launcher record")?
                    .0 = launcher;
            } else if matches!(originals.get(&self.launcher), None | Some((Missing, _))) {
                return Err("no TypeScript launcher backup to restore".into());
            }
            for (path, (after, before)) in originals {
                changes.push(Change {
                    before,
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
            path: current.clone(),
            before: active,
            after: target,
        });
        if let Some(after) = history::sync(&owned, &changes, &restored, bundle.is_none())? {
            changes.push(Change {
                path: self.owned.clone(),
                before: owned,
                after,
            });
        }
        // A legacy rollback can have no previous.json to remove.
        changes.retain(|c| c.before != c.after);
        // A matching version alone is not proof: compare the staged tree,
        // registrations, launchers and rollback records before skipping stop.
        if bundle.is_some() && publish.is_none() && changes.is_empty() {
            return Ok(Outcome::Current);
        }
        let seals = if bundle.is_some() && !current.is_symlink() {
            seal::prepare(&mut changes, &current)
        } else {
            vec![]
        };
        let usable = changes
            .iter()
            .position(|c| c.path == current)
            .unwrap_or(changes.len());
        let start = seals.len();
        let mut all = seals;
        all.extend(changes);
        let done = (|| {
            let journal = Journal::open(&self.native, &all)?;
            if start > 0 {
                journal.write(&all[..start], None)?;
                for seal in &all[..start] {
                    seal.apply()?;
                }
            }
            let guards = stop()?;
            journal.write(&all, publish.as_ref().map(|(_, dir)| dir.as_path()))?;
            if let Some((stage, dir)) = &publish {
                fs::rename(stage.path(), dir)?;
            }
            commit(&all[start..], usable, gate)?;
            Ok::<_, Box<dyn std::error::Error>>((guards, journal))
        })();
        let (_guards, journal) = done.map_err(|e| match self.recover_locked() {
            // Also takes the published version back.
            Ok(_) => e,
            Err(again) => format!("{e}; {again}").into(),
        })?;
        journal.settle(true)?;
        Ok(Outcome::Activated {
            approve_codex: restored.iter().any(|path| !path.starts_with(&self.data)),
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gate_runs_before_usable_and_its_refusal_undoes_every_change() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        let change = |name: &str| Change {
            path: dir.join(name),
            before: Missing,
            after: File(name.as_bytes().to_vec(), 0o644),
        };
        let changes = [change("seal"), change("current"), change("owned")];
        let refused = commit(&changes, 1, || {
            assert!(dir.join("seal").exists() && !dir.join("current").exists());
            Err("held".into())
        });
        assert_eq!(refused.unwrap_err().to_string(), "held");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        commit(&changes, 1, || Ok(())).unwrap();
        assert!(dir.join("current").exists() && dir.join("owned").exists());
        let mut ran = false;
        commit(&[], 3, || {
            ran = true;
            Ok(())
        })
        .unwrap();
        assert!(ran);
    }
}
