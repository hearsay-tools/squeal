//! Row 032-20: `test/contracts/ps-model/ps-model.jsonl`, generated from TypeScript's `ps` model
//! stages, reproduced line by line. A host case's tree, stores, `/proc/locks` readings and `ss`
//! output are rebuilt under a temp dir; a measure case's two trees are read in turn with the
//! samples' times from an injected clock; the data cases run over their inputs.

#![cfg(unix)]

mod common;
mod ps_model;

use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use common::{TempDir, number, remove_tree, write_entries};
use ps_model::{
    WithoutChildTicks, WithoutLocks, WithoutMarks, differs, fill, golden, json, placeheld, places,
};
use squeal_json::Value;
use squeal_policy::{keying_deferred, load_policy};
use squeal_ps::model::discover::{antigravity_installed, discover, locked_again};
use squeal_ps::model::held_commands::{
    held_pids, held_shape, measured_pids, read_held_commands, with_permits,
};
use squeal_ps::model::host::{cpu_share, host_totals, memory_share, read_pool};
use squeal_ps::model::locks::{read_locks, render_locks};
use squeal_ps::model::measure::{ProcessCost, below, measure, sum_costs, take_sample};
use squeal_ps::model::pids::PidSet;
use squeal_ps::model::processes::{attribute, host_of, parse_mark};
use squeal_ps::model::settings::settings_of;
use squeal_ps::model::store_processes::{store_process_lines, store_process_of};
use squeal_ps::model::types::ProcessOwner;
use squeal_ps::model::work::{phase_on, phase_text, read_work};
use squeal_ps::{LockEntry, ProcSource, PsSource};

/// The host's CPUs in a host case (`CPUS` in `host.ts`) and a measure case.
const HOST_CPUS: f64 = 8.0;
const MEASURE_CPUS: f64 = 4.0;
/// Where `squeal ps --locks` ran (`LOCKS_CWD` in `host.ts`).
const LOCKS_CWD: &str = "/work/elsewhere";

/// `costOf` of `host.ts`: an even pid has a cost, an odd pid none.
fn cost_of(pid: f64) -> Option<ProcessCost> {
    (pid % 2.0 == 0.0).then(|| ProcessCost {
        cpu_pct: (pid % 4.0 != 0.0).then_some(pid / 100.0),
        cpu_ms: pid,
        private_bytes: Some(pid * 1_000.0),
        swap_bytes: (pid % 8.0 != 0.0).then_some(pid),
        reaped_by: None,
        reaper_unknown: pid % 3.0 == 0.0,
        left: false,
        child_cpu_unread: false,
    })
}

fn own_uid(path: &Path) -> f64 {
    use std::os::unix::fs::MetadataExt;
    f64::from(fs::metadata(path).unwrap().uid())
}

fn strings(v: &Value, at: &str) -> Vec<String> {
    v.as_array()
        .unwrap_or_else(|| panic!("{at}: not a list: {v:?}"))
        .iter()
        .enumerate()
        .map(|(i, s)| {
            s.as_str()
                .unwrap_or_else(|| panic!("{at}[{i}]: not text: {s:?}"))
                .to_owned()
        })
        .collect()
}

fn nullable_lines(v: &Value, at: &str) -> Option<Vec<String>> {
    (!v.is_null()).then(|| strings(v, at))
}

fn pid_list(v: &Value, at: &str) -> Vec<f64> {
    v.as_array()
        .unwrap_or_else(|| panic!("{at}: not a list: {v:?}"))
        .iter()
        .map(number)
        .collect()
}

/// `{key:<path>}` as `file_key` names the file, `{ino:<path>}` as its inode (`resolve`).
fn resolve(text: &str, base: &Path, source: &dyn PsSource) -> String {
    use std::os::unix::fs::MetadataExt;
    let pattern = fancy_regex::Regex::new(r"\{(key|ino):([^}]+)\}").unwrap();
    pattern
        .replace_all(text, |c: &fancy_regex::Captures<'_, str>| {
            let path = base.join(&c[2]);
            if &c[1] == "key" {
                source
                    .file_key(&path)
                    .unwrap_or_else(|| panic!("no key for {}", &c[2]))
            } else {
                fs::metadata(&path).unwrap().ino().to_string()
            }
        })
        .into_owned()
}

