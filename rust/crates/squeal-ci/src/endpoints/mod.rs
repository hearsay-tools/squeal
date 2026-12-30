//! Bounded endpoint hashing child process (`endpoints-child`, `032-25`).
mod hash;
use crate::withheld::strings;
pub use hash::{blobs_of, committed_inputs, here, object_format};
use squeal_hosts::process::group::{Signal, spawn_stdio};
use squeal_json::{Value, object, parse, to_string};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub const ENDPOINTS_CHILD: &str = "endpoints-child";
const IPC: &str = "SQUEAL_CI_ENDPOINT_PIPE";
fn send(v: Value) -> Result<(), String> {
    writeln!(io::stdout().lock(), "{}", to_string(&v)).map_err(|e| e.to_string())
}
// The recorder holds the request pipe open through receive(). Even SIGKILL
// closes it. Only a group leader can own the endpoint subprocesses here.
#[allow(unsafe_code)]
fn watch_recorder() -> io::Result<()> {
    // SAFETY: no pointers. A live leader pins its own process group id.
    if unsafe { libc::getpgrp() == libc::getpid() } {
        thread::Builder::new().spawn(|| {
            if matches!(io::stdin().read(&mut [0]), Ok(0)) {
                // SAFETY: signal only our own group, including blocking git.
                unsafe { libc::kill(0, libc::SIGKILL) };
            }
        })?;
    }
    Ok(())
}
/// A private newline-delimited pipe, not an argv path list.
pub fn serve_end() -> i32 {
    if std::env::var(IPC).as_deref() != Ok("1") {
        return 2;
    }
    let work = || -> Result<Value, String> {
        let mut text = String::new();
        io::stdin()
            .read_line(&mut text)
            .map_err(|e| e.to_string())?;
        watch_recorder().map_err(|e| e.to_string())?;
        let work = parse(&text).map_err(|e| e.to_string())?;
        let root = std::env::current_dir().map_err(|e| e.to_string())?;
        hash::hash_end(&root, &work, send)
    };
    let reply = match work() {
        Ok(result) => object! {"result"=>result},
        Err(e) => object! {"error"=>e},
    };
    i32::from(send(reply).is_err())
}
fn pipe_error(e: io::Error) -> String {
    if e.kind() == io::ErrorKind::NotFound {
        "ENOENT".into()
    } else {
        e.to_string()
    }
}
/// Spawn before creating either pump: a missing executable has exactly one
/// return path. Neither a blocked write nor an inherited pipe delays abort.
pub fn hash_in_child(
    exe: &Path,
    root: &Path,
    work: &Value,
    stop: Option<&AtomicBool>,
) -> Result<Value, String> {
    let (input, lease) = io::pipe().map_err(pipe_error)?;
    let mut writer = lease.try_clone().map_err(pipe_error)?;
    let (reader, output) = io::pipe().map_err(pipe_error)?;
    let group = spawn_stdio(
        Command::new(exe)
            .args(["ci", ENDPOINTS_CHILD])
            .current_dir(root)
            .env(IPC, "1")
            .stdin(input)
            .stdout(output)
            .stderr(Stdio::null()),
    )
    .map_err(pipe_error)?;
    let (tx, rx) = mpsc::channel();
    let errors = tx.clone();
    let request = to_string(work);
    thread::spawn(move || {
        if let Err(e) = writeln!(writer, "{request}") {
            let _ = errors.send(Err(e.to_string()));
        }
    });
    thread::spawn(move || {
        for line in BufReader::new(reader).lines() {
            let msg = line
                .map_err(pipe_error)
                .and_then(|s| parse(&s).map_err(|e| e.to_string()));
            if tx.send(msg).is_err() {
                return;
            }
        }
    });
    let result = receive(&rx, stop);
    drop(lease);
    if result.is_err() {
        let _ = group.kill(Signal::KILL);
    }
    // GroupProcess::drop reaps synchronously. A blocked kernel read must not
    // hold the recording parent, even during teardown.
    thread::spawn(move || drop(group));
    result
}
fn receive(
    rx: &mpsc::Receiver<Result<Value, String>>,
    stop: Option<&AtomicBool>,
) -> Result<Value, String> {
    let start = Instant::now();
    let mut limit = 10.;
    let mut begun = None;
    let mut total = 0;
    let mut done = 0;
    loop {
        if stop.is_some_and(|s| s.load(Ordering::Acquire)) {
            return Err("aborted".into());
        }
        if start.elapsed().as_secs_f64() >= limit {
            let progress = if begun.is_some() {
                format!("{done} of {total} paths")
            } else {
                "before it listed the paths".into()
            };
            return Err(format!(
                "hashing the checkout passed its limit of {limit:.1} s ({progress})"
            ));
        }
        let msg = match rx.recv_timeout(Duration::from_millis(25)) {
            Ok(m) => m?,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => return Err("its process ended without a result".into()),
        };
        if let Some(result) = msg.get("result") {
            return Ok(result.clone());
        }
        if let Some(e) = msg["error"].as_str() {
            return Err(e.into());
        }
        if let Some(n) = msg["begin"].as_i64() {
            total = n;
            begun = Some(Instant::now());
        } else if let Some(n) = msg["hashed"].as_i64() {
            done += n;
            if let Some(time) = begun
                && done >= total.min(64)
                && done > 0
            {
                limit = (4. * time.elapsed().as_secs_f64() * total as f64 / done as f64).max(10.);
            }
        } else {
            return Err("invalid endpoint response".into());
        }
    }
}
pub fn endpoints_before(exe: &Path, root: &Path) -> Result<Value, String> {
    hash_in_child(exe, root, &object! {"commit"=>Value::Null}, None)
}
pub fn endpoints_after(
    exe: &Path,
    root: &Path,
    before: &Value,
    signed: &[String],
) -> Result<Value, String> {
    let paths = strings(&before["paths"]);
    let held: std::collections::HashSet<_> = paths.iter().collect();
    let more: Vec<_> = signed
        .iter()
        .filter(|s| !held.contains(s))
        .cloned()
        .collect();
    hash_in_child(
        exe,
        root,
        &object! {"commit"=>before["commit"].clone(),"paths"=>paths,"reads"=>more},
        None,
    )
}
