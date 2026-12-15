//! D12.4. Only absence or an explicit non-owner lets the CLI call a provider.
use crate::Io;
use squeal_json::{Value, object, parse, to_string};
use squeal_remote::{
    lease::is_slot,
    provider::{MachineRecord, MachineStatus},
    providers::provider_arc,
    prune::reattach,
    registry::{Machines, Patch, Registry},
};
use squeal_store::{
    ReadOptions, StoreKind,
    layout::{StorePaths, normalize, resolve_common_dir, worktree_id_of_real_path},
    read_with,
    repos::{worktree, worktree_liveness},
};
use squeal_worktree::WorktreeEnv;
use std::{
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const ALWAYS_ON: &str = "always on; nothing to sleep";
const SLEPT: &str = "asked to sleep";
const TIMEOUT: Duration = Duration::from_secs(2);

type Answer = Result<Option<Value>, String>;

fn recorded(root: &str, id: &str, now: f64) -> Option<PathBuf> {
    let common = resolve_common_dir(Path::new(root)).ok()??;
    let options = ReadOptions {
        busy_timeout: Duration::from_secs(1),
        ..ReadOptions::ONCE
    };
    let row = read_with(
        &StorePaths::of(&common).store,
        StoreKind::Main,
        options,
        |s| worktree(s, id),
    )
    .ok()??;
    if !worktree_liveness(Some(&row), now).is_alive() {
        return None;
    }
    Some(row.daemon?.socket_path.into())
}
fn socket(env: &WorktreeEnv, id: &str) -> PathBuf {
    let name = format!("squeal-{id}.sock");
    env.vars()
        .get(std::ffi::OsStr::new("XDG_RUNTIME_DIR"))
        .map(Path::new)
        .filter(|dir| dir.is_absolute())
        .map(|dir| normalize(&dir.join(&name)))
        .filter(|path| path.as_os_str().len() <= 103)
        .unwrap_or_else(|| {
            PathBuf::from(format!(
                "/tmp/squeal-{}/{name}",
                squeal_presence::host::uid()
            ))
        })
}

// A full Unix accept queue can block even connect(). Only the calling
// thread may send a request: a late connection is dropped unwritten.
fn ask(path: &Path, request: &Value) -> Answer {
    let start = Instant::now();
    let timeout = || format!("Error: no answer from {} in 2000 ms", path.display());
    let (tx, rx) = mpsc::sync_channel(1);
    let target = path.to_owned();
    thread::Builder::new()
        .spawn(move || {
            let _ = tx.send(UnixStream::connect(target));
        })
        .map_err(|e| e.to_string())?;
    let mut stream = match rx.recv_timeout(TIMEOUT).map_err(|_| timeout())? {
        Ok(s) => s,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            return Ok(None);
        }
        Err(e) => return Err(format!("Error: {}: {e}", path.display())),
    };
    let remaining = || {
        TIMEOUT
            .checked_sub(start.elapsed())
            .filter(|d| !d.is_zero())
            .ok_or_else(timeout)
    };
    let error = |e: io::Error| {
        if matches!(
            e.kind(),
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
        ) {
            timeout()
        } else {
            format!("Error: {}: {e}", path.display())
        }
    };
    stream
        .set_write_timeout(Some(remaining()?))
        .map_err(error)?;
    writeln!(stream, "{}", to_string(request)).map_err(error)?;
    let mut bytes = Vec::new();
    let mut buf = [0; 4096];
    while bytes.len() < 1024 * 1024 {
        stream.set_read_timeout(Some(remaining()?)).map_err(error)?;
        let n = stream.read(&mut buf).map_err(error)?;
        if n == 0 {
            return Err(format!(
                "Error: {} closed without an answer",
                path.display()
            ));
        }
        if let Some(end) = buf[..n].iter().position(|&b| b == b'\n') {
            bytes.extend_from_slice(&buf[..end]);
            if let Ok(value) = parse(&String::from_utf8_lossy(&bytes)) {
                return Ok(Some(value));
            }
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    Err(format!("Error: malformed answer from {}", path.display()))
}

fn daemon(root: &str, env: &WorktreeEnv, now: f64) -> Answer {
    let start = Instant::now();
    let id = worktree_id_of_real_path(root);
    let fallback = socket(env, &id);
    let mut path = recorded(root, &id, now).unwrap_or_else(|| fallback.clone());
    let request = object!("type"=>"remote-sleep");
    let mut answer = ask(&path, &request)?;
    if answer.is_none() && path != fallback {
        path = fallback;
        answer = ask(&path, &request)?;
    }
    let Some(mut answer) = answer else {
        return Ok(None);
    };
    if answer["ok"].as_bool() != Some(true) {
        let error = answer["error"].as_str().unwrap_or("undefined");
        return Err(format!(
            "the daemon of {root} cannot close its remote channel ({error}); run `squeal stop` there first"
        ));
    }
    while answer["ok"].as_bool() == Some(true) && answer["type"] == "remote-sleep" {
        if answer["settled"].as_bool() == Some(true) {
            if answer["outcome"].as_object().is_some() {
                return Ok(Some(answer["outcome"].clone()));
            }
            return Err(answer["error"]
                .as_str()
                .unwrap_or("the daemon's sleep failed")
                .into());
        }
        if start.elapsed() > Duration::from_secs(180) {
            break;
        }
        thread::sleep(Duration::from_millis(100));
        let poll = object!("type"=>"remote-sleep-status","requestId"=>answer["requestId"].clone());
        answer = ask(&path, &poll)?
            .ok_or_else(|| format!("the daemon of {root} ended during the sleep"))?;
    }
    Err(format!("the daemon of {root} did not finish the sleep"))
}

fn sleep(
    m: &MachineRecord,
    answer: &Answer,
    env: &WorktreeEnv,
    db: Registry<'_>,
) -> Result<&'static str, String> {
    if let Some(outcome) = answer.as_ref().map_err(Clone::clone)?
        && outcome["kind"] != "none"
        && outcome["provider"].as_js_str() == Some(&m.provider)
    {
        return match outcome["kind"].as_str() {
            Some("busy") => Err(outcome["reason"].as_str().unwrap_or("busy").into()),
            Some("slept") => Ok(SLEPT),
            _ => Ok(ALWAYS_ON),
        };
    }
    if !m.capabilities.sleep_on_idle {
        return Ok(ALWAYS_ON);
    }
    let mut machine = reattach(m, env, provider_arc).map_err(|e| e.to_string())?;
    machine.sleep().map_err(|e| e.to_string())?;
    db.update(
        m,
        Patch {
            status: Some(MachineStatus::Sleeping),
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())?;
    Ok(SLEPT)
}

pub(super) fn run(io: &mut Io<'_>, env: &WorktreeEnv, read: Machines, arg: &str) -> u8 {
    let asked = normalize(&io.cwd.join(arg));
    let path = asked.canonicalize().unwrap_or(asked);
    let root = read
        .machines
        .iter()
        .filter(|m| !is_slot(m))
        .filter_map(|m| m.worktree_root.as_str())
        .filter(|root| {
            let path = path.to_string_lossy();
            path == **root
                || path
                    .strip_prefix(*root)
                    .is_some_and(|tail| tail.starts_with('/'))
        })
        .max_by_key(|r| r.len());
    let Some(root) = root else {
        let _ = writeln!(
            io.stderr,
            "squeal pools sleep: no remote machine is tracked for {}",
            path.display()
        );
        return 1;
    };
    let answer = daemon(root, env, io.now);
    let mut code = 0;
    for m in read
        .machines
        .iter()
        .filter(|m| !is_slot(m) && m.worktree_root == root)
    {
        match sleep(m, &answer, env, Registry::new(&read.path)) {
            Ok(done) => {
                let _ = writeln!(io.stdout, "{}: {done}", m.id);
            }
            Err(why) => {
                let _ = writeln!(io.stderr, "{}: not slept: {why}", m.id);
                code = 1;
            }
        }
    }
    code
}
