//! Explicit synthetic facts. Nothing here is taken from the invoking environment.
use squeal_daemon::{scratch::Scratch, session_roots::MAX_ROOTS, socket::Settings};
use squeal_hooks::{Harness, Process, shell::Options};
use squeal_json::Value;
use std::{
    collections::BTreeMap,
    ffi::{CString, OsStr, OsString},
    fs::OpenOptions,
    io::Read,
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};

const MAX_BYTES: u64 = 128 * 1024;

pub(super) struct Fixture {
    pub cwd: PathBuf,
    pub sessions: PathBuf,
    pub dev: PathBuf,
    pub options: Options,
    pub process: Option<Process>,
    pub roots: Vec<Root>,
}

pub(super) struct Root {
    pub anchor: PathBuf,
    pub scratch: Scratch,
    pub settings: Settings,
}

fn read(file: &Path) -> Option<Value> {
    if !file.is_absolute()
        || !file.symlink_metadata().ok()?.is_file()
        || file.canonicalize().ok()?.as_os_str() != file.as_os_str()
    {
        return None;
    }
    let fd = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(file)
        .ok()?;
    let stat = fd.metadata().ok()?;
    if !stat.is_file()
        || stat.nlink() != 1
        || stat.mode() & 0o7777 != 0o600
        || stat.uid() != squeal_presence::host::uid()
        || stat.len() > MAX_BYTES
    {
        return None;
    }
    let mut text = String::new();
    let n = fd.take(MAX_BYTES + 1).read_to_string(&mut text).ok()?;
    if n as u64 != stat.len() {
        return None;
    }
    squeal_json::parse(&text).ok()
}

fn path(v: &Value) -> Option<PathBuf> {
    let s = v.as_str()?;
    (s.len() <= 4096 && !s.contains('\0') && Path::new(s).is_absolute()).then(|| s.into())
}

#[allow(unsafe_code)]
fn accessible(v: &Value, mode: libc::c_int) -> Option<PathBuf> {
    let p = path(v)?;
    let name = CString::new(p.as_os_str().as_bytes()).ok()?;
    // SAFETY: name is NUL terminated and alive through this access check.
    (p.is_file() && unsafe { libc::access(name.as_ptr(), mode) } == 0).then_some(p)
}

fn environment(v: &Value) -> Option<BTreeMap<OsString, OsString>> {
    let vars = v.as_object()?;
    if vars.len() > 2048 {
        return None;
    }
    vars.iter()
        .map(|(k, v)| {
            let k = k.as_str()?;
            let v = v.as_str()?;
            (!k.is_empty() && !k.contains(['=', '\0']) && !v.contains('\0'))
                .then(|| (k.into(), v.into()))
        })
        .collect()
}

impl Root {
    fn load(v: &Value) -> Option<Self> {
        if v.as_object()?.len() != 7 {
            return None;
        }
        let anchor = path(&v["anchor"])?;
        let scratch = Scratch::open(&anchor).ok()?;
        let env = environment(&v["env"])?;
        if env.get(OsStr::new("PATH"))?.is_empty()
            || env
                .get(OsStr::new("HOME"))
                .is_some_and(|p| !Path::new(p).is_absolute())
        {
            return None;
        }
        let (node, bundle) = match v.get("node")? {
            Value::Null => (PathBuf::new(), path(&v["bundle"])?),
            node => (
                accessible(node, libc::X_OK)?,
                accessible(&v["bundle"], libc::R_OK)?,
            ),
        };
        let settings = Settings {
            root: path(&v["root"])?,
            home: path(&v["home"])?,
            git: accessible(&v["git"], libc::X_OK)?,
            node,
            bundle,
            env,
        };
        Some(Self {
            anchor,
            scratch,
            settings,
        })
    }
}

fn display(v: &Value, max: usize) -> Option<&str> {
    v.as_str()
        .filter(|s| !s.is_empty() && !s.contains('\0') && s.encode_utf16().count() <= max)
}

fn process(v: &Value) -> Option<Option<Process>> {
    let pid = |p: &Value| {
        u32::try_from(p.as_i64()?)
            .ok()
            .filter(|n| (1..=i32::MAX as u32).contains(n))
    };
    if v.is_null() {
        return Some(None);
    }
    Some(Some(match v.as_array()?.as_slice() {
        [p] => Process::Pid(pid(p)?),
        [p, t, ns] => Process::Identified {
            pid: pid(p)?,
            start_time: t.as_i64().filter(|n| *n >= 0)?,
            pid_namespace: display(ns, 128)?.into(),
        },
        _ => return None,
    }))
}

impl Fixture {
    pub fn load(file: &Path, harness: Harness) -> Option<Self> {
        let v = read(file)?;
        let roots = v["roots"].as_array()?;
        if v.as_object()?.len() != 9
            || v["version"].as_str()? != crate::VERSION
            || !(1..=MAX_ROOTS).contains(&roots.len())
        {
            return None;
        }
        let env = environment(&v["env"])?;
        let mut options = Options::new(harness, display(&v["command"], 8192)?.into(), |key| {
            env.get(OsStr::new(key))?.to_str()
        });
        if !v.get("skill")?.is_null() {
            if !harness.traits().skill {
                return None;
            }
            options.skill = Some(display(&v["skill"], 4096)?.into());
        }
        Some(Self {
            cwd: path(&v["cwd"])?,
            sessions: path(&v["sessions"])?,
            dev: accessible(&v["dev"], libc::X_OK)?,
            options,
            process: process(v.get("process")?)?,
            roots: roots.iter().map(Root::load).collect::<Option<_>>()?,
        })
    }
}
