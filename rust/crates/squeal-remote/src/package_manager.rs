//! 026-22: reuse a host manager, or publish a complete pinned copy in its cache.
use crate::remote_setup::{stream, trim};
use rustix::fs::{Access, access};
use squeal_json::{JsString, Value};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    fs,
    hash::{BuildHasher, RandomState},
    io,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub type Vars = BTreeMap<OsString, OsString>;
pub struct ManagerTools {
    pub node_dir: PathBuf,
    pub npm: PathBuf,
    pub first: Vec<OsString>,
}
pub fn host_tools(node: &Path) -> ManagerTools {
    let dir = node.parent().unwrap_or(node);
    let cli = dir
        .parent()
        .unwrap_or(dir)
        .join("lib/node_modules/npm/bin/npm-cli.js");
    let (npm, first) = if cli.exists() {
        (node.into(), vec![cli.into()])
    } else {
        ("npm".into(), vec![])
    };
    ManagerTools {
        node_dir: dir.into(),
        npm,
        first,
    }
}
names!(Manager {Pnpm=>"pnpm",Yarn=>"yarn"});
#[derive(Debug, PartialEq, Eq)]
pub struct ManagerSpec {
    pub name: Manager,
    pub spec: String,
    pub dir: String,
}
fn numeric(s: &str) -> bool {
    !s.is_empty() && (s == "0" || !s.starts_with('0')) && s.bytes().all(|b| b.is_ascii_digit())
}
fn valid(v: &str) -> bool {
    let (core, pre) = v.split_once('-').map_or((v, None), |(a, b)| (a, Some(b)));
    let mut fields = core.split('.');
    (0..3).all(|_| fields.next().is_some_and(|s| s.len() <= 9 && numeric(s)))
        && fields.next().is_none()
        && pre.is_none_or(|p| {
            p.split('.').all(|s| {
                numeric(s)
                    || (s.bytes().any(|b| !b.is_ascii_digit())
                        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
            })
        })
}

pub fn manager_spec(name: Manager, manifest: &Value, berry: bool) -> ManagerSpec {
    let declared = manifest["packageManager"]
        .as_js_str()
        .map(JsString::to_string_lossy);
    let pinned = declared
        .as_deref()
        .and_then(|d| d.split_once('@'))
        .filter(|(m, _)| *m == name.as_str())
        .map(|(_, v)| v.split('+').next().unwrap())
        .filter(|v| valid(v));
    let modern = name == Manager::Yarn && pinned.map_or(berry, |v| !v.starts_with("1."));
    let package = if modern {
        "@yarnpkg/cli-dist"
    } else {
        name.as_str()
    };
    let version = pinned.unwrap_or(if modern { "berry-latest" } else { "latest" });
    ManagerSpec {
        name,
        spec: format!("{package}@{}", pinned.unwrap_or("latest")),
        dir: format!("{name}-{version}"),
    }
}
fn executable(p: &Path) -> bool {
    p.is_file() && access(p, Access::EXEC_OK).is_ok()
}
pub fn on_path(name: &str, path: Option<&OsStr>, cwd: &Path) -> bool {
    path.is_some_and(|path| {
        std::env::split_paths(path).any(|dir| executable(&cwd.join(dir).join(name)))
    })
}
pub struct ManagerPlace<'a> {
    pub env: &'a WorktreeEnv,
    pub managers: &'a Path,
    pub tools: &'a ManagerTools,
    pub output: &'a mut dyn FnMut(&str),
    pub cancelled: Option<&'a AtomicBool>,
}
pub(crate) fn read_json(path: &Path) -> Value {
    fs::read(path)
        .ok()
        .and_then(|b| squeal_json::parse(&String::from_utf8_lossy(&b)).ok())
        .unwrap_or(Value::Null)
}
pub fn manager_env(command: &str, place: &mut ManagerPlace<'_>) -> Result<Vars, JsString> {
    let mut vars = place.env.vars().clone();
    let dir = place.tools.node_dir.as_os_str();
    let path = vars.entry("PATH".into()).or_insert_with(|| dir.into());
    if !std::env::split_paths(path).any(|d| d.as_os_str() == dir) {
        path.push(":");
        path.push(dir)
    }
    let Some(name) = Manager::parse(command.split(' ').next().unwrap()) else {
        return Ok(vars);
    };
    let root = place.env.root();
    if on_path(name.as_str(), Some(path), root) {
        return Ok(vars);
    }
    let spec = manager_spec(
        name,
        &read_json(&root.join("package.json")),
        command.contains("--immutable"),
    );
    let mut next = installed_manager(&spec, &vars, place)?.into_os_string();
    next.push(":");
    next.push(&vars[OsStr::new("PATH")]);
    vars.insert("PATH".into(), next);
    Ok(vars)
}

