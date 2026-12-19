//! Foreground daemon and the detached clone entry. The latter gets no session
//! environment: each worktree supplies its own settings over the socket.
mod settings;
use crate::Io;
pub(super) use settings::settings;
use squeal_daemon::{
    scratch::Scratch,
    service,
    socket::{self, Lifecycle},
};
use std::{
    io,
    path::Path,
    thread,
    time::{Duration, Instant},
};

fn report(io: &mut Io<'_>, result: io::Result<()>) -> u8 {
    match result {
        Ok(()) => 0,
        Err(error) => {
            let _ = writeln!(io.stderr, "squeal daemon: {error}");
            1
        }
    }
}

pub(super) fn child(name: &str, args: &[String], io: &mut Io<'_>) -> u8 {
    let [common] = args else { return 2 };
    let common = Path::new(common);
    let Some(anchor) = common
        .parent()
        .filter(|_| common.is_absolute() && common.ends_with(".git"))
    else {
        return 2;
    };
    report(
        io,
        service::serve_live(anchor, name == "--serve-live-inherited", None),
    )
}

fn arguments(args: &[String]) -> Option<(&Path, Duration)> {
    let (root, rest) = args.split_first()?;
    if root.is_empty() || root.starts_with('-') {
        return None;
    }
    let ms = match rest {
        [] => 0,
        [flag, ms] if flag == "--await-lock" && ms.bytes().all(|b| b.is_ascii_digit()) => {
            ms.parse().ok()?
        }
        _ => return None,
    };
    (ms <= 3_600_000).then(|| (Path::new(root), Duration::from_millis(ms)))
}

pub(super) fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    let Some((root, wait)) = arguments(args) else {
        let _ = writeln!(io.stderr, "usage: squeal daemon <root> [--await-lock <ms>]");
        return 2;
    };
    report(io, foreground(root, wait))
}

fn foreground(root: &Path, wait: Duration) -> io::Result<()> {
    let root = root.canonicalize()?;
    let settings = settings(&root)?;
    let end = Instant::now() + wait;
    loop {
        match service::serve_live(&root, false, Some(settings.clone())) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                if Instant::now() >= end {
                    let layout = Scratch::open_live(&root)?;
                    let owner = socket::ping(&layout, Instant::now() + Duration::from_secs(2))?;
                    return if owner.lifecycle == Lifecycle::Ready {
                        Ok(())
                    } else {
                        Err(e)
                    };
                }
                thread::sleep(
                    end.saturating_duration_since(Instant::now())
                        .min(Duration::from_millis(20)),
                );
            }
            result => return result,
        }
    }
}