fn write_locks(base: &Path, lines: Option<&[String]>, source: &dyn PsSource) {
    let path = base.join("proc/locks");
    match lines {
        None => {
            let _ = fs::remove_file(&path);
        }
        Some(lines) => {
            let text: String = lines
                .iter()
                .map(|l| format!("{}\n", resolve(l, base, source)))
                .collect();
            fs::write(&path, text).unwrap();
        }
    }
}

fn set_mtime(path: &Path, ms: f64) {
    let at = SystemTime::UNIX_EPOCH + Duration::from_millis(ms as u64);
    let file = fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let times = fs::FileTimes::new().set_accessed(at).set_modified(at);
    file.set_times(times).unwrap();
}

fn host_case(line: &Value) -> Value {
    let dir = TempDir::new("model");
    let base = dir.path().to_owned();
    let uid = own_uid(&base);
    let input = fill(&line["input"], &base, uid);
    let roots = strings(&line["input"]["roots"], "input.roots");
    // The stores first: closing one removes its `-shm`, which the tree may hold.
    let Value::Object(stores) = &input["stores"] else {
        panic!("input.stores: not an object")
    };
    for (path, rows) in stores.iter() {
        let path = path.to_string_lossy();
        ps_model::store::make_store(&base.join(&*path), rows, &format!("input.stores.{path}"));
    }
    write_entries(&base, &input["tree"]);
    let Value::Object(mtimes) = &input["mtimes"] else {
        panic!("input.mtimes: not an object")
    };
    for (path, ms) in mtimes.iter() {
        set_mtime(&base.join(&*path.to_string_lossy()), number(ms));
    }
    let now = number(&input["now"]);
    let places = places(&input["places"], uid);
    let ss: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let ss_run = Rc::clone(&ss);
    let proc = ProcSource::new(&base)
        .with_cpus(|| HOST_CPUS)
        .with_runner(move |command, _args| {
            (command == "ss").then(|| ss_run.borrow().clone()).flatten()
        });
    if let Some(text) = common::output_text(&input, "ss", "input.ss") {
        *ss.borrow_mut() = Some(resolve(&text, &base, &proc));
    }
    let locks = nullable_lines(&input["locks"], "input.locks");
    write_locks(&base, locks.as_deref(), &proc);
    let without = match &input["withoutLocks"] {
        Value::Bool(b) => *b,
        other => panic!("input.withoutLocks: not a boolean: {other:?}"),
    };
    let source: Box<dyn PsSource> = if without {
        Box::new(WithoutLocks(proc))
    } else {
        Box::new(proc)
    };
    let source: Box<dyn PsSource> = match &input["withoutMarks"] {
        Value::Bool(true) => Box::new(WithoutMarks(source)),
        Value::Bool(false) => source,
        other => panic!("input.withoutMarks: not a boolean: {other:?}"),
    };
    let source = source.as_ref();

    let table = source.process_table(None, None).unwrap();
    let first = source.locks();
    let discovery = discover(source, &table, &places, first.as_deref());
    let work = read_work(source, &table, &discovery.daemons);
    let phase = phase_on(source);
    let phases: Vec<Value> = discovery
        .daemons
        .iter()
        .map(|d| {
            let p = phase(d, work.work.get(d.row.pid), now);
            Value::Array(vec![common::num(d.row.pid), Value::from(phase_text(p))])
        })
        .collect();
    let owners: Vec<ProcessOwner> = discovery
        .daemons
        .iter()
        .map(|d| {
            let own = work.work.get(d.row.pid);
            ProcessOwner {
                pid: d.row.pid,
                token: own.and_then(|w| w.token.clone()),
                tiers: own.map(|w| w.tiers.clone()).unwrap_or_default(),
            }
        })
        .collect();
    let attribution = attribute(source, &table, &owners);
    let held_read = read_held_commands(source, &places, &table, &discovery.daemons, now);
    let all = read_locks(source, &places, false).unwrap();
    let store_locks = common::obj([
        ("all", json::store_locks(&all)),
        (
            "repo",
            json::store_locks(&read_locks(source, &places, true).unwrap()),
        ),
        ("text", Value::from(&render_locks(&all, LOCKS_CWD))),
    ]);
    if let Some(again) = input.get("locksAgain") {
        let again = nullable_lines(again, "input.locksAgain");
        // `/proc/locks` keys come from the real source even when the case's source has none.
        let keys = ProcSource::new(&base);
        write_locks(&base, again.as_deref(), &keys);
    }
    let second = source.locks();
    let again = locked_again(source, &discovery, first.as_deref(), second.as_deref());
    let readings: [Option<Vec<LockEntry>>; 2] = [first, second];
    let permits = with_permits(&held_read.held, source, &places, &readings);
    let held = common::obj([
        ("reading", json::held_reading(&held_read)),
        ("withPermits", json::held_models(&permits)),
        ("heldPids", json::pid_set(&held_pids(&permits))),
        ("measuredPids", json::pid_list(&measured_pids(&permits))),
        (
            "shapes",
            Value::Array(
                permits
                    .iter()
                    .map(|h| json::held_shape(&held_shape(h, &cost_of, now)))
                    .collect(),
            ),
        ),
    ]);
    let daemons: PidSet = again.daemons.iter().map(|d| d.row.pid).collect();
    let pool = read_pool(source, &places, &daemons, &readings, source.host().cpus);
    let output = common::obj([
        ("discovery", json::discovery(&discovery, uid)),
        ("work", json::work_reading(&work)),
        ("phases", Value::Array(phases)),
        ("attribution", json::attribution(&attribution)),
        ("lockedAgain", json::discovery(&again, uid)),
        ("pool", json::pool(&pool)),
        ("storeLocks", store_locks),
        ("held", held),
    ]);
    placeheld(&output, &base, uid, &roots)
}

