//! The group owns the child until the final group signal and reap. Neither a blocked
//! write nor a partial output line may keep the caller from enforcing the deadline.
use super::*;
use squeal_hosts::process::group::{GroupProcess, spawn_stdio};
use std::{
    io::{self, BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
};

const BRIDGE: &str = r#"
import { Worker } from 'node:worker_threads';
import { resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { createConnection } from 'node:net';
import { once } from 'node:events';
const [, script, root, format, path] = process.argv;
const socket = createConnection(path);
await once(socket, 'connect');
const worker = new Worker(resolve(script), {workerData: {root, format}, execArgv: [],
    stdout: true, stderr: true});
worker.stdout.resume();
worker.stderr.resume();
const frame = m => JSON.stringify(m) + '\n';
let failed = false;
function fail(reason) {
    if (failed) return;
    failed = true;
    socket.write(frame({type:'failure', reason}), () => process.exit(1));
}
const threw = e => fail('the ESLint worker threw: ' + String(e?.message ?? e).split('\n')[0].trim());
worker.on('message', m => socket.write(frame(m)));
worker.on('error', threw).on('messageerror', threw);
worker.on('exit', code => fail('the ESLint worker exited with code ' + code));
const input = createInterface({input:socket, crlfDelay:Infinity});
input.on('close', () => process.exit(0));
input.on('line', line => worker.postMessage(JSON.parse(line)));
"#;

pub(super) enum Failure {
    Call(String),
    Thread(String),
    Timeout(String),
    Off(String),
}
impl Failure {
    pub fn reason(self) -> String {
        match self {
            Self::Call(s) | Self::Thread(s) | Self::Timeout(s) | Self::Off(s) => s,
        }
    }
}

pub(super) struct Thread {
    _group: GroupProcess,
    send: Sender<String>,
    frames: Receiver<Result<Value, String>>,
    opening: Option<Instant>,
    id: i64,
}
fn exited() -> Failure {
    Failure::Thread("the ESLint worker exited without a reply".into())
}
impl Thread {
    pub fn spawn(options: &EslintOptions, format: ObjectFormat) -> Result<Self, Failure> {
        Self::start(options, format).map_err(|e| {
            if e.kind() == io::ErrorKind::TimedOut {
                timeout(options.start_ms, None)
            } else {
                Failure::Thread(format!("the ESLint worker did not start: {e}"))
            }
        })
    }
    fn start(options: &EslintOptions, format: ObjectFormat) -> io::Result<Self> {
        let since = Instant::now();
        let format = match format {
            ObjectFormat::Sha1 => "sha1",
            ObjectFormat::Sha256 => "sha256",
        };
        let (group, reader) = socket::connect(options, since, |path| {
            let group = spawn_stdio(
                Command::new(&options.node)
                    .args(["--input-type=module", "-e", BRIDGE, "--"])
                    .arg(&options.script)
                    .arg(&options.root)
                    .arg(format)
                    .arg(path)
                    .env_clear()
                    .envs(&options.env)
                    .env("TSESTREE_SINGLE_RUN", "false")
                    .current_dir(&options.root)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null()),
            )?;
            options.live_pid.observe(&group);
            Ok(group)
        })?;
        let mut writer = reader.try_clone()?;
        let (send, requests) = mpsc::channel::<String>();
        thread::Builder::new().spawn(move || {
            for call in requests {
                if writer.write_all(call.as_bytes()).is_err() {
                    break;
                }
            }
        })?;
        let (tx, frames) = mpsc::channel();
        thread::Builder::new().spawn(move || {
            for line in BufReader::new(reader).lines() {
                let Ok(json) = line else { break };
                let message = squeal_json::parse(&json).map_err(|e| e.to_string());
                if tx.send(message).is_err() {
                    break;
                }
            }
        })?;
        Ok(Self {
            _group: group,
            opening: Some(since),
            send,
            frames,
            id: 0,
        })
    }
    /// A worker may have thrown asynchronously between calls.
    pub fn idle(&self) -> Result<(), Failure> {
        loop {
            match self.frames.try_recv() {
                Ok(frame) => {
                    checked(frame)?;
                }
                Err(TryRecvError::Disconnected) => return Err(exited()),
                Err(TryRecvError::Empty) => return Ok(()),
            }
        }
    }
    pub fn call(&mut self, message: Value, guard: u64, start: u64) -> Result<Value, Failure> {
        self.id += 1;
        let Value::Object(mut obj) = message else {
            unreachable!()
        };
        obj.insert("id", self.id);
        let json = squeal_json::to_string(&obj.into());
        let mut since = self.opening.take().unwrap_or_else(Instant::now);
        self.send.send(format!("{json}\n")).map_err(|_| exited())?;
        let mut building = None;
        loop {
            let ms = if building.is_some() { start } else { guard };
            let left = Duration::from_millis(ms).saturating_sub(since.elapsed());
            let frame = match self.frames.recv_timeout(left) {
                Ok(frame) => frame,
                // Finished first: let an already delivered answer win over a late guard.
                Err(_) => self.frames.try_recv().map_err(|err| match err {
                    TryRecvError::Disconnected => exited(),
                    TryRecvError::Empty => timeout(ms, building.as_deref()),
                })?,
            };
            let m = checked(frame)?;
            if m["id"].as_i64() != Some(self.id) {
                continue;
            }
            since = Instant::now();
            match m["type"].as_str() {
                Some("progress") => building = None,
                Some("building") => {
                    building = Some(m["what"].as_str().unwrap_or_default().to_owned())
                }
                Some("error") => {
                    return Err(Failure::Call(
                        m["message"].as_str().unwrap_or_default().into(),
                    ));
                }
                Some("done") if m["answer"]["type"] == "off" => {
                    return Err(Failure::Off(
                        m["answer"]["reason"].as_str().unwrap_or_default().into(),
                    ));
                }
                Some("done") => return Ok(m["answer"].clone()),
                _ => return Err(Failure::Thread("invalid ESLint worker frame".into())),
            }
        }
    }
}
fn checked(frame: Result<Value, String>) -> Result<Value, Failure> {
    let m = frame.map_err(Failure::Thread)?;
    if m["type"] == "failure" {
        return Err(Failure::Thread(
            m["reason"].as_str().unwrap_or_default().into(),
        ));
    }
    Ok(m)
}

fn timeout(ms: u64, building: Option<&str>) -> Failure {
    let seconds = squeal_json::number(Duration::from_millis(ms).as_secs_f64());
    let what = building
        .map(|w| format!(" building {w}"))
        .unwrap_or_default();
    Failure::Timeout(format!("timed out after {seconds} s{what}"))
}
