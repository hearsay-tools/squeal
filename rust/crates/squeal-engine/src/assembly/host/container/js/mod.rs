//! Docker batches have no interactive protocol stream. Sequence requests in
//! the image, then decode the host's original frames here, not a JS verdict.
mod observations;
mod warm;
use super::*;
use squeal_wire::{
    BUNDLE_VERSION, ClientError, Event, HostStart, HostStarted, LineReader, MARKER, Message,
    RUNNER_HOST_PROTOCOL, encode_line, leftovers::Mark,
};
use std::{
    io::{Read, Write},
    os::unix::fs::MetadataExt,
};
pub(super) use warm::{Asked, Place, Turn, Warm};

// One outstanding id. Closing stdin early aborts the adapter, so request
// close only after the last reply. Project data is never executable source.
const BRIDGE: &str = r#"
const [cli, kind, file, marker] = process.argv.slice(1);
const { start, run } = JSON.parse(require('node:fs').readFileSync(file, 'utf8'));
const child = require('node:child_process').spawn(process.execPath,
  [cli, 'runner-host', process.cwd(), '--runner', kind], {stdio:['pipe','pipe','inherit']});
const queue = run ? [['run',run]] : [['testFiles',[]],['environment',[]]];
let id = 1, method = 'start';
require('node:readline').createInterface({input:child.stdout}).on('line', line => {
  const at = line.indexOf(marker);
  if (at < 0) return;
  process.stdout.write(line.slice(at) + '\n');
  const reply = JSON.parse(line.slice(at+marker.length));
  if (!('id' in reply)) return;
  if (reply.id !== id || reply.e || method === 'close') return child.stdin.end();
  if (method === 'testFiles') for (const f of reply.r) queue.push(['closure',[f]]);
  const [m,a] = queue.shift() ?? ['close',[]];
  method = m;
  child.stdin.write(marker + JSON.stringify({id:++id,m,a}) + '\n');
});
child.on('close',code => { process.exitCode = code ?? 1; });
child.stdin.write(start);
"#;

fn written(path: &Path) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    fs::File::open(path)?
        .take((64 << 20) + 1)
        .read_to_end(&mut data)?;
    if data.len() > 64 << 20 {
        return Err(io::Error::other("container host frame limit exceeded"));
    }
    Ok(data)
}

fn replies(tree: &WorktreeEnv, data: &[u8]) -> io::Result<(HostStarted, Vec<Value>)> {
    let mut frames = Vec::new();
    for message in LineReader::default().push(data).map_err(io::Error::other)? {
        match message {
            Message::Reply { id, result } if id == frames.len() as i64 + 1 => {
                frames.push(result.map_err(|e| io::Error::other(e.message.to_string_lossy()))?)
            }
            Message::Event(Event::Values(v)) if v.left_out().is_none() => {
                return Err(io::Error::other("container host omitted files"));
            }
            Message::Event(_) => (),
            _ => return Err(io::Error::other("unexpected container frame")),
        }
    }
    if frames.pop() != Some(Value::Bool(true)) || frames.len() < 2 {
        return Err(io::Error::other("incomplete container host replies"));
    }
    let started = HostStarted::try_from(&frames.remove(0)).map_err(io::Error::other)?;
    whole(tree, &started)?;
    Ok((started, frames))
}

/// The host lists every file of this worktree.
fn whole(tree: &WorktreeEnv, started: &HostStarted) -> io::Result<()> {
    let meta = tree.root().metadata()?;
    if started.values.left_out().is_none()
        || !started
            .root_stat
            .as_ref()
            .is_some_and(|s| s.dev == meta.dev() as f64 && s.ino == meta.ino() as f64)
    {
        return Err(io::Error::other(
            "container host omitted files or saw a different worktree",
        ));
    }
    Ok(())
}

fn run_options(logs: &Path, job: &Job) -> io::Result<Value> {
    let mut options = object! {
        "runId"=>&job.run_id,"logDir"=>text(logs)?,"timeoutMs"=>job.timeout as i64,
        "beforeForce"=>false
    };
    if let (Value::Object(o), Some(workers)) = (&mut options, job.workers) {
        o.insert("workers", workers as i64);
    }
    Ok(options)
}

/// Whether this host has the Node that the listing was read with.
fn same_node(listed: &Ready, now: &ContainerKey, started: &HostStarted) -> io::Result<bool> {
    let key = now
        .for_js_host(started, BUNDLE_VERSION)
        .map_err(io::Error::other)?;
    let (a, b) = (&listed.key.core, &key.core);
    Ok(a.node_version == b.node_version && a.arch == b.arch && a.platform == b.platform)
}

/// A report that names no other machine than this container.
fn own(report: Value) -> io::Result<Value> {
    let foreign = [
        "remote",
        "fileRemotes",
        "executedCore",
        "fileCores",
        "remoteRuntimeUnmade",
    ];
    if foreign.iter().any(|k| report.get(k).is_some()) {
        return Err(io::Error::other("invalid container run reply"));
    }
    Ok(report)
}