fn measure_case(line: &Value) -> Value {
    let input = &line["input"];
    let dir = TempDir::new("measure");
    let root = dir.path().to_owned();
    let pids = pid_list(&input["pids"], "input.pids");
    let proc = ProcSource::new(&root)
        .with_cpus(|| MEASURE_CPUS)
        .with_runner(|_, _| None);
    let source: Box<dyn PsSource> = match &input["childTicks"] {
        Value::Bool(true) => Box::new(proc),
        Value::Bool(false) => Box::new(WithoutChildTicks(proc)),
        other => panic!("input.childTicks: not a boolean: {other:?}"),
    };
    let source = source.as_ref();
    let at = |s: &str| number(&input[s]["atMs"]);
    let (first_at, second_at) = (at("first"), at("second"));
    write_entries(&root, &input["first"]["tree"]);
    let first = take_sample(source, None, None, &mut || first_at).unwrap();
    remove_tree(&root.join("proc"));
    write_entries(&root, &input["second"]["tree"]);
    let tree = below(&first.table, &pids);
    let mut read: Vec<f64> = Vec::new();
    for pid in pids.iter().chain(&tree) {
        if !read.contains(pid) {
            read.push(*pid);
        }
    }
    let since = (!tree.is_empty()).then_some(&first.table);
    let second = take_sample(source, Some(&read), since, &mut || second_at).unwrap();
    let costs = measure(source, &first, &second, &pids);
    let all: Vec<_> = costs.values().collect();
    let sum = sum_costs(&all);
    let host = host_totals(first.host.as_ref().unwrap(), second.host.as_ref().unwrap());
    let second_pids: Vec<f64> = second.table.iter().map(|r| r.pid).collect();
    common::obj([
        ("below", json::pid_list(&tree)),
        ("second", json::pid_list(&second_pids)),
        ("costs", json::map(&costs, json::cost)),
        ("sum", json::sum(&sum)),
        ("host", json::ps_host(&host)),
        (
            "cpuShare",
            common::opt(cpu_share(
                sum.cpu_pct,
                &first,
                &second,
                source.clock_ticks(),
            )),
        ),
        (
            "memoryShare",
            common::opt(memory_share(sum.private_bytes, &host)),
        ),
    ])
}

