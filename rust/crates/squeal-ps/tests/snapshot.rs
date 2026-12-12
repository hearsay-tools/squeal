//! Row 032-23: `test/contracts/ps-snapshot/ps-snapshot.jsonl`, generated from TypeScript's
//! `psCommand` over fixture hosts, reproduced by `ps_command` byte for byte. Each case's host is
//! rebuilt under a temp dir; the command runs over it with every input injected as the
//! generator injected it: the source over the fixture `/proc`, the epoch and monotonic clocks,
//! the wait (which applies the second-sample change), the environment, `XDG_CACHE_HOME`, signal
//! 0, the collation and Docker.

#![cfg(unix)]

mod common;
mod ps_model;
mod ps_snapshot;

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use common::{TempDir, num, number_at};
use ps_model::checkouts::{HOME_CACHE, home_cache};
use ps_model::read::{self, field, texts};
use ps_model::{WithoutLocks, WithoutMarks, differs, fill};
use ps_snapshot::{TableFails, golden, host};
use squeal_json::Value;
use squeal_ps::command::{PsCommandOptions, PsIo, ps_command};
use squeal_ps::model::checkouts::CheckoutReads;
use squeal_ps::model::checkouts::marker::{LeaseHost, ProcStat};
use squeal_ps::model::containers::{SignalRefusal, list_managed_containers};
use squeal_ps::snapshot::ContainerLister;
use squeal_ps::{ProcSource, PsSource};
use squeal_store::layout::worktree_id_of_real_path;

/// The host's CPUs (`CPUS` in `host.ts`).
const CPUS: f64 = 8.0;

fn own_uid(path: &Path) -> f64 {
    use std::os::unix::fs::MetadataExt;
    f64::from(std::fs::metadata(path).unwrap().uid())
}

fn nullable(v: &Value, at: &str) -> Option<String> {
    (!v.is_null()).then(|| read::text(v, at))
}

/// The roots whose worktree ids the line writes as `$ID(<root>)`.
fn roots_of(line: &Value) -> Vec<String> {
    let text = squeal_json::to_string(line);
    let ids = fancy_regex::Regex::new(r"\$ID\(([^)]*)\)").unwrap();
    let mut roots: Vec<String> = ids
        .captures_iter(text.as_str())
        .map(|c| c.unwrap()[1].to_owned())
        .collect();
    roots.sort();
    roots.dedup();
    roots
}

/// `placeheld` of `host-parts.ts` over one output text, the home's cache folder first.
fn placeheld(text: &str, base: &Path, uid: f64, roots: &[String]) -> String {
    let base = base.to_str().unwrap();
    let mut out = text
        .replace(&format!("{base}/home/{HOME_CACHE}"), "$FIXTURE/home/$CACHE")
        .replace(base, "$FIXTURE");
    for at in ["$FIXTURE/", "\"", "{key:"] {
        out = out.replace(
            &format!("{at}tmp/squeal-{uid}"),
            &format!("{at}tmp/squeal-$UID"),
        );
    }
    for root in roots {
        let id = worktree_id_of_real_path(&format!("{base}/{root}"));
        out = out.replace(&id, &format!("$ID({root})"));
    }
    out
}

/// `localeCompare` as the line's `collation` groups rank the folders.
fn collation(groups: &Value) -> HashMap<String, usize> {
    let mut ranks = HashMap::new();
    for (rank, group) in read::list(groups, "input.collation").iter().enumerate() {
        for path in texts(group, &format!("input.collation[{rank}]")) {
            assert!(ranks.insert(path.clone(), rank).is_none(), "{path} twice");
        }
    }
    ranks
}

