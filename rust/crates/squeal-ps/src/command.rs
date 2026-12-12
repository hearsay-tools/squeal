//! `psCommand` (`src/cli/ps.ts`; spec 014 D1, spec 021 D5): `squeal ps [--repo] [--full]
//! [--json] [--locks]` with every input injected, so the golden and the binary call the same
//! entry. It exits 0 without a flag, 1 with any, 2 on a usage error and 3 with no verdict.
//!
//! The text form of the snapshot (`render.ts`) is not in this build: `squeal ps` without
//! `--json` and without `--locks` exits 2 after the checks TypeScript makes first.

use crate::snapshot::installed::NodeVersion;
use std::io::Write;
use std::path::Path;

use squeal_presence::host::{HostEnv, user_config_path, xdg_path};

use crate::PsSource;
use crate::model::checkouts::CheckoutReads;
use crate::model::locks::{read_locks, render_locks};
use crate::model::path::{join, normalize};
use crate::model::types::PsPlaces;
use crate::snapshot::json::{locks_json, snapshot_json};
use crate::snapshot::window::{ContainerLister, SAMPLE_MS, SnapshotOptions, take_snapshot};

const USAGE: &str = "usage: squeal ps [--repo] [--full] [--json] [--locks]\n";

/// What the command reads and writes beside its arguments (`CliIo`).
pub struct PsIo<'a> {
    pub stdout: &'a mut dyn Write,
    pub stderr: &'a mut dyn Write,
    /// The directory it runs in, absolute.
    pub cwd: &'a str,
    /// One environment variable, `None` when unset (`io.env`).
    pub env: &'a dyn Fn(&str) -> Option<String>,
    /// The epoch clock (`io.now`).
    pub now: &'a dyn Fn() -> f64,
}

/// `PsCommandOptions`, and the reads of the process TypeScript takes from Node.
pub struct PsCommandOptions<'a> {
    /// `process.platform`.
    pub platform: &'a str,
    /// The source of `platform`; `None` where `ps` covers none.
    pub source: Option<&'a dyn PsSource>,
    /// `performance.now`.
    pub mono: &'a dyn Fn() -> f64,
    pub wait: &'a dyn Fn(f64),
    pub temp_dir: &'a str,
    pub uid: f64,
    /// `os.homedir()`, read only where `HOME` is unset or empty.
    pub home_dir: &'a dyn Fn() -> String,
    /// Lists the managed containers; `None`: none are listed and the key is left out.
    pub containers: Option<ContainerLister<'a>>,
    /// What `readCheckouts` reads of its process (`XDG_CACHE_HOME` from `process.env`).
    pub checkouts: &'a CheckoutReads<'a>,
    /// The Node version a Codex runtime's floor is compared with, read when one is.
    pub node: NodeVersion<'a>,
}

struct PsArgs {
    repo: bool,
    full: bool,
    json: bool,
    locks: bool,
}

/// `psCommand(args, io, options)`: the exit code.
pub fn ps_command(args: &[String], io: &mut PsIo<'_>, options: PsCommandOptions<'_>) -> u8 {
    let parsed = match parse_args(args) {
        Ok(parsed) => parsed,
        Err(problem) => {
            let _ = write!(io.stderr, "squeal ps: {problem}\n\n{USAGE}");
            return 2;
        }
    };
    let platform = options.platform;
    let Some(source) = options.source else {
        let _ = writeln!(
            io.stderr,
            "squeal ps: {platform} is not covered; squeal ps runs on Linux and macOS"
        );
        return 3;
    };
    let cwd = resolve(io.cwd);
    let common_dir = common_dir_of(&cwd);
    if parsed.repo && common_dir.is_none() {
        let _ = write!(
            io.stderr,
            "squeal ps --repo: {cwd} is not inside a git repository\n\n{USAGE}"
        );
        return 2;
    }
    let places = places_of(
        io.env,
        common_dir,
        options.uid,
        options.temp_dir,
        options.home_dir,
    );
    if parsed.locks {
        return locks_command(&parsed, io, platform, source, &places, &cwd);
    }
    if !parsed.json {
        let _ = writeln!(
            io.stderr,
            "squeal ps: the text form is not in this build; use --json (spec 032 D10)"
        );
        return 2;
    }
    let now = io.now;
    let snapshot = take_snapshot(SnapshotOptions {
        source,
        places: &places,
        full: parsed.full,
        repo: parsed.repo,
        sample_ms: SAMPLE_MS,
        now,
        mono: options.mono,
        wait: options.wait,
        containers: options.containers,
        checkouts: options.checkouts,
        node: options.node,
    });
    match snapshot {
        Err(message) => {
            // Exit 1 says a flag holds; a snapshot that failed has no answer.
            let _ = writeln!(io.stderr, "squeal ps: no snapshot: {message}");
            3
        }
        Ok(shape) => {
            let _ = writeln!(io.stdout, "{}", snapshot_json(&shape));
            if shape.flags == 0.0 { 0 } else { 1 }
        }
    }
}

