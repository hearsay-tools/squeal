//! The client owns the overall budget. Each poll is a short, pinned owner cut;
//! no SQLite transaction or engine refresh is held across the sleep.
use super::*;
use socket::Checkpoint;
use squeal_json::{Value, to_string_pretty};
use std::time::{SystemTime, UNIX_EPOCH};

struct Options {
    json: bool,
    timeout: Option<u64>,
    query: Checkpoint,
}
impl Options {
    fn parse(run: bool, root: &Path, args: &[String]) -> Option<Self> {
        let mut timeout = None;
        let mut query = Checkpoint::default();
        let mut json = run;
        let mut all = false;
        let mut literal = false;
        let mut it = args.iter();
        while let Some(arg) = it.next() {
            match (literal, run, arg.as_str()) {
                (false, true, "--all") => all = true,
                (false, true, "--wait") => query.wait = true,
                (false, true, "--settle-analysis") => query.analysis = true,
                (false, false, "--fresh") => query.refresh = true,
                (false, false, "--json") => json = true,
                (false, false, "--") => literal = true,
                (false, true, "--timeout-ms") | (false, false, "--wait") => {
                    timeout = Some(it.next()?.parse::<u64>().ok()?.min(600_000))
                }
                (_, true, _) => return None,
                (false, false, s) if s.starts_with('-') => return None,
                _ => {
                    let path = Path::new(arg);
                    let rel = if path.is_absolute() {
                        path.strip_prefix(root).ok()?
                    } else {
                        path
                    };
                    query
                        .files
                        .insert(rel.strip_prefix(".").unwrap_or(rel).to_str()?.to_owned());
                }
            }
        }
        if run {
            if !all || !query.wait {
                return None;
            }
            timeout.get_or_insert(600_000);
        } else {
            query.wait = timeout.is_some();
            query.selection = query.wait || !query.files.is_empty();
            // Only bench-run --settle-analysis waits for background analysis.
        }
        query.refresh |= query.wait;
        Some(Self {
            json,
            timeout,
            query,
        })
    }
}

struct Target<'a> {
    scratch: Scratch,
    owner: Pong,
    root: &'a Path,
    id: &'a str,
}
impl<'a> Target<'a> {
    fn new(anchor: &str, server: &str, root: &'a Path, id: &'a str) -> io::Result<Self> {
        let scratch = Scratch::open(Path::new(anchor))?;
        scratch.validate_root(root)?;
        let owner = Pong {
            version: VERSION.into(),
            clone_id: scratch.clone_id().into(),
            incarnation: server.into(),
            lifecycle: Lifecycle::Ready,
        };
        Ok(Self {
            scratch,
            owner,
            root,
            id,
        })
    }
    fn poll(&self, q: &Checkpoint, end: Instant) -> Result<Value, Refusal> {
        let req = Request::Checkpoint {
            root: self.root.into(),
            registration: self.id.into(),
            query: q.clone(),
        };
        socket::call(
            &self.scratch,
            &self.owner,
            &req,
            end.min(Instant::now() + Duration::from_secs(110)),
        )
        .map_err(|_| Refusal::Unavailable)?
    }
    fn status(&self, sample: &Value, json: bool) -> io::Result<(Value, Option<String>)> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_millis() as f64;
        let request = squeal_status::Request {
            cwd: self.root,
            now,
            wall_ms: now,
            env: &|key| env::var(key).ok(),
            home_dir: &String::new,
            pinned_node: &|_| Err(io::ErrorKind::Unsupported.into()),
            uid: rustix::process::getuid().as_raw(),
            version: VERSION,
        };
        let exe = env::current_exe()?;
        let text = squeal_status::TextRequest {
            full: false,
            all_notes: false,
            exe: &exe,
        };
        squeal_status::scratch::status(
            &request,
            |kind| self.scratch.database(kind),
            sample["heartbeat"]
                .as_i64()
                .ok_or(io::ErrorKind::NotConnected)?,
            (!json).then_some(&text),
        )
    }
}

fn report(sample: &Value, exit: u8, timeout: bool, ms: i64) -> Value {
    let n = |key: &str| sample[key].as_i64().unwrap_or_default();
    let lane = |key: &str| {
        sample.get(key).cloned().unwrap_or_else(||object!{"revision"=>Value::Null,"pending"=>true,"problem"=>true,"fail"=>0i64,"unknown"=>0i64,"wakeAt"=>Value::Null})
    };
    object! {"ok"=>exit==0,"timedOut"=>timeout,"revision"=>n("revision"),"total"=>n("total"),"passed"=>n("passed"),"failed"=>n("failed"),
    "unknown"=>n("unknown"),"inherited"=>n("inherited"),"executed"=>n("executed"),"waitedMs"=>ms,"code"=>lane("code"),"lint"=>lane("lint")}
}

