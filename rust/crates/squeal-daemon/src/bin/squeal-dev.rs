//! Private Wave 6 driver. See service/NOTES.md. Never reads the ambient
//! worktree session, never discovers a target owner for a mutation.
#[path = "squeal_dev/bench.rs"]
mod bench;
#[path = "squeal_dev/hook/mod.rs"]
mod hook;
#[path = "squeal_dev/tunnel.rs"]
mod tunnel;

use squeal_daemon::{
    VERSION,
    launch::{self, Launch, Mode},
    scratch::Scratch,
    service,
    socket::{self, Lifecycle, Pong, Refusal, Reply, Request, Settings},
};
use squeal_json::object;
use squeal_store::repos::TestFileRef;
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    io::{self, Read},
    path::Path,
    process::ExitCode,
    time::{Duration, Instant},
};

squeal_daemon::install_daemon_allocator!();

fn main() -> ExitCode {
    let origin = Instant::now();
    if let Err(e) = squeal_daemon::allocator::for_sqlite() {
        eprintln!("squeal: {e}");
        return ExitCode::FAILURE;
    }
    let mut args = env::args_os().skip(1);
    let op = args.next();
    if op.as_deref() == Some(std::ffi::OsStr::new("hook")) {
        return ExitCode::from(hook::run(origin, args).unwrap_or(0));
    }
    if op.as_deref().and_then(|op| op.to_str()) == Some("remote-tunnel") {
        let args = args
            .map(OsString::into_string)
            .collect::<Result<Vec<_>, _>>();
        return ExitCode::from(tunnel::run(&args.unwrap_or_default()));
    }
    let inherited =
        |run: fn(&[OsString]) -> io::Result<()>| match run(&args.take(5).collect::<Vec<_>>()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    if op.as_deref().and_then(|op| op.to_str()) == Some(socket::pair::ENTRY) {
        return inherited(socket::pair::inherited);
    }
    // Caught owner failures and rejected inputs must not expose session data.
    std::panic::set_hook(Box::new(|_| eprintln!("development command failed")));
    if let Some(name @ ("bench-run" | "bench-status")) = op.as_deref().and_then(|o| o.to_str()) {
        let args = env::args_os()
            .skip(2)
            .map(OsString::into_string)
            .collect::<Result<Vec<_>, _>>();
        return ExitCode::from(
            bench::run(origin, name == "bench-run", &args.unwrap_or_default()).unwrap_or(3),
        );
    }
    let (value, code) = match command() {
        Ok(data) => (data, ExitCode::SUCCESS),
        Err(reason) => (object! {"error"=>format!("{reason:?}")}, ExitCode::FAILURE),
    };
    println!("{}", squeal_json::to_string(&value));
    code
}
fn command() -> Reply {
    let args: Vec<String> = env::args_os()
        .skip(1)
        .map(|a| a.into_string().map_err(|_| Refusal::Invalid))
        .collect::<Result<_, _>>()?;
    let [op, anchor, rest @ ..] = args.as_slice() else {
        return Err(Refusal::Invalid);
    };
    let root = Path::new(anchor);
    if matches!(op.as_str(), "serve" | "serve-inherited") {
        let inherited = op == "serve-inherited";
        match rest {
            [] => service::serve(root, inherited),
            [flag, ms] if flag == "--quiet-ms" => {
                let ms = ms.parse().map_err(|_| Refusal::Invalid)?;
                service::serve_with_quiet_after(root, inherited, Duration::from_millis(ms))
            }
            [flag, ms] if flag == "--broken-host" => {
                let ms = ms.parse().map_err(|_| Refusal::Invalid)?;
                service::broken::arm(Duration::from_millis(ms));
                service::serve(root, inherited)
            }
            [flag, fifo] if flag == "--held" && inherited => {
                let fifo = Path::new(fifo);
                service::serve_inherited_held(root, &|| held::after_bind(fifo))
            }
            _ => return Err(Refusal::Invalid),
        }
        .map_err(|_| Refusal::Failed)?;
        return Ok(object! {});
    }
    if rest.is_empty() && op == "init" {
        let scratch = Scratch::initialize(root).map_err(|_| Refusal::Invalid)?;
        return Ok(object! {"clone"=>scratch.clone_id()});
    }
    let scratch = Scratch::open(root).map_err(|_| Refusal::Invalid)?;
    let end = Instant::now() + Duration::from_secs(30);
    if rest.is_empty() {
        return match op.as_str() {
            "ensure" => {
                let mut launch = Launch::new(&env::current_exe().map_err(|_| Refusal::Failed)?);
                launch.args = vec!["serve-inherited".into(), anchor.into()];
                launch.runtime_dir = env::var_os("XDG_RUNTIME_DIR");
                launch.bus_address = env::var_os("DBUS_SESSION_BUS_ADDRESS");
                let ready = launch::ensure(&scratch, &launch, end, socket::ping)
                    .map_err(|_| Refusal::Unavailable)?;
                let mode = ready.launched.map(|mode| match mode {
                    Mode::Scope => "scope",
                    Mode::Setsid => "setsid",
                });
                Ok(object! {"server"=>ready.incarnation,"launched"=>mode})
            }
            "ping" => {
                let p = socket::ping(&scratch, end).map_err(|_| Refusal::Unavailable)?;
                let phase = match p.lifecycle {
                    Lifecycle::Ready => "ready",
                    Lifecycle::Starting => "starting",
                    Lifecycle::Stopping => "stopping",
                };
                Ok(
                    object! {"server"=>p.incarnation,"lifecycle"=>phase,"version"=>p.version,"clone"=>p.clone_id},
                )
            }
            _ => Err(Refusal::Invalid),
        };
    }
    let target = Pong {
        version: VERSION.into(),
        clone_id: scratch.clone_id().into(),
        incarnation: rest[0].clone(),
        lifecycle: Lifecycle::Ready,
    };
    let req = request(op, &rest[1..])?;
    socket::call(&scratch, &target, &req, end).map_err(|e| match e.kind() {
        io::ErrorKind::InvalidInput => Refusal::Invalid,
        _ => Refusal::Unavailable,
    })?
}

fn request(op: &str, args: &[String]) -> Result<Request, Refusal> {
    Ok(match (op, args) {
        ("shutdown", []) => Request::Shutdown,
        ("stats", []) => Request::Stats,
        ("register", [root, home, git, node, bundle, old @ ..]) if old.len() <= 1 => {
            Request::Register {
                settings: Settings {
                    root: root.into(),
                    home: home.into(),
                    git: git.into(),
                    node: node.into(),
                    bundle: bundle.into(),
                    env: environment()?,
                },
                replace: old.first().cloned(),
            }
        }
        ("unregister", [root, id]) => Request::Unregister {
            root: root.into(),
            registration: id.clone(),
        },
        ("status" | "refresh", [root, id, detail @ ..]) => {
            let files = match detail {
                [] => false,
                [s] if s == "files" => true,
                _ => return Err(Refusal::Invalid),
            };
            if op == "status" {
                Request::Status {
                    root: root.into(),
                    registration: id.clone(),
                    files,
                }
            } else {
                Request::Refresh {
                    root: root.into(),
                    registration: id.clone(),
                    files,
                    rest: false,
                }
            }
        }
        ("request", [root, id, ms, pairs @ ..])
            if pairs.len().is_multiple_of(2) && pairs.len() <= 2048 =>
        {
            let files = pairs
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| TestFileRef::new(&p[0], &p[1]))
                .collect();
            Request::Run {
                root: root.into(),
                registration: id.clone(),
                files,
                promote_ms: ms.parse().map_err(|_| Refusal::Invalid)?,
            }
        }
        _ => return Err(Refusal::Invalid),
    })
}