fn parse_args(args: &[String]) -> Result<PsArgs, String> {
    let known = ["--repo", "--full", "--json", "--locks"];
    if let Some(unknown) = args.iter().find(|a| !known.contains(&a.as_str())) {
        return Err(format!("unknown option \"{unknown}\""));
    }
    let has = |a: &str| args.iter().any(|x| x == a);
    if has("--locks") && has("--full") {
        return Err("--full does not apply to --locks".to_owned());
    }
    Ok(PsArgs {
        repo: has("--repo"),
        full: has("--full"),
        json: has("--json"),
        locks: has("--locks"),
    })
}

/// Spec 021 D5: the write-lock holders of each store, from `/proc/locks`; exit 3 without it.
fn locks_command(
    parsed: &PsArgs,
    io: &mut PsIo<'_>,
    platform: &str,
    source: &dyn PsSource,
    places: &PsPlaces,
    cwd: &str,
) -> u8 {
    if platform != "linux" {
        let _ = writeln!(
            io.stderr,
            "squeal ps --locks: {platform} has no /proc/locks; lock holders are read on Linux only"
        );
        return 3;
    }
    match read_locks(source, places, parsed.repo) {
        Ok(locks) => {
            if parsed.json {
                let _ = writeln!(io.stdout, "{}", locks_json(&locks));
            } else {
                let text = render_locks(&locks, cwd);
                let _ = io.stdout.write_all(text.to_string_lossy().as_bytes());
            }
            0
        }
        Err(error) => {
            let _ = writeln!(io.stderr, "squeal ps --locks: no answer: {error}");
            3
        }
    }
}

/// The git common dir of the worktree around `cwd`; `None` outside one, or when its `.git`
/// cannot be read.
fn common_dir_of(cwd: &str) -> Option<String> {
    let root = squeal_store::layout::find_worktree_root(Path::new(cwd))?;
    let common = squeal_store::layout::resolve_common_dir(&root).ok()??;
    Some(common.to_string_lossy().into_owned())
}

/// `placesOf(env, commonDir, options)`.
fn places_of(
    env: &dyn Fn(&str) -> Option<String>,
    common_dir: Option<String>,
    uid: f64,
    temp_dir: &str,
    home_dir: &dyn Fn() -> String,
) -> PsPlaces {
    let host = HostEnv::from_env(env, home_dir);
    let user_config = user_config_path(&host).to_string_lossy().into_owned();
    let home = host.home.unwrap_or_default();
    let state = xdg_path(env("XDG_STATE_HOME").as_deref())
        .map(str::to_owned)
        .unwrap_or_else(|| join(&[&home, ".local", "state"]));
    PsPlaces {
        uid,
        user_config,
        runtime_dir: xdg_path(host.xdg_runtime_dir.as_deref()).map(str::to_owned),
        temp_dir: temp_dir.to_owned(),
        common_dir,
        checkouts_root: None,
        remote_machines: Some(join(&[&state, "squeal", "remote-machines.json"])),
        home,
    }
}

/// `path.resolve(cwd)` of an absolute `cwd`: normalized, without a trailing `/`.
fn resolve(cwd: &str) -> String {
    let normal = normalize(cwd);
    match normal.strip_suffix('/') {
        Some(rest) if !rest.is_empty() => rest.to_owned(),
        _ => normal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::reads::pool_dirs;

    #[test]
    fn ps_looks_in_the_fallback_pool_and_any_distinct_runtime_pool() {
        let env = |key: &str| match key {
            "HOME" => Some("/caller".into()),
            "XDG_CONFIG_HOME" => Some("/settings".into()),
            "XDG_RUNTIME_DIR" => Some("/run/./caller".into()),
            _ => None,
        };
        let places = places_of(&env, None, 42.0, "/temp", &|| panic!("HOME is set"));
        assert_eq!(places.user_config, "/settings/squeal/config.json");
        assert_eq!(
            pool_dirs(&places),
            ["/temp/squeal-42", "/run/caller/squeal"]
        );
        for value in [None, Some(""), Some("relative")] {
            let env = |key: &str| match key {
                "XDG_CONFIG_HOME" | "XDG_RUNTIME_DIR" | "XDG_STATE_HOME" => {
                    value.map(str::to_owned)
                }
                _ => None,
            };
            let places = places_of(&env, None, 42.0, "/temp", &|| "/fallback".into());
            assert_eq!(places.user_config, "/fallback/.config/squeal/config.json");
            assert_eq!(
                places.remote_machines.as_deref(),
                Some("/fallback/.local/state/squeal/remote-machines.json")
            );
            assert_eq!(places.runtime_dir, None);
            assert_eq!(pool_dirs(&places), ["/temp/squeal-42"]);
        }
    }
}