pub(super) fn run(start: Instant, run: bool, args: &[String]) -> Option<u8> {
    let [anchor, server, root, id, flags @ ..] = args else {
        return None;
    };
    let root = Path::new(root);
    let mut opt = Options::parse(run, root, flags)?;
    let end = start + Duration::from_millis(opt.timeout.unwrap_or(30_000));
    let target = Target::new(anchor, server, root, id).ok();
    let mut sample = Value::Null;
    let mut status = object! {"schemaVersion"=>1i64,"available"=>false,"reason"=>"no-store","message"=>"status unavailable, no pinned owner"};
    let mut body = None;
    let fresh = opt.query.refresh && !opt.query.wait;
    // Allow at most two rereads for concurrent commits, never wait on pending work.
    let mut reads = 0;
    let mut confirming = false;
    let outcome = loop {
        let Some(t) = &target else {
            break "unavailable";
        };
        if Instant::now() + Duration::from_millis(1) >= end {
            break "timeout";
        }
        match t.poll(&opt.query, end) {
            Ok(value) => {
                // A registration replacement, edit or peer rekey can land while the
                // CLI reads the three stores. Bracket fresh and wait output with owner cuts.
                if confirming
                    && [
                        "revision",
                        "stamp",
                        "pending",
                        "result",
                        "lintFiles",
                        "lint",
                    ]
                    .iter()
                    .all(|&k| value[k] == sample[k])
                    && (!opt.query.analysis || value["code"] == sample["code"])
                {
                    break "settled";
                }
                confirming = false;
                sample = value;
                // Waiting polls drive the owner themselves after the first cut.
                // Fresh snapshots reconcile on both sides of the store read.
                opt.query.refresh = fresh;
                let settled = sample["pending"].as_bool() == Some(false);
                if run && settled {
                    break "settled";
                }
                if !opt.query.wait && (!settled || reads >= 3) {
                    break "stale";
                }
                if !run && settled {
                    reads += 1;
                    let Ok(read) = t.status(&sample, opt.json) else {
                        break "unavailable";
                    };
                    (status, body) = read;
                    if status["available"].as_bool() != Some(true) {
                        break "unavailable";
                    }
                    let current = status["revision"] == sample["revision"];
                    if !opt.query.wait && !fresh {
                        break if current { "settled" } else { "stale" };
                    }
                    if current {
                        confirming = true;
                        continue;
                    }
                }
            }
            Err(Refusal::Busy) if opt.query.wait => (),
            Err(Refusal::NotRegistered | Refusal::Conflict) => break "stale",
            Err(_) if Instant::now() + Duration::from_millis(2) >= end => break "timeout",
            Err(_) => break "unavailable",
        }
        std::thread::sleep(
            Duration::from_millis(25).min(end.saturating_duration_since(Instant::now())),
        );
    };
    let ms = start.elapsed().as_millis() as i64;
    if !run
        && opt.query.wait
        && outcome == "timeout"
        && let Some(t) = target
        && let Ok(read) = t.status(&sample, opt.json)
    {
        (status, body) = read;
    }
    let result = if outcome == "settled" {
        sample["result"].as_str().unwrap_or("unknown")
    } else {
        "unknown"
    };
    let exit = match result {
        "pass" => 0,
        "fail" => 1,
        _ => 3,
    };
    if run {
        println!(
            "{}",
            squeal_json::to_string(&report(&sample, exit, outcome == "timeout", ms))
        );
    } else if !opt.query.wait && exit == 3 {
        if opt.json {
            let stale = object! {"schemaVersion"=>1i64,"available"=>false,"reason"=>"stale",
            "message"=>"status unavailable, owner is quiet or not current"};
            println!("{}", to_string_pretty(&stale));
        } else {
            println!("status unavailable (owner quiet or not current)");
        }
    } else if !opt.json {
        println!("{}", body.as_deref().unwrap_or("status unavailable"));
    } else if opt.query.wait {
        let list = |name: &str| {
            sample
                .get(name)
                .cloned()
                .unwrap_or_else(|| Value::Array(vec![]))
        };
        let selection = object! {"files"=>opt.query.files.into_iter().collect::<Vec<_>>(),"tests"=>list("tests"),"lint"=>list("lintFiles")};
        let wait = object! {"outcome"=>outcome,"result"=>result,"waitedMs"=>ms};
        println!(
            "{}",
            to_string_pretty(&object! {"selection"=>selection,"wait"=>wait,"status"=>status})
        );
    } else {
        println!("{}", to_string_pretty(&status));
    }
    Some(exit)
}