impl Target {
    fn options(&self, temp: &Path, cache: &Path) -> io::Result<Value> {
        Ok(object! {"childEnv"=>object!{},"process"=>object!{
            "project"=>self.project.clone(),"tempDir"=>text(temp)?,
            "cacheDir"=>text(cache)?
        }})
    }
    fn batch(&self, logs: &Path, job: Option<&Job>, output: &Path) -> io::Result<Batch> {
        let cache = logs.parent().unwrap().parent().unwrap().join("cache");
        let handshake = HostStart {
            protocol: RUNNER_HOST_PROTOCOL,
            version: BUNDLE_VERSION.into(),
            runner: self.kind,
            options: self.options(logs, &cache)?,
            policy: self.policy.clone(),
        };
        let start = encode_line(handshake.request(1)).map_err(io::Error::other)?;
        let run = if let Some(j) = job {
            let files = j.files.iter().map(TestFileRef::json).collect::<Vec<_>>();
            squeal_json::array![files, run_options(logs, j)?]
        } else {
            Value::Null
        };
        let input = logs.join("request");
        fs::File::create_new(&input)?
            .write_all(squeal_json::to_string(&object! {"start"=>start,"run"=>run}).as_bytes())?;
        let mut batch = Batch::new(
            "node",
            output.join("frames"),
            output.join("stderr"),
            job.map_or(self.budget, |j| j.timeout),
        );
        batch.args = vec![
            "-e".into(),
            BRIDGE.into(),
            text(&self.cli.canonicalize()?)?.into(),
            self.kind.as_str().into(),
            text(&input)?.into(),
            MARKER.into(),
        ];
        Ok(batch)
    }
    /// What a host of its own listed, and the container that it ran in.
    pub(super) fn js_discover(
        &self,
        tree: &WorktreeEnv,
        runner: &mut ContainerRunner<'_>,
        logs: &Path,
    ) -> io::Result<(HostStarted, Vec<Value>, Ready)> {
        let ready = runner
            .preflight_cancellable("node", Some(&self.stop))
            .map_err(refused)?;
        let out = RunLogs::create(tree.temp())?;
        let result = (|| {
            let batch = self.batch(logs, None, &out.path)?;
            let report = runner
                .run_batch(&batch, Some(&self.stop))
                .map_err(refused)?;
            if let Some(error) = report.cleanup_error {
                return Err(refused(error));
            }
            if report.outcome != HostOutcome::Pass {
                return Err(io::Error::other(format!(
                    "container discovery: {:?}",
                    report.failure
                )));
            }
            replies(tree, &written(&report.stdout)?)
        })();
        out.cleanup()?;
        let (started, frames) = result?;
        Ok((started, frames, ready))
    }
    pub(super) fn js_listing(
        &self,
        tree: &WorktreeEnv,
        mut ready: Ready,
        started: &HostStarted,
        frames: Vec<Value>,
    ) -> io::Result<(Discovery, Ready)> {
        ready.key = ready
            .key
            .for_js_host(started, BUNDLE_VERSION)
            .map_err(io::Error::other)?;
        let mut discovery = observations::decode(frames, self.producer(tree, &ready)?, self.kind)?;
        ready.key.apply(&mut discovery.environment.runner);
        Ok((discovery, ready))
    }
    pub(super) fn js_run(
        &self,
        tree: &WorktreeEnv,
        beside: Beside<'_>,
        listed: &Ready,
        logs: &Path,
        job: &Job,
    ) -> Ended {
        let (mut cut, mut lost) = (vec![], false);
        let report = (|| {
            let mut batch = self.batch(logs, Some(job), &job.logs)?;
            batch.mark = Some(mark(tree.root(), self.kind.as_str(), &job.run_id));
            let result = match beside.run(&batch, Some(&job.cancel)) {
                Ok((result, part)) => {
                    cut.extend(part);
                    result
                }
                Err(e) => {
                    lost = e.state != State::Cancelled;
                    return not_run(e, job);
                }
            };
            if matches!(result.outcome, HostOutcome::Error(_)) {
                lost = cut.is_empty();
                return Ok(failed(job, result));
            }
            if result.outcome != HostOutcome::Pass {
                return Err(io::Error::other(format!(
                    "container run: {:?}",
                    result.failure
                )));
            }
            let (started, mut frames) = replies(tree, &written(&result.stdout)?)?;
            if !same_node(listed, &result.key, &started)? {
                return Ok(report::Report::rekey(
                    &job.files,
                    "container JS host changed".into(),
                ));
            }
            if frames.len() != 1 {
                return Err(io::Error::other("invalid container run reply"));
            }
            own(frames.remove(0))
        })();
        Ended {
            report,
            cut,
            lost,
            ready: beside.ready,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_without_a_grant_leaves_the_number_to_the_runner_in_the_container() {
        let mut job = Job {
            files: vec![TestFileRef::new("app", "a"), TestFileRef::new("app", "b")],
            logs: "/logs".into(),
            run_id: "r".into(),
            timeout: 1,
            workers: None,
            cancel: Arc::default(),
        };
        let told = |job: &Job| run_options(Path::new("/logs"), job).unwrap()["workers"].as_i64();
        assert_eq!((told(&job), job.width()), (None, 2));
        job.workers = Some(1);
        assert_eq!((told(&job), job.width()), (Some(1), 1));
    }
}
