use super::{channel::Call, *};
use crate::{
    settings::number,
    tree_wire::{inside_root, unbase64},
};
use squeal_json::{array, object};
use squeal_wire::{Cancel, Method};
use std::{fs, io::Write, path::Path, time::Instant};

pub struct Run {
    call: Call,
    logs: PathBuf,
    started: Instant,
}
impl RemoteHost {
    /// Submit without waiting. The lane can send a cancellation, do another
    /// admission or start a concurrent slot while the report is outstanding.
    pub fn run(&self, files: Value, options: Value, logs: &Path) -> Result<Run> {
        let started = Instant::now();
        let d = self.launch.deadlines;
        let idle = options["timeoutMs"].is_null();
        let ms = if idle {
            d.run_idle_ms
        } else {
            (number(&options["timeoutMs"]).ok_or("expected timeoutMs")? as u64)
                .saturating_add(d.run_margin_ms)
        };
        let mut wire = without(&options, &["coverageFormat"])?;
        wire.insert("logDir", logs.to_str().ok_or("log directory is not UTF-8")?);
        if let Some(format) = self.format {
            wire.insert(
                "coverageFormat",
                match format {
                    ObjectFormat::Sha1 => "sha1",
                    ObjectFormat::Sha256 => "sha256",
                },
            );
        }
        wire.insert("alive", (d.alive_ms / 4).max(1) as f64);
        let call = self
            .channel
            .submit(Method::Run, vec![files, wire.into()], ms, idle)?;
        Ok(Run {
            call,
            logs: logs.into(),
            started,
        })
    }
    pub fn cancel(&self, run: &Run, which: Cancel, reason: Option<JsString>) -> Result<bool> {
        self.cancel_id(run.id(), which, reason)
    }
    /// Cancel on this session while another thread owns `Run::wait`.
    pub fn cancel_id(&self, id: i64, which: Cancel, reason: Option<JsString>) -> Result<bool> {
        cancel_reply(id, self.submit_cancel(id, which, reason)?)
    }
    /// A signal-only adapter must receive its cut before we wait for Stop.
    pub fn cancel_stop_id(&self, id: i64) -> Result<bool> {
        let stop = self.submit_cancel(id, Cancel::Stop, None)?;
        let signal = self.submit_cancel(id, Cancel::Signal, Some("stop".into()))?;
        let stop_found = cancel_reply(id, stop)?;
        let signal_found = cancel_reply(id, signal)?;
        Ok(stop_found && signal_found)
    }
    fn submit_cancel(&self, id: i64, which: Cancel, reason: Option<JsString>) -> Result<Call> {
        let mode = match which {
            Cancel::Signal => "signal",
            Cancel::Stop => "stop",
        };
        let mut args = vec![id.into(), mode.into()];
        args.extend(reason.map(Value::String));
        self.channel
            .submit(Method::Cancel, args, self.launch.deadlines.cancel_ms, false)
    }
}
fn cancel_reply(id: i64, call: Call) -> Result<bool> {
    call.wait()?
        .as_bool()
        .ok_or_else(|| format!("expected boolean cancel reply for run {id}").into())
}
impl Run {
    pub fn id(&self) -> i64 {
        self.call.id
    }
    pub fn wait(self) -> Result<Value> {
        let reply = match self.call.wait() {
            Err(Error::Lost { reason, timed_out }) => {
                let end = if timed_out { "timed-out" } else { "crashed" };
                return Ok(
                    object! {"end"=>end,"durationMs"=>self.started.elapsed().as_millis() as f64,"completedFiles"=>array![],"results"=>array![],"fileErrors"=>array![],"failure"=>reason},
                );
            }
            other => other?,
        };
        if let Some(logs) = reply["logs"].as_array() {
            for log in logs {
                if let (Some(name), Some(data)) = (log["name"].as_str(), log["data"].as_js_str())
                    && inside_root(name)
                {
                    // As on the JS proxy, missing logs never hide a report.
                    let _ = write_log(&self.logs, name, &unbase64(data));
                }
            }
        }
        Ok(without(&reply, &["logs"])?.into())
    }
}

// A log name is relative to the run, not to the daemon. Do not follow a
// symlink out of the directory, even if an earlier run left one there.
fn write_log(root: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    use rustix::fs::{Mode, OFlags, mkdirat, openat};
    fs::create_dir_all(root)?;
    let mut dir = fs::File::open(root)?;
    let mut parts = name.split('/').peekable();
    let flags = OFlags::CLOEXEC | OFlags::NOFOLLOW;
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            let fd = openat(
                &dir,
                part,
                flags | OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC | OFlags::NONBLOCK,
                Mode::from_raw_mode(0o666),
            )?;
            return fs::File::from(fd).write_all(bytes);
        }
        if let Err(e) = mkdirat(&dir, part, Mode::from_raw_mode(0o777))
            && e != rustix::io::Errno::EXIST
        {
            return Err(e.into());
        }
        dir = openat(
            &dir,
            part,
            flags | OFlags::DIRECTORY | OFlags::RDONLY,
            Mode::empty(),
        )?
        .into();
    }
    Ok(())
}
