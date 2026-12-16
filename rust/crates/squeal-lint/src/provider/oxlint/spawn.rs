//! The host's independent group kills survivors before reaping the leader. Private files
//! avoid waiting for a grandchild holding a pipe, including on guard expiry.
use super::*;
use squeal_hosts::process::group::{GroupProcessOptions, Signal, start_group};
use std::{
    hash::{BuildHasher, RandomState},
    io,
    os::unix::fs::DirBuilderExt,
    thread,
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Embed the existing plain JS module, not a second version of its Node hooks.
fn preload() -> &'static str {
    include_str!("../../../../../../src/core/lint/provider/oxlint/preload.ts")
        .split_once("export const PRELOAD_SOURCE = String.raw`")
        .expect("oxlint preload source")
        .1
        .split_once("`;\n")
        .expect("oxlint preload end")
        .0
}
#[derive(Default)]
pub(super) struct Process {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub observed: Option<Value>,
    pub failure: Option<String>,
    pub timed_out: bool,
}
impl OxlintOptions {
    pub(super) fn spawn(
        &self,
        command: &Path,
        args: Vec<OsString>,
        observe: Option<(&Path, &str)>,
    ) -> io::Result<Process> {
        let dir = self.temp.join(format!(
            "squeal-oxlint-{:016x}",
            RandomState::new().hash_one(())
        ));
        fs::DirBuilder::new().mode(0o700).create(&dir)?;
        let scratch = Scratch(dir);
        let dir = &scratch.0;
        let report = dir.join("report.json");
        let mut options = GroupProcessOptions {
            command: command.into(),
            args,
            cwd: self.root.clone(),
            env: self.env.clone(),
            stdout: dir.join("out"),
            stderr: dir.join("err"),
            nice: 0,
            idle_io: false,
        };
        // A hook may be running inside a different checkout (fs/git.ts).
        if command == Path::new("git") {
            for key in [
                "GIT_DIR",
                "GIT_WORK_TREE",
                "GIT_INDEX_FILE",
                "GIT_COMMON_DIR",
                "GIT_OBJECT_DIRECTORY",
            ] {
                options.env.remove(OsStr::new(key));
            }
            options.env.insert("GIT_OPTIONAL_LOCKS".into(), "0".into());
        }
        if let Some((package, format)) = observe {
            let module = dir.join("preload.mjs");
            fs::write(&module, preload())?;
            options
                .args
                .splice(0..0, ["--import".into(), module.into()]);
            options
                .env
                .insert("SQUEAL_OXLINT_OBSERVE".into(), report.clone().into());
            options
                .env
                .insert("SQUEAL_OXLINT_PACKAGE".into(), package.into());
            options
                .env
                .insert("SQUEAL_OXLINT_FORMAT".into(), format.into());
        }
        let mut group = start_group(&options);
        if command == self.node {
            self.live_pid.observe(&group);
        }
        let start = Instant::now();
        let (exit, guard) = loop {
            if let Some(exit) = group.try_wait() {
                break (exit, false);
            }
            if start.elapsed() >= self.guard {
                group.kill(Signal::KILL)?;
                break (group.wait(), true);
            }
            thread::sleep(Duration::from_millis(2));
        };
        // If a completed child beat the waiter, use its exit, never a timer alone.
        let timed_out = guard && exit.signal == Some(9);
        let failure = if timed_out {
            Some(format!(
                "timed out after {} s",
                squeal_json::number(self.guard.as_secs_f64())
            ))
        } else if let Some(e) = exit.error {
            Some(format!("oxlint did not start: {e}"))
        } else {
            exit.signal
                .map(|s| format!("oxlint ended by {}", signal_name(s)))
        };
        let read = |p: &Path| fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned());
        if failure.is_some() && !options.stdout.exists() {
            return Ok(Process {
                failure,
                timed_out,
                ..Default::default()
            });
        }
        Ok(Process {
            code: exit.code,
            stdout: read(&options.stdout)?,
            stderr: read(&options.stderr)?,
            observed: fs::read_to_string(report)
                .ok()
                .and_then(|s| squeal_json::parse(&s).ok()),
            failure,
            timed_out,
        })
    }
}
fn signal_name(n: i32) -> String {
    match n {
        1 => "SIGHUP",
        2 => "SIGINT",
        3 => "SIGQUIT",
        6 => "SIGABRT",
        9 => "SIGKILL",
        11 => "SIGSEGV",
        13 => "SIGPIPE",
        15 => "SIGTERM",
        _ => return n.to_string(),
    }
    .into()
}