fn settings_case(line: &Value) -> Value {
    let dir = TempDir::new("settings");
    match &line["input"]["config"] {
        Value::Null => {}
        Value::String(text) => fs::write(
            dir.path().join("squeal.config.json"),
            text.as_str().unwrap(),
        )
        .unwrap(),
        other => panic!("input.config: not text or null: {other:?}"),
    }
    let root = dir.path().to_str().unwrap();
    let settings = settings_of(Some(root));
    let deferred = keying_deferred(&load_policy(dir.path()).policy).expect("a settled policy");
    common::obj([
        ("idleExitMinutes", common::num(settings.idle_exit_minutes)),
        (
            "unusedExitMinutes",
            common::num(settings.unused_exit_minutes),
        ),
        ("timeoutMs", common::num(settings.timeout_ms)),
        ("keyingDeferred", Value::Bool(deferred)),
    ])
}

fn command_lines(v: &Value) -> Vec<Vec<String>> {
    v.as_array()
        .expect("input: a list")
        .iter()
        .enumerate()
        .map(|(i, args)| strings(args, &format!("input[{i}]")))
        .collect()
}

fn store_processes(v: &Value) -> Vec<Option<squeal_ps::model::store_processes::PsStoreProcess>> {
    command_lines(v)
        .iter()
        .enumerate()
        .map(|(i, args)| store_process_of(10.0 + i as f64, args))
        .collect()
}

fn data_case(kind: &str, line: &Value, all: &[Value]) -> Value {
    let input = &line["input"];
    let list = |items: Vec<Value>| Value::Array(items);
    match kind {
        "parseMark" => list(
            strings(input, "input")
                .iter()
                .map(|m| json::mark(&parse_mark(m)))
                .collect(),
        ),
        "hostOf" => list(
            command_lines(input)
                .iter()
                .map(|args| {
                    host_of(args).map_or(Value::Null, |(runner, target)| {
                        common::obj([
                            ("runner", runner.map_or(Value::Null, Value::from)),
                            ("target", target.map_or(Value::Null, Value::from)),
                        ])
                    })
                })
                .collect(),
        ),
        "storeProcessOf" => list(
            store_processes(input)
                .iter()
                .map(|s| s.as_ref().map_or(Value::Null, json::store_process))
                .collect(),
        ),
        "storeProcessLines" => {
            assert!(input.is_null(), "input: not null");
            let of = all
                .iter()
                .find(|l| l["kind"] == "storeProcessOf")
                .expect("a storeProcessOf line");
            let stores: Vec<_> = store_processes(&of["input"])
                .into_iter()
                .flatten()
                .collect();
            let lines = |s: Vec<String>| list(s.into_iter().map(Value::from).collect());
            list(vec![
                lines(store_process_lines(&[])),
                lines(store_process_lines(&stores)),
            ])
        }
        "antigravityInstalled" => {
            let dir = TempDir::new("antigravity");
            let base = dir.path().to_owned();
            let input = fill(input, &base, own_uid(&base));
            write_entries(&base, &input["tree"]);
            let found = strings(&input["scripts"], "input.scripts")
                .iter()
                .map(|s| {
                    antigravity_installed(s).map_or(Value::Null, |(manifest, version)| {
                        common::obj([
                            ("manifest", Value::from(manifest)),
                            ("version", version.map_or(Value::Null, Value::from)),
                        ])
                    })
                })
                .collect();
            placeheld(&list(found), &base, own_uid(&base), &[])
        }
        other => panic!("unknown kind {other}"),
    }
}

#[test]
fn every_case_is_typescripts() {
    let lines = golden();
    let mut failures = Vec::new();
    for line in &lines {
        let kind = line["kind"].as_str().expect("a kind");
        let name = line["name"].as_str().expect("a name");
        let actual = match kind {
            "host" => host_case(line),
            "measure" => measure_case(line),
            "settings" => settings_case(line),
            k if k.starts_with("container") => ps_model::containers::case(k, line),
            k if k.starts_with("checkout") => ps_model::checkouts::case(k, line),
            _ => data_case(kind, line, &lines),
        };
        if let Some(d) = differs(&actual, &line["output"], "output") {
            failures.push(format!("{kind} {name}: {d}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(lines.len() >= 33, "the golden's case count");
}