fn environment() -> Result<BTreeMap<OsString, OsString>, Refusal> {
    const MAX: usize = 256 * 1024;
    let mut input = String::new();
    io::stdin()
        .take(MAX as u64 + 1)
        .read_to_string(&mut input)
        .map_err(|_| Refusal::Invalid)?;
    if input.len() > MAX {
        return Err(Refusal::TooLarge);
    }
    let mut vars = BTreeMap::new();
    for entry in input.split_terminator('\0') {
        let (key, value) = entry.split_once('=').ok_or(Refusal::Invalid)?;
        if vars.len() >= 2048 || vars.insert(key.into(), value.into()).is_some() {
            return Err(Refusal::Invalid);
        }
    }
    Ok(vars)
}

/// 032-455 process fixture barrier, after bind and before the writers: one
/// byte from the test's private FIFO. Bounded: a test that never releases it
/// makes this daemon exit, never wait or linger.
mod held {
    use std::{
        fs::OpenOptions,
        io::Read,
        os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
        os::{fd::AsRawFd, unix::fs::PermissionsExt},
        path::Path,
        time::{Duration, Instant},
    };

    const LIMIT: Duration = Duration::from_secs(30);

    pub fn after_bind(fifo: &Path) {
        if !released(fifo) {
            std::process::exit(3);
        }
    }

    fn released(fifo: &Path) -> bool {
        // Read-write: the open never blocks and no writer close reads as EOF.
        let Ok(mut f) = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(fifo)
        else {
            return false;
        };
        let Ok(m) = f.metadata() else { return false };
        if !m.file_type().is_fifo()
            || m.uid() != rustix::process::geteuid().as_raw()
            || m.permissions().mode() & 0o077 != 0
        {
            return false;
        }
        let mut byte = [0];
        readable(&f, Instant::now() + LIMIT) && matches!(f.read(&mut byte), Ok(1)) && byte == *b"r"
    }

    /// Wait for input up to `end`, retrying only an interrupted poll.
    #[allow(unsafe_code)]
    fn readable(f: &std::fs::File, end: Instant) -> bool {
        loop {
            let ms = end.saturating_duration_since(Instant::now()).as_millis();
            if ms == 0 {
                return false;
            }
            let mut p = libc::pollfd {
                fd: f.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one valid pollfd for a descriptor `f` keeps open.
            let n = unsafe { libc::poll(&mut p, 1, ms.min(i32::MAX as u128) as i32) };
            match n {
                1 => return p.revents & libc::POLLIN != 0,
                0 => return false,
                _ if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted => {}
                _ => return false,
            }
        }
    }
}
