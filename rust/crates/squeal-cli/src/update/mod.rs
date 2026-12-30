//! Confirmed hard cutover (032-346). No stop marks, migrations or warmup.
mod active;
mod bundle;
mod codex;
mod container;
mod harness;
mod install;
mod loaded;
mod release;
mod stop;
mod waiting;

use crate::Io;
use std::{
    io::{self, IsTerminal},
    path::PathBuf,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const USAGE: &str = "usage: squeal update [--yes] [--version <tag>] [--prerelease] [--check] [--rollback] [--source <url-or-dir>]";

pub(super) fn switching() -> bool {
    squeal_presence::host::program().is_ok_and(|bin| squeal_daemon::launch::switching(&bin))
}

pub(super) fn paused(command: &str, args: &[String], io: &mut Io<'_>) -> u8 {
    const NOTICE: &str =
        "Squeal is switching versions. Validation is paused until the next hook after the switch.";
    if command != "hook" {
        let _ = writeln!(io.stderr, "{NOTICE}");
        return 3;
    }
    if args.first().is_some_and(|s| s == "bind") {
        // Phased binds retry an unavailable host. `null` opts out permanently.
        if args.get(2).is_some_and(|s| s == "--phase") {
            return 1;
        }
        let _ = writeln!(io.stdout, "null");
    } else if args.get(1).is_some_and(|s| s == "session-start") {
        use squeal_json::{object, to_string};
        let output = if args[0] == "antigravity" {
            object! {"injectSteps" => vec![object! {"systemMessage" => object! {"systemMessage" => NOTICE}}]}
        } else {
            object! {"hookSpecificOutput" => object! {"hookEventName" => "SessionStart", "additionalContext" => NOTICE}}
        };
        let _ = writeln!(io.stdout, "{}", to_string(&output));
    }
    0
}

pub(super) fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    let Some(options) = Options::parse(args) else {
        let _ = writeln!(io.stderr, "{USAGE}");
        return 2;
    };
    match execute(options, io) {
        Ok(()) => 0,
        Err(e) => {
            let _ = writeln!(io.stderr, "squeal update: {e}");
            1
        }
    }
}

#[derive(Default)]
struct Options {
    yes: bool,
    check: bool,
    rollback: bool,
    prerelease: bool,
    version: Option<String>,
    source: Option<String>,
}
impl Options {
    fn parse(args: &[String]) -> Option<Self> {
        let mut o = Self::default();
        let mut args = args.iter();
        while let Some(flag) = args.next() {
            match flag.as_str() {
                "--yes" if !o.yes => o.yes = true,
                "--check" if !o.check => o.check = true,
                "--rollback" if !o.rollback => o.rollback = true,
                "--prerelease" if !o.prerelease => o.prerelease = true,
                "--version" if o.version.is_none() => {
                    let raw = args.next()?;
                    let version = raw.strip_prefix("squeal--v").unwrap_or(raw);
                    if !release::valid(version) {
                        return None;
                    }
                    o.version = Some(version.into());
                }
                "--source" if o.source.is_none() => o.source = Some(args.next()?.clone()),
                _ => return None,
            }
        }
        if o.source
            .as_ref()
            .is_some_and(|s| s.is_empty() || s.starts_with('-'))
            || (o.rollback && (o.version.is_some() || o.prerelease || o.source.is_some()))
        {
            return None;
        }
        Some(o)
    }
}

fn variable(io: &Io<'_>, key: &str) -> Option<String> {
    (io.env)(key).filter(|s| !s.is_empty())
}
struct Paths {
    home: PathBuf,
    data: PathBuf,
    native: PathBuf,
    launcher: PathBuf,
    owned: PathBuf,
    pi: PathBuf,
    open: PathBuf,
}
impl Paths {
    fn new(io: &Io<'_>) -> Result<Self> {
        let home = PathBuf::from(variable(io, "HOME").ok_or("HOME is not set")?);
        let path = |key, default: PathBuf| variable(io, key).map_or(default, PathBuf::from);
        let data = path("XDG_DATA_HOME", home.join(".local/share")).join("squeal");
        let native = path("SQUEAL_NATIVE_HOME", data.join("native"));
        let launcher = path("SQUEAL_BIN_DIR", home.join(".local/bin")).join("squeal");
        let owned = path("XDG_STATE_HOME", home.join(".local/state")).join("squeal/installed");
        if [&home, &data, &native, &launcher, &owned]
            .iter()
            .any(|p| !p.is_absolute())
        {
            return Err("expected absolute installation paths".into());
        }
        let pi =
            harness::config(io, "PI_CODING_AGENT_DIR", &home, ".pi/agent")?.join("settings.json");
        let open = harness::config(io, "XDG_CONFIG_HOME", &home, ".config")?
            .join("opencode/opencode.json");
        Ok(Self {
            pi,
            open,
            home,
            data,
            native,
            launcher,
            owned,
        })
    }
}

const ROLLED_BACK: &str = "TypeScript. Restart open harness sessions.";

fn execute(options: Options, io: &mut Io<'_>) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(30);
    let mut bundle = None;
    let pause = Duration::from_secs(1);
    let mut round = 1;
    loop {
        let until = (round > 1).then_some(end);
        let Err(e) = attempt(&options, io, until, &mut bundle) else {
            return Ok(());
        };
        if !e.is::<stop::InventoryChanged>() || round == 3 || Instant::now() + pause >= end {
            return Err(e);
        }
        round += 1;
        writeln!(io.stderr, "Daemon list changed; retrying ({round}/3).")?;
        std::thread::sleep(pause);
        if Instant::now() >= end {
            return Err(e);
        }
    }
}

