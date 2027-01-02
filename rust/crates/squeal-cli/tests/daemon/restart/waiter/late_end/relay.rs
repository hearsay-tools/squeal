//! One fast Stop through a relay in front of the daemon's socket. It passes
//! every call on and spoils only the admission, the call that ends the turn.
use super::*;
use std::{
    io::{self, Read},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
};

const NATIVE: u8 = 12;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Fault {
    None,
    /// Busy, without asking the daemon.
    Refuse,
    /// The daemon answers, the hook only sees the connection close.
    Lose,
}

pub(super) fn frame(stream: &mut UnixStream) -> io::Result<Vec<u8>> {
    let mut frame = vec![0; 4];
    stream.read_exact(&mut frame)?;
    let len = u32::from_be_bytes(frame[..].try_into().unwrap()) as usize;
    frame.resize(4 + len, 0);
    stream.read_exact(&mut frame[4..])?;
    Ok(frame)
}

/// Whether this call was the admission. A ping ends at the missing request.
fn pass(mut client: UnixStream, real: &Path, fault: Fault) -> io::Result<bool> {
    let mut up = UnixStream::connect(real)?;
    client.write_all(&frame(&mut up)?)?;
    let request = frame(&mut client)?;
    let body = String::from_utf8_lossy(&request[5..]).into_owned();
    let admission = request[4] == NATIVE && body.contains(r#"["admit","#);
    if admission && fault == Fault::Refuse {
        let token = parse(&body).unwrap()[3].as_str().unwrap().to_owned();
        let reply = format!(r#"[1,"{token}",false,0]"#);
        client.write_all(&(reply.len() as u32).to_be_bytes())?;
        client.write_all(reply.as_bytes())?;
        return Ok(true);
    }
    up.write_all(&request)?;
    let reply = frame(&mut up)?;
    if !admission || fault == Fault::None {
        client.write_all(&reply)?;
    }
    Ok(admission)
}

/// The folder of the sockets below another runtime folder.
pub(in super::super) fn place(repo: &Repo) -> PathBuf {
    let dir = repo.runtime.join("relay").join("squeal");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .unwrap();
    dir
}

/// Passes every call on and closes after the answer. Counts the calls.
pub(in super::super) fn closing(
    path: &Path,
    real: &Path,
) -> (impl Fn() -> usize + use<>, impl FnOnce() + use<>) {
    let listener = UnixListener::bind(path).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let (real, path, seen) = (real.to_owned(), path.to_owned(), calls.clone());
    let over = Arc::new(AtomicUsize::new(0));
    let ends = over.clone();
    let passes = thread::spawn(move || {
        for client in listener.incoming() {
            if ends.load(Relaxed) > 0 {
                break;
            }
            seen.fetch_add(1, Relaxed);
            let _ = pass(client.unwrap(), &real, Fault::None);
        }
    });
    let done = move || {
        over.store(1, Relaxed);
        UnixStream::connect(&path).unwrap();
        passes.join().unwrap();
    };
    (move || calls.load(Relaxed), done)
}

pub(super) fn through(repo: &Repo, layout: &Scratch, fault: Fault) -> Output {
    let real = layout.socket().unwrap();
    let dir = place(repo);
    let runtime = dir.parent().unwrap().to_owned();
    let path = dir.join(real.file_name().unwrap());
    let listener = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let spoiled = AtomicUsize::new(0);
    let out = thread::scope(|scope| {
        scope.spawn(|| {
            for client in listener.incoming() {
                let client = client.unwrap();
                // The hook is done: the last connection only ends this loop.
                if spoiled.load(Relaxed) > 1 {
                    break;
                }
                if pass(client, &real, fault).unwrap_or(false) {
                    spoiled.fetch_add(1, Relaxed);
                }
            }
        });
        let extra = object! {"stop_hook_active" => false};
        let mut child = repo
            .cli()
            .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
            .env("XDG_RUNTIME_DIR", &runtime)
            .args(["hook", "claude-code", "stop"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let payload = claude_payload("Stop", extra);
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(payload.as_bytes()).unwrap();
        drop(stdin);
        let out = child.wait_with_output().unwrap();
        let seen = spoiled.swap(2, Relaxed);
        UnixStream::connect(&path).unwrap();
        assert_eq!(seen, 1, "one admission: {out:?}");
        out
    });
    fs::remove_dir_all(&runtime).unwrap();
    out
}