fn source_of(base: &Path, input: &Value) -> Box<dyn PsSource> {
    let ss = nullable(field(input, "ss", "input"), "input.ss");
    let keys_base = base.to_owned();
    // `ss` is run, and its keys resolved, as the snapshot reads it (`resolveKeys` in `run`).
    let proc = ProcSource::new(base)
        .with_cpus(|| CPUS)
        .with_runner(move |command, _args| {
            (command == "ss")
                .then(|| ss.as_deref().map(|t| host::resolve(t, &keys_base)))
                .flatten()
        });
    let flag = |key: &str| read::boolean(field(input, key, "input"), &format!("input.{key}"));
    let mut source: Box<dyn PsSource> = if flag("withoutLocks") {
        Box::new(WithoutLocks(proc))
    } else {
        Box::new(proc)
    };
    if flag("withoutMarks") {
        source = Box::new(WithoutMarks(source));
    }
    if flag("tableFails") {
        source = Box::new(TableFails(source));
    }
    source
}

type Docker = Arc<Mutex<Vec<Vec<String>>>>;

/// `listManagedContainers` over the line's `docker ps` output, recording each argument list.
fn lister<'a>(input: &Value, docker: &Docker) -> Option<ContainerLister<'a>> {
    let listed = field(input, "containers", "input");
    if listed.is_null() {
        return None;
    }
    let output = nullable(
        field(listed, "output", "input.containers"),
        "input.containers.output",
    );
    let alive: Vec<f64> = read::list(
        field(listed, "alive", "input.containers"),
        "input.containers.alive",
    )
    .iter()
    .enumerate()
    .map(|(i, n)| number_at(n, &format!("input.containers.alive[{i}]")))
    .collect();
    let docker = Arc::clone(docker);
    Some(Box::new(move || {
        let mut run = |args: &[String]| {
            docker.lock().unwrap().push(args.to_vec());
            output.clone()
        };
        list_managed_containers(&mut run, &|pid| alive.contains(&pid))
    }))
}

struct Ran {
    code: u8,
    stdout: String,
    stderr: String,
    waits: Vec<f64>,
    docker: Vec<Vec<String>>,
    signalled: Vec<f64>,
}

fn run_case(base: &Path, input: &Value, uid: f64) -> Ran {
    let host = host::Host::of(input);
    host.build(base);
    let source = source_of(base, input);
    let text = |key: &str| read::text(field(input, key, "input"), &format!("input.{key}"));
    let platform = text("platform");
    let uid = match text("uid").as_str() {
        "self" => uid,
        "other" => uid + 1.0,
        given => panic!("input.uid: neither \"self\" nor \"other\": {given:?}"),
    };
    let clock = field(input, "clock", "input");
    let elapsed = read::number_field(clock, "elapsed", "input.clock");
    let window = match field(clock, "window", "input.clock") {
        Value::Null => None,
        n => Some(number_at(n, "input.clock.window")),
    };
    let mono = Cell::new(read::number_field(clock, "start", "input.clock"));
    let advanced = Cell::new(false);
    let now = read::number_field(input, "now", "input");
    let waits = RefCell::new(Vec::new());
    // Every variable is decoded now, read by the command or not (review wave-3c B4).
    let env: HashMap<String, String> = read::object(field(input, "env", "input"), "input.env")
        .iter()
        .map(|(name, v)| {
            let name = name.to_string_lossy().into_owned();
            let value = read::text(v, &format!("input.env.{name}"));
            (name, value)
        })
        .collect();
    let env = |name: &str| env.get(name).cloned();
    let live: Vec<f64> = read::list(field(input, "signals", "input"), "input.signals")
        .iter()
        .map(|n| number_at(n, "input.signals[]"))
        .collect();
    let signalled = RefCell::new(Vec::new());
    let signal = |pid: i32| {
        signalled.borrow_mut().push(f64::from(pid));
        if live.contains(&f64::from(pid)) {
            Ok(())
        } else {
            Err(SignalRefusal::NoProcess)
        }
    };
    let namespace = text("pidNamespace");
    let no_stat = |pid: f64| -> Result<Option<ProcStat>, ()> {
        panic!("a stat read of {pid}: the generator reads no host /proc")
    };
    let no_home = || -> String { panic!("os.homedir(): the case sets HOME") };
    let ranks = collation(field(input, "collation", "input"));
    let rank = |p: &str| *ranks.get(p).unwrap_or_else(|| panic!("no rank for {p}"));
    let compare = |a: &str, b: &str| -> Ordering { rank(a).cmp(&rank(b)) };
    let xdg = nullable(field(input, "xdgCacheHome", "input"), "input.xdgCacheHome");
    let reads = CheckoutReads {
        xdg_cache_home: xdg.as_deref(),
        home_dir: &no_home,
        host: LeaseHost {
            namespace: Some(&namespace),
            stat: &no_stat,
            signal: &signal,
        },
        compare: &compare,
    };
    let docker: Docker = Arc::default();
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let cwd = text("cwd");
    let temp_dir = text("tempDir");
    let epoch = || {
        if !advanced.replace(true) {
            mono.set(mono.get() + elapsed);
        }
        now
    };
    let wait = |ms: f64| {
        waits.borrow_mut().push(ms);
        host.change(base);
        mono.set(mono.get() + window.unwrap_or(ms));
    };
    let mut io = PsIo {
        stdout: &mut stdout,
        stderr: &mut stderr,
        cwd: &cwd,
        env: &env,
        now: &epoch,
    };
    let options = PsCommandOptions {
        platform: &platform,
        source: (platform != "win32").then_some(source.as_ref()),
        mono: &|| mono.get(),
        wait: &wait,
        temp_dir: &temp_dir,
        uid,
        home_dir: &no_home,
        containers: lister(input, &docker),
        checkouts: &reads,
        // Any real Node gives the golden's answers: its floors are 0.0.1 and 99.0.0.
        node: &|| Some("22.19.0".to_owned()),
    };
    let argv = texts(field(input, "argv", "input"), "input.argv");
    let code = ps_command(&argv, &mut io, options);
    let mut signalled = signalled.take();
    signalled.sort_by(f64::total_cmp);
    let docker = docker.lock().unwrap().clone();
    Ran {
        code,
        stdout: String::from_utf8(stdout).unwrap(),
        stderr: String::from_utf8(stderr).unwrap(),
        waits: waits.take(),
        docker,
        signalled,
    }
}

