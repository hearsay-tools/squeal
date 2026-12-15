//! 026 D13.1. The machine remembers only its last successful script, across trees.
use crate::tree_wire::inside_root;
use rustix::{
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
    process::{Pid, Signal, kill_process_group},
};
use squeal_json::{JsString, Object, Value, number};
use squeal_keys::{digest::sha256_hex, js::is_js_whitespace};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    io::{self, Read},
    os::unix::process::{CommandExt, ExitStatusExt},
    path::Path,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

pub const SETUP_MS: u64 = 900_000;
pub const SETUP_MARK: &str = "last-success";
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct SetupAnswer {
    pub ran: bool,
    pub sha256: Option<JsString>,
    pub failed: Option<JsString>,
    pub output: JsString,
}
impl SetupAnswer {
    pub fn from_json(v: &Value) -> Result<Self, String> {
        let field = |key: &str| {
            v[key]
                .as_js_str()
                .cloned()
                .ok_or_else(|| format!("runner host: expected setup {key}"))
        };
        Ok(Self {
            ran: v["ran"]
                .as_bool()
                .ok_or("runner host: expected setup ran")?,
            sha256: if v["sha256"].is_null() {
                None
            } else {
                Some(field("sha256")?)
            },
            failed: v.get("failed").map(|_| field("failed")).transpose()?,
            output: field("output")?,
        })
    }

    pub fn json(&self) -> Value {
        let mut o = Object::new();
        o.insert("ran", self.ran);
        o.insert("sha256", self.sha256.as_ref());
        o.insert("output", &self.output);
        if let Some(why) = &self.failed {
            o.insert("failed", why)
        }
        o.into()
    }
}

pub struct SetupPlace<'a> {
    pub env: &'a WorktreeEnv,
    pub path: &'a str,
    pub marks: &'a Path,
    pub output: &'a mut dyn FnMut(&str),
    pub timeout_ms: Option<u64>,
    pub cancelled: Option<&'a AtomicBool>,
}
/// Acquire the tree host's lock guard before comparing, running and replacing.
pub fn run_setup<G>(
    p: SetupPlace<'_>,
    acquire: impl FnOnce(&Path) -> io::Result<G>,
) -> io::Result<SetupAnswer> {
    let mut answer = SetupAnswer::default();
    if !inside_root(p.path) {
        answer.failed = Some("a path that leaves the tree".into());
        return Ok(answer);
    }
    let script = p.env.root().join(p.path);
    let Ok(bytes) = fs::read(&script) else {
        answer.failed = Some("no such file in the tree".into());
        return Ok(answer);
    };
    let digest = sha256_hex(&[&bytes]);
    answer.sha256 = Some((&digest).into());
    fs::create_dir_all(p.marks)?;
    let mark = p.marks.join(SETUP_MARK);
    let _guard = acquire(&mark.with_added_extension("lock"))?;
    if fs::read(&mark).is_ok_and(|s| s.split(|&b| b == b'\n').next() == Some(digest.as_bytes())) {
        return Ok(answer);
    }
    if aborted(p.cancelled) {
        answer.failed = Some("aborted".into());
        return Ok(answer);
    }
    answer.ran = true;
    let cmd = p.env.command(&script)?;
    match stream(
        cmd,
        p.output,
        8000,
        Some(p.timeout_ms.unwrap_or(SETUP_MS)),
        p.cancelled,
    ) {
        Ok((out, failed)) => {
            answer.output = out;
            answer.failed = failed.map(JsString::from);
        }
        Err(e) => answer.failed = Some(format!("could not start: {e}").into()),
    }
    if answer.failed.is_none() {
        let part = mark.with_added_extension(format!("{}.part", std::process::id()));
        fs::write(&part, format!("{digest}\n{}\n", p.path))?;
        fs::rename(part, mark)?;
    }
    Ok(answer)
}