fn attempt(
    options: &Options,
    io: &mut Io<'_>,
    until: Option<Instant>,
    bundle: &mut Option<bundle::Bundle>,
) -> Result<()> {
    let paths = Paths::new(io)?;
    let current = paths.native.join("current");
    if !options.check && paths.recover()? {
        writeln!(
            io.stdout,
            "Repaired an installation of Squeal that was interrupted."
        )?;
        if options.rollback && !current.is_symlink() {
            writeln!(io.stdout, "Activated {ROLLED_BACK}")?;
            return Ok(());
        }
    }
    let installed = match current.read_link() {
        Ok(path) => format!("native {}", path.display()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            install::launcher_status(&paths.launcher)?.into()
        }
        Err(e) => return Err(e.into()),
    };
    let release = release::Source::new(options, io)?;
    let rollback = if options.rollback {
        paths.rollback_target()?
    } else {
        None
    };
    if let Some(target) = &rollback {
        *bundle = target.verify(&paths, &release)?;
    }
    let host = active::Host::new(io, &paths)?;
    let list = if options.rollback && !options.check {
        let remaining = until.map(|end| end.saturating_duration_since(Instant::now()));
        host.settled(remaining.unwrap_or(waiting::LIMIT), io)?
    } else {
        host.discover()?
    };
    // A decline never needs network access. A read-only check can still
    // report the installation and active worktrees while offline.
    let desc = if options.check && !options.rollback && release.version.is_none() {
        match release.descriptor() {
            Ok(desc) => Some(desc),
            Err(e) => {
                writeln!(io.stderr, "Target version unavailable: {e}")?;
                None
            }
        }
    } else {
        None
    };
    writeln!(
        io.stdout,
        "Current: {installed} ({}); target: {} ({})",
        paths.launcher.display(),
        if options.rollback {
            rollback
                .as_ref()
                .map_or("TypeScript 0.1.x", |t| t.version.as_str())
        } else {
            desc.as_ref()
                .and_then(|d| d["version"].as_str())
                .unwrap_or_else(|| release.label())
        },
        release.platform
    )?;
    writeln!(
        io.stdout,
        "Switching stops all active Squeal daemons ({}) and flushes their stores:",
        list.len()
    )?;
    for item in &list {
        item.print(io)?;
    }
    // 032-446: a forward switch refuses while stable code still runs. A check
    // names those processes on stderr and leaves its stdout as it was.
    let stable = (!options.rollback).then(|| paths.stable(io)).transpose()?;
    if options.check {
        if let Err(e) = paths.check_install(io, options.rollback && bundle.is_none()) {
            writeln!(io.stderr, "squeal update: {e}")?;
        }
        if let Some(stable) = &stable {
            let found = host.loaded(stable, &list)?;
            if !found.is_empty() {
                writeln!(io.stderr, "{}", loaded::refusal(&found, true))?;
            }
        }
        return Ok(());
    }
    let legacy = list.iter().any(|p| p.kind == active::Kind::Ts);
    if !legacy && let Some(stable) = &stable {
        host.drain(stable, &list, true)?;
    }
    active::none_in_a_container(&list)?;
    let regular = release::stable()
        && current.is_symlink()
        && !options.rollback
        && !options.prerelease
        && options.version.is_none();
    if !options.yes && !regular && rollback.is_none() {
        write!(
            io.stderr,
            "Stop all listed daemons and switch installations? [y/N] "
        )?;
        io.stderr.flush()?;
        let mut line = String::new();
        if io::stdin().is_terminal() {
            io::stdin().read_line(&mut line)?;
        }
        if !matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            return Err("declined; use --yes for non-interactive runs".into());
        }
    }
    if !options.rollback && bundle.is_none() {
        *bundle = Some(bundle::Bundle::fetch(&release, &release.descriptor()?)?);
    }
    let plan = match bundle.as_ref() {
        Some(b) => paths.harnesses(io, b)?,
        None => install::Plan::new(),
    };
    let outcome = paths.switch(
        bundle.as_ref(),
        plan,
        rollback.as_ref(),
        || {
            if legacy && let Some(stable) = &stable {
                host.drain(stable, &list, true)?;
            }
            host.stop(&list, io, until)
        },
        || {
            stable
                .as_ref()
                .map_or(Ok(()), |s| host.drain(s, &[], false))
        },
    )?;
    let install::Outcome::Activated { approve_codex } = outcome else {
        writeln!(io.stdout, "Squeal is up to date. No daemons stopped.")?;
        return Ok(());
    };
    writeln!(
        io.stdout,
        "Activated {}",
        rollback.as_ref().map_or_else(
            || bundle.as_ref().map_or(ROLLED_BACK, |b| b.version.as_str()),
            |t| t.version.as_str()
        )
    )?;
    if rollback.is_some() {
        writeln!(
            io.stdout,
            "Restart open harness sessions. This version stays selected until you update."
        )?;
    }
    if approve_codex {
        writeln!(io.stdout, "{}", codex::APPROVE)?;
    }
    Ok(())
}
