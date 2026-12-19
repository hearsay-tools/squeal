//! D1 / 011 C9. A ping proves one socket inode, never a pathname. Even
//! between connect and write a successor may have taken the name.
use super::{Repo, Result, SOCKET, absent, stat, store::Record};
use squeal_json::{Value, object};
use std::{
    fs,
    io::{self, BufRead, BufReader, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt},
        net::UnixStream,
    },
    path::{Path, PathBuf},
    time::Instant,
};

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
fn exchange(p: &Path, pin: &Endpoint, body: &Value) -> Result<Value> {
    if endpoint(p)? != *pin {
        return Err("daemon socket changed".into());
    }
    let end = Instant::now() + SOCKET;
    // A full Unix listen queue can block even connect. The connector never
    // writes, so a late connect after timeout cannot dispatch a mutation.
    let path = p.to_owned();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::Builder::new().spawn(move || {
        let _ = tx.send(UnixStream::connect(path));
    })?;
    let mut stream = rx.recv_timeout(SOCKET)??;
    if endpoint(p)? != *pin {
        return Err("daemon socket changed".into());
    }
    let remaining = || {
        end.checked_duration_since(Instant::now())
            .ok_or_else(|| io::Error::from(io::ErrorKind::TimedOut))
    };
    stream.set_write_timeout(Some(remaining()?))?;
    writeln!(stream, "{}", squeal_json::to_string(body))?;
    let mut reader = BufReader::new(stream);
    let mut line = Vec::new();
    loop {
        reader.get_ref().set_read_timeout(Some(remaining()?))?;
        let bytes = reader.fill_buf()?;
        if bytes.is_empty() || line.len() + bytes.len() > 65536 {
            return Err("invalid daemon reply".into());
        }
        if let Some(end) = bytes.iter().position(|b| *b == b'\n') {
            line.extend_from_slice(&bytes[..end]);
            break;
        }
        let n = bytes.len();
        line.extend_from_slice(bytes);
        reader.consume(n);
    }
    Ok(squeal_json::parse(std::str::from_utf8(&line)?).map_err(|_| "invalid daemon response")?)
}
pub(super) struct Ping {
    path: PathBuf,
    pin: Endpoint,
    pub pid: i64,
    pub at: i64,
    pub version: String,
    pub phase: String,
}
impl Ping {
    pub fn matches(&self, r: &Record) -> bool {
        self.at == r.at && self.version == r.version
    }
    pub fn current(&self) -> bool {
        endpoint(&self.path).is_ok_and(|e| e == self.pin)
    }
    pub fn ask(&self, kind: &str) -> Result<Value> {
        let body = if kind == "step-down" {
            object! {"type"=>kind,"version"=>crate::VERSION}
        } else {
            object! {"type"=>kind}
        };
        let reply = exchange(&self.path, &self.pin, &body)?;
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
        let _ = exchange(&p, &pin, &object! {"type"=>"stop"});
    }
}
pub(super) fn ping(repo: &Repo, record: Option<&Record>, now: i64) -> Result<Option<Ping>> {
    let computed = path(&repo.id);
    if let Some(r) = record
        && r.path != computed
        && r.fresh(now)
        && r.path.is_absolute()
        && r.path.file_name() == computed.file_name()
        && let Some(p) = probe(repo, &r.path)?
    {
        return Ok(Some(p));
    }
    probe(repo, &computed)
}
fn probe(repo: &Repo, path: &Path) -> Result<Option<Ping>> {
    if stat(path)?.is_none() {
        return Ok(None);
    }
    let pin = endpoint(path)?;
    let v = match exchange(path, &pin, &object! {"type"=>"ping"}) {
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
        pid: v["pid"].as_i64().ok_or("missing daemon pid")?,
        at: v["startedAt"].as_i64().ok_or("missing daemon start")?,
        version: v["squealVersion"]
            .as_str()
            .ok_or("missing daemon version")?
            .into(),
        phase: v["phase"].as_str().ok_or("missing daemon phase")?.into(),
    }))
}
