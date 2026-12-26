//! D1 / 011 C9. A ping proves one socket inode, never a pathname. Even
//! between connect and write a successor may have taken the name.
use super::{Repo, Result, absent, stat, store::Record};
use crate::remote::{TIMEOUT, ask_checked};
use squeal_json::{Value, object};
use squeal_policy::status::is_newer_version;
use std::{
    fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::{Path, PathBuf},
    time::Instant,
};

/// This Squeal's version for the stable's daemon. That one knows only plain
/// versions, so a beta of 0.2.0 counts as 0.2.0 (032-769).
fn own() -> &'static str {
    crate::VERSION.split('-').next().unwrap()
}

pub(super) fn path(id: &str) -> PathBuf {
    let name = format!("squeal-{id}.sock");
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join(&name))
        .filter(|p| p.as_os_str().len() <= 103)
        .unwrap_or_else(|| {
            PathBuf::from(format!("/tmp/squeal-{}", squeal_presence::host::uid())).join(name)
        })
}
#[derive(PartialEq, Eq)]
struct Endpoint(u64, u64, i64, i64);
fn endpoint(p: &Path) -> io::Result<Endpoint> {
    let m = fs::symlink_metadata(p)?;
    if !m.file_type().is_socket() || m.uid() != squeal_presence::host::uid() {
        return Err(io::Error::other("unsafe daemon socket"));
    }
    Ok(Endpoint(m.dev(), m.ino(), m.ctime(), m.ctime_nsec()))
}
fn exchange(p: &Path, pin: &Endpoint, body: &Value, by: Option<Instant>) -> Result<Value> {
    let verify = || {
        if endpoint(p)? != *pin {
            return Err(io::Error::other("daemon socket changed"));
        }
        Ok(())
    };
    verify()?;
    let most = Instant::now() + TIMEOUT;
    let by = by.map_or(most, |by| by.min(most));
    ask_checked(p, body, 65536, by, verify)?.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::ConnectionRefused,
            format!(
                "{}: {} connect: daemon socket unavailable",
                p.display(),
                body["type"].as_str().unwrap_or("legacy")
            ),
        )
        .into()
    })
}
pub(super) struct Ping {
    path: PathBuf,
    pin: Endpoint,
    /// Until when it may answer, when a hook asks.
    by: Option<Instant>,
    pub pid: i64,
    pub at: i64,
    pub version: String,
    pub phase: String,
}
impl Ping {
    pub fn matches(&self, r: &Record) -> bool {
        self.at == r.at && self.version == r.version
    }
    /// Older than this Squeal, so it leaves for this one.
    pub fn older(&self) -> bool {
        is_newer_version(own(), &self.version)
    }
    pub fn current(&self) -> bool {
        endpoint(&self.path).is_ok_and(|e| e == self.pin)
    }
    pub fn ask(&self, kind: &str) -> Result<Value> {
        let body = if kind == "step-down" {
            object! {"type"=>kind,"version"=>own()}
        } else {
            object! {"type"=>kind}
        };
        let reply = exchange(&self.path, &self.pin, &body, self.by)?;
        if reply["ok"].as_bool() != Some(true) {
            return Err(format!(
                "the daemon refused to {kind}: {}",
                reply["error"].as_str().unwrap_or("invalid reply")
            )
            .into());
        }
        Ok(reply)
    }
}
pub(super) fn store_stop(repo: &Repo) {
    let p = path(&format!(
        "code-{}",
        squeal_store::layout::clone_id_of(&repo.common().to_string_lossy())
    ));
    if let Ok(pin) = endpoint(&p) {
        let _ = exchange(&p, &pin, &object! {"type"=>"stop"}, None);
    }
}
pub(super) fn ping(repo: &Repo, record: Option<&Record>, now: i64) -> Result<Option<Ping>> {
    ping_by(repo, record, now, None)
}
pub(super) fn ping_by(
    repo: &Repo,
    record: Option<&Record>,
    now: i64,
    by: Option<Instant>,
) -> Result<Option<Ping>> {
    let computed = path(&repo.id);
    if let Some(r) = record
        && r.path != computed
        && r.fresh(now)
        && r.path.is_absolute()
        && r.path.file_name() == computed.file_name()
        && let Some(p) = probe(repo, &r.path, by)?
    {
        return Ok(Some(p));
    }
    probe(repo, &computed, by)
}
fn probe(repo: &Repo, path: &Path, by: Option<Instant>) -> Result<Option<Ping>> {
    if stat(path)?.is_none() {
        return Ok(None);
    }
    let pin = endpoint(path)?;
    let v = match exchange(path, &pin, &object! {"type"=>"ping"}, by) {
        Err(e) if e.downcast_ref::<io::Error>().is_some_and(absent) => return Ok(None),
        other => other?,
    };
    if v["ok"].as_bool() != Some(true)
        || v["type"].as_str() != Some("ping")
        || v["root"].as_str() != repo.root.to_str()
        || v["worktreeId"].as_str() != Some(&repo.id)
    {
        return Err(format!(
            "the daemon at {} does not serve {}; nothing stopped",
            path.display(),
            repo.root.display()
        )
        .into());
    }
    Ok(Some(Ping {
        path: path.into(),
        pin,
        by,
        pid: v["pid"].as_i64().ok_or("missing daemon pid")?,
        at: v["startedAt"].as_i64().ok_or("missing daemon start")?,
        version: v["squealVersion"]
            .as_str()
            .ok_or("missing daemon version")?
            .into(),
        phase: v["phase"].as_str().ok_or("missing daemon phase")?.into(),
    }))
}