/// Where two texts first differ, with a little of each around it.
fn first_difference(actual: &str, expected: &str) -> String {
    let at = actual
        .char_indices()
        .zip(expected.chars())
        .find(|((_, a), e)| a != e)
        .map_or(actual.len().min(expected.len()), |((i, _), _)| i);
    let around = |t: &str| {
        let start = t.floor_char_boundary(at.saturating_sub(80));
        let end = t.ceil_char_boundary((at + 80).min(t.len()));
        t[start..end].to_owned()
    };
    format!(
        "at byte {at}\n  is:       {}\n  expected: {}",
        around(actual),
        around(expected)
    )
}

pub(crate) fn check(line: &Value) -> Option<String> {
    let name = read::text(field(line, "name", "line"), "line.name");
    let dir = TempDir::new("snapshot");
    let base: PathBuf = dir.path().to_owned();
    let uid = own_uid(&base);
    // `home/$CACHE` is this platform's home cache folder, as in the ps-model golden (review
    // wave-3c B1): `.cache`, or `Library/Caches` on macOS.
    let input = home_cache(
        &fill(field(line, "input", "line"), &base, uid),
        "$CACHE",
        HOME_CACHE,
    );
    let ran = run_case(&base, &input, uid);
    let roots = roots_of(line);
    let expected = field(line, "output", "line");
    let at = |key: &str| read::text(field(expected, key, "output"), &format!("output.{key}"));
    let held = |t: &str| placeheld(t, &base, uid, &roots);
    let code = read::number_field(expected, "code", "output");
    if f64::from(ran.code) != code {
        return Some(format!(
            "{name}: exit {}, expected {code}\n{}",
            ran.code, ran.stderr
        ));
    }
    for (key, actual) in [("stdout", held(&ran.stdout)), ("stderr", held(&ran.stderr))] {
        let wanted = at(key);
        if actual != wanted {
            return Some(format!(
                "{name}: {key} {}",
                first_difference(&actual, &wanted)
            ));
        }
    }
    let nums = |v: &[f64]| Value::Array(v.iter().copied().map(num).collect());
    let docker = Value::Array(
        ran.docker
            .iter()
            .map(|a| Value::Array(a.iter().map(Value::from).collect()))
            .collect(),
    );
    [
        ("waits", nums(&ran.waits)),
        ("docker", docker),
        ("signalled", nums(&ran.signalled)),
    ]
    .into_iter()
    .find_map(|(key, actual)| {
        differs(
            &actual,
            field(expected, key, "output"),
            &format!("output.{key}"),
        )
    })
    .map(|d| format!("{name}: {d}"))
}