pub(crate) fn trim(mut s: &[u16]) -> &[u16] {
    let space = |u: &u16| char::from_u32((*u).into()).is_some_and(is_js_whitespace);
    while s.first().is_some_and(space) {
        s = &s[1..]
    }
    while s.last().is_some_and(space) {
        s = &s[..s.len() - 1]
    }
    s
}
pub fn last_lines(output: &JsString, count: usize) -> JsString {
    let units: Vec<_> = output.units().collect();
    let lines: Vec<_> = units
        .split(|&c| c == 10)
        .map(trim)
        .filter(|s| !s.is_empty())
        .collect();
    let start = if count == 0 {
        0
    } else {
        lines.len().saturating_sub(count)
    };
    JsString::from_utf16(lines[start..].join(&[32, 124, 32][..]))
}
pub fn setup_refusal(path: &str, destination: &str, answer: &SetupAnswer) -> JsString {
    let mut s = JsString::from(format!("remote.setup {path} failed on {destination} ("));
    if let Some(why) = &answer.failed {
        s.push_js(why)
    } else {
        s.push_str("undefined")
    }
    s.push_str(")");
    let end = last_lines(&answer.output, 5);
    if !end.is_empty() {
        s.push_str(": ");
        s.push_js(&end)
    }
    s
}
fn aborted(flag: Option<&AtomicBool>) -> bool {
    flag.is_some_and(|c| c.load(Ordering::Acquire))
}

// Keep the leader unreaped until EOF, so even if a script exits before its
// child we still own its process group when the deadline expires.
struct Group(Option<Child>);
impl Drop for Group {
    fn drop(&mut self) {
        let Some(mut child) = self.0.take() else {
            return;
        };
        let pid = Pid::from_raw(child.id() as i32).unwrap();
        if kill_process_group(pid, Signal::KILL).is_err() {
            let _ = child.kill();
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(250) {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

fn signal(n: i32) -> String {
    macro_rules! names { ($($sig:ident),*)=> {match n { $(libc::$sig=>stringify!($sig).into(),)* _=>n.to_string() }} }
    names!(
        SIGHUP, SIGINT, SIGQUIT, SIGILL, SIGTRAP, SIGABRT, SIGBUS, SIGFPE, SIGKILL, SIGUSR1,
        SIGSEGV, SIGUSR2, SIGPIPE, SIGALRM, SIGTERM, SIGXCPU, SIGXFSZ, SIGVTALRM, SIGPROF, SIGSYS
    )
}

/// One pipe preserves write order across stdout and stderr. Drain while the
/// program runs; a continuous writer must not starve cancellation or the timer.
pub(crate) fn stream(
    mut cmd: Command,
    output: &mut dyn FnMut(&str),
    keep: usize,
    timeout_ms: Option<u64>,
    cancelled: Option<&AtomicBool>,
) -> io::Result<(JsString, Option<String>)> {
    let (mut reader, writer) = io::pipe()?;
    fcntl_setfl(&reader, fcntl_getfl(&reader)? | OFlags::NONBLOCK)?;
    let child = cmd
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(writer.try_clone()?)
        .stderr(writer)
        .spawn()
        .map_err(|e| {
            let file = Path::new(cmd.get_program());
            let code = match e.raw_os_error() {
                Some(libc::ENOENT) => " ENOENT",
                Some(libc::EACCES) => " EACCES",
                Some(libc::ENOEXEC) => " ENOEXEC",
                _ => "",
            };
            io::Error::new(e.kind(), format!("spawn {}{code} ({e})", file.display()))
        })?;
    let mut group = Group(Some(child));
    drop(cmd);
    let mut tail = vec![];
    let mut buf = [0; 16384];
    let start = Instant::now();
    let failure = loop {
        if aborted(cancelled) {
            break Some("aborted".into());
        }
        if let Some(ms) = timeout_ms
            && start.elapsed() >= Duration::from_millis(ms)
        {
            break Some(format!("timed out after {} s", number(ms as f64 / 1000.)));
        }
        match reader.read(&mut buf) {
            Ok(0) => {
                if let Some(status) = group.0.as_mut().unwrap().try_wait()? {
                    group.0.take();
                    break if status.success() {
                        None
                    } else if let Some(code) = status.code() {
                        Some(format!("exit code {code}"))
                    } else {
                        Some(format!("signal {}", signal(status.signal().unwrap())))
                    };
                }
            }
            Ok(n) => {
                let text = String::from_utf8_lossy(&buf[..n]);
                output(&text);
                tail.extend(text.encode_utf16());
                tail.drain(..tail.len().saturating_sub(keep));
                continue;
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(e),
        }
        thread::sleep(Duration::from_millis(5));
    };
    Ok((JsString::from_utf16(tail), failure))
}