pub(crate) fn remove(path: &Path) -> io::Result<()> {
    let result = if path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        _ => result,
    }
}
fn publish(
    lock: &Path,
    cancelled: Option<&AtomicBool>,
    work: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let mut start = Instant::now();
    loop {
        if cancelled.is_some_and(|c| c.load(Ordering::Acquire)) {
            return Err(io::Error::other("aborted"));
        }
        match fs::File::create_new(lock) {
            Ok(_) => break,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if start.elapsed() >= Duration::from_secs(10) {
                    fs::remove_file(lock)?;
                    start = Instant::now();
                } else {
                    std::thread::sleep(Duration::from_millis(25))
                }
            }
            Err(e) => return Err(e),
        }
    }
    let result = work();
    let cleanup = fs::remove_file(lock);
    result.and(cleanup)
}
fn installed_manager(
    spec: &ManagerSpec,
    vars: &Vars,
    place: &mut ManagerPlace<'_>,
) -> Result<PathBuf, JsString> {
    let dir = place.managers.join(&spec.dir);
    let bin = dir.join("node_modules/.bin");
    let made = || executable(&bin.join(spec.name.as_str()));
    if made() {
        return Ok(bin);
    }
    let part = dir.with_added_extension(format!(
        "{}-{:08x}.part",
        std::process::id(),
        RandomState::new().hash_one(()) as u32
    ));
    let error = |e: io::Error| JsString::from(format!("{}: {e}", dir.display()));
    fs::create_dir_all(place.managers).map_err(error)?;
    fs::create_dir(&part).map_err(error)?;
    let result = (|| {
        let mut args: Vec<_> = place.tools.first.iter().map(OsString::as_os_str).collect();
        args.extend([
            OsStr::new("install"),
            OsStr::new("--no-audit"),
            OsStr::new("--no-fund"),
            OsStr::new("--prefix"),
            part.as_os_str(),
            OsStr::new(&spec.spec),
        ]);
        run_output(
            &place.tools.npm,
            &args,
            &part,
            vars,
            &format!("npm install {}", spec.spec),
            place.output,
            place.cancelled,
        )?;
        if !executable(&part.join("node_modules/.bin").join(spec.name.as_str())) {
            return Err(format!(
                "npm install {} left no {} in its .bin on the remote",
                spec.spec, spec.name
            )
            .into());
        }
        publish(&dir.with_added_extension("lock"), place.cancelled, || {
            if made() {
                return Ok(());
            }
            remove(&dir)?;
            fs::rename(&part, &dir)
        })
        .map_err(error)?;
        Ok(())
    })();
    remove(&part).map_err(error)?;
    result.map(|()| bin)
}

pub fn run_output(
    file: &Path,
    args: &[&OsStr],
    cwd: &Path,
    vars: &Vars,
    what: &str,
    output: &mut dyn FnMut(&str),
    cancelled: Option<&AtomicBool>,
) -> Result<(), JsString> {
    if cancelled.is_some_and(|c| c.load(Ordering::Acquire)) {
        return Err(format!("could not run {what}: aborted").into());
    }
    let mut command = Command::new(file);
    command.args(args).current_dir(cwd).env_clear().envs(vars);
    let (tail, failure) = stream(command, output, 2000, None, cancelled)
        .map_err(|e| format!("could not run {what}: {e}"))?;
    if let Some(how) = failure {
        let mut why = JsString::from(format!("{what} failed on the remote ({how}): "));
        why.push_js(&JsString::from_utf16(
            trim(&tail.units().collect::<Vec<_>>()).to_vec(),
        ));
        return Err(why);
    }
    Ok(())
}