#[test]
fn every_case_is_typescripts() {
    let lines = golden();
    assert!(lines.len() >= 30, "{} cases", lines.len());
    let failures: Vec<String> = lines.iter().filter_map(check).collect();
    assert!(
        failures.is_empty(),
        "{} of {} cases differ:\n{}",
        failures.len(),
        lines.len(),
        failures.join("\n\n")
    );
}

#[test]
fn malformed_input_fails_with_its_path() {
    use ps_model::mutate::{Field, T, accepted};
    let req = |path, allowed| Field {
        path,
        allowed,
        required: true,
    };
    let fields = [
        req(&["input"], &[T::Obj]),
        req(&["input", "argv"], &[T::List]),
        req(&["input", "platform"], &[T::Text]),
        req(&["input", "cwd"], &[T::Text]),
        req(&["input", "env"], &[T::Obj]),
        req(&["input", "xdgCacheHome"], &[T::Text, T::Null]),
        req(&["input", "uid"], &[]),
        req(&["input", "tempDir"], &[T::Text]),
        req(&["input", "now"], &[T::Num]),
        req(&["input", "clock"], &[T::Obj]),
        req(&["input", "clock", "start"], &[T::Num]),
        req(&["input", "clock", "elapsed"], &[T::Num]),
        req(&["input", "clock", "window"], &[T::Num, T::Null]),
        req(&["input", "tree"], &[T::List]),
        req(&["input", "stores"], &[T::Obj]),
        req(&["input", "locks"], &[T::List, T::Null]),
        req(&["input", "locksAgain"], &[T::List, T::Null]),
        req(&["input", "ss"], &[T::Text, T::Null]),
        req(&["input", "mtimes"], &[T::Obj]),
        req(&["input", "second"], &[T::Obj]),
        req(&["input", "second", "tree"], &[T::List]),
        req(&["input", "second", "removed"], &[T::List]),
        req(&["input", "second", "mtimes"], &[T::Obj]),
        req(&["input", "second", "stores"], &[T::Obj]),
        req(&["input", "withoutLocks"], &[T::Bool]),
        req(&["input", "withoutMarks"], &[T::Bool]),
        req(&["input", "tableFails"], &[T::Bool]),
        req(&["input", "containers"], &[T::Obj, T::Null]),
        req(&["input", "signals"], &[T::List]),
        req(&["input", "pidNamespace"], &[T::Text]),
        req(&["input", "collation"], &[T::List]),
        req(&["output"], &[T::Obj]),
        req(&["output", "code"], &[T::Num]),
        req(&["output", "stdout"], &[T::Text]),
        req(&["output", "stderr"], &[T::Text]),
        req(&["output", "waits"], &[T::List]),
        req(&["output", "docker"], &[T::List]),
        req(&["output", "signalled"], &[T::List]),
    ];
    let listed = [
        req(&["input", "containers", "output"], &[T::Text, T::Null]),
        req(&["input", "containers", "alive"], &[T::List]),
    ];
    let lines = golden();
    let case = |name: &str| -> &Value {
        lines
            .iter()
            .find(|l| read::text(field(l, "name", "line"), "line.name") == name)
            .unwrap_or_else(|| panic!("no case {name}"))
    };
    let run = |line: &Value| -> Value {
        if let Some(difference) = check(line) {
            panic!("{difference}");
        }
        Value::Null
    };
    let mut failures = Vec::new();
    for (name, fields) in [
        ("unknown-option", &fields[..]),
        ("containers-listed", &fields[..]),
        ("containers-listed", &listed[..]),
    ] {
        let found = accepted(case(name), fields, &run);
        failures.extend(found.into_iter().map(|a| format!("{name}: {a}")));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
