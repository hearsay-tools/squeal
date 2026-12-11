//! `test/contracts/status-states/states.jsonl`: each case's store is loaded from its rows into a
//! fresh database with `test/contracts/store/schema.sql`, and the sections Rust reads from it
//! must equal TypeScript's, byte for byte as `JSON.stringify` writes them.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rusqlite::Connection;
use rusqlite::types::Value as Sql;
use squeal_code::Collation;
use squeal_json::Value;
use squeal_keys::volatile::{TempRoots, VtPattern};
use squeal_states::model::{TestFileRef, number};
use squeal_states::{
    DaemonView, FingerprintRules, Group, HarnessProcess, HeldPermit, HostLoad, Inputs, PolicyView,
    Probes, SlowFacts, states_sections,
};
use squeal_store::StoreKind;

fn contract(name: &str) -> String {
    let path = format!(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../test/contracts/{}"),
        name
    );
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "squeal-states-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `store.sqlite`'s section of `schema.sql`: `(tables, rest)`, by `test/contracts/store/README.md`.
fn store_schema() -> (Vec<String>, Vec<String>) {
    let schema = contract("store/schema.sql");
    let (mut tables, mut rest) = (Vec::new(), Vec::new());
    let mut inside = false;
    let mut entry: Vec<&str> = Vec::new();
    let mut finish = |entry: &mut Vec<&str>, inside: bool| {
        let text = entry.join("\n").trim().to_owned();
        entry.clear();
        if !inside || text.is_empty() {
            return;
        }
        if text.starts_with("PRAGMA ") || text.starts_with("CREATE TABLE ") {
            tables.push(text);
        } else {
            rest.push(text);
        }
    };
    for line in schema.lines() {
        if let Some(name) = line.strip_prefix("-- database: ") {
            finish(&mut entry, inside);
            inside = name == "store.sqlite";
        } else if line.trim().is_empty() {
            finish(&mut entry, inside);
        } else if !line.starts_with("--") {
            entry.push(line);
        }
    }
    finish(&mut entry, inside);
    (tables, rest)
}

/// A store at `path` holding `rows` (`{table, row}`), loaded as the store contract's README says.
fn load(path: &Path, rows: &[Value]) {
    let (tables, rest) = store_schema();
    let conn = Connection::open(path).unwrap();
    for entry in &tables {
        conn.execute_batch(entry)
            .unwrap_or_else(|e| panic!("{entry}: {e}"));
    }
    let sequence = |row: &&Value| row["table"] == "sqlite_sequence";
    for row in rows.iter().filter(|r| !sequence(r)) {
        insert(&conn, row);
    }
    if rows.iter().any(|r| sequence(&r)) {
        conn.execute_batch("DELETE FROM sqlite_sequence").unwrap();
    }
    for row in rows.iter().filter(sequence) {
        insert(&conn, row);
    }
    for entry in &rest {
        conn.execute_batch(entry)
            .unwrap_or_else(|e| panic!("{entry}: {e}"));
    }
    conn.close().unwrap();
}

fn insert(conn: &Connection, dumped: &Value) {
    let table = dumped["table"].as_str().expect("a table");
    let row = dumped["row"].as_object().expect("a row");
    let columns: Vec<String> = row
        .iter()
        .map(|(c, _)| format!("\"{}\"", c.as_str().unwrap()))
        .collect();
    let marks: Vec<&str> = row.iter().map(|_| "?").collect();
    let sql = format!(
        "INSERT INTO \"{table}\" ({}) VALUES ({})",
        columns.join(", "),
        marks.join(", ")
    );
    let values: Vec<Sql> = row.iter().map(|(_, value)| bound(value)).collect();
    conn.execute(&sql, rusqlite::params_from_iter(values))
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
}

fn bound(value: &Value) -> Sql {
    let Value::Object(typed) = value else {
        assert_eq!(*value, Value::Null, "an untyped value");
        return Sql::Null;
    };
    let (class, inner) = typed.iter().next().expect("one storage class");
    match (class.as_str().expect("a storage class"), inner) {
        ("integer", Value::Int(n)) => Sql::Integer(*n),
        ("real", Value::Int(n)) => Sql::Real(*n as f64),
        ("real", Value::Real(x)) => Sql::Real(*x),
        ("text", Value::String(s)) => Sql::Text(s.to_string_lossy().into_owned()),
        ("blob", Value::String(hex)) => Sql::Blob({
            let hex = hex.as_str().expect("hex");
            (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect()
        }),
        other => panic!("states.jsonl: unknown value {other:?}"),
    }
}

/// A worktree's policy facts as the golden records them (`facts.ts`).
struct TablePolicy {
    checks: bool,
    slow: Option<SlowFacts>,
    groups: Vec<Group>,
    stop_wait_bound_ms: f64,
    slow_max_parallel: f64,
    listing_runners: Vec<String>,
    /// `testFileId` -> (group, slow).
    files: HashMap<String, (String, bool)>,
    on_start: String,
    timeout_ms: Option<f64>,
    slow_trigger: String,
    /// Project -> `kindOfProject`.
    runner_kinds: HashMap<String, String>,
}

/// A policy number as the JS number it is (`f64`): `quietMs` and the Stop wait take any finite
/// number of at least 0, the counts any whole number, `i64` or not.
fn js_number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("a list")
        .iter()
        .map(|s| s.as_str().expect("a string").to_owned())
        .collect()
}

impl TablePolicy {
    fn of(v: &Value) -> Self {
        let slow = match &v["slow"] {
            Value::Null => None,
            slow => Some(SlowFacts {
                slow_globs: slow["slowGlobs"]
                    .as_array()
                    .expect("a list")
                    .iter()
                    .map(|s| s.as_js_str().expect("a string").clone())
                    .collect(),
                stop_wait_ms: js_number(&slow["stopWaitMs"]),
                max_holds: js_number(&slow["maxHolds"]).unwrap(),
                pauses_only: slow["pausesOnly"].as_bool().unwrap(),
            }),
        };
        let groups = v["groups"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| Group {
                name: g["name"].as_str().unwrap().to_owned(),
                index: number(&g["index"]),
                at: g["at"].as_str().unwrap().to_owned(),
                after: strings(&g["after"]),
                quiet_ms: js_number(&g["quietMs"]).unwrap(),
                select: g["select"].as_str().unwrap().to_owned(),
                stop_requires: g["stopRequires"].as_bool().unwrap(),
            })
            .collect();
        let files = v["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                let file = TestFileRef::from_json(f).unwrap();
                let group = f["group"].as_str().unwrap().to_owned();
                (file.id(), (group, f["slow"].as_bool().unwrap()))
            })
            .collect();
        Self {
            checks: v["checks"].as_bool().unwrap(),
            slow,
            groups,
            stop_wait_bound_ms: js_number(&v["stopWaitBoundMs"]).unwrap(),
            slow_max_parallel: js_number(&v["slowMaxParallel"]).unwrap(),
            listing_runners: strings(&v["listingRunners"]),
            files,
            on_start: v["onStart"].as_str().unwrap().to_owned(),
            timeout_ms: js_number(&v["timeoutMs"]),
            slow_trigger: v["slowTrigger"].as_str().unwrap().to_owned(),
            runner_kinds: v["runnerKinds"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(project, kind)| {
                    let project = project.as_str().unwrap().to_owned();
                    (project, kind.as_str().unwrap().to_owned())
                })
                .collect(),
        }
    }

    fn file(&self, file: &TestFileRef) -> &(String, bool) {
        self.files
            .get(&file.id())
            .unwrap_or_else(|| panic!("the golden has no policy facts for {file:?}"))
    }
}

impl PolicyView for TablePolicy {
    fn checks(&self) -> bool {
        self.checks
    }
    fn slow(&self) -> Option<&SlowFacts> {
        self.slow.as_ref()
    }
    fn groups(&self) -> &[Group] {
        &self.groups
    }
    fn group_of(&self, file: &TestFileRef) -> &str {
        &self.file(file).0
    }
    fn is_slow(&self, file: &TestFileRef) -> bool {
        self.slow.is_some() && self.file(file).1
    }
    fn stop_wait_bound_ms(&self) -> f64 {
        self.stop_wait_bound_ms
    }
    fn slow_max_parallel(&self) -> f64 {
        self.slow_max_parallel
    }
    fn listing_runners(&self) -> &[String] {
        &self.listing_runners
    }
    fn baseline_on_start(&self) -> &str {
        &self.on_start
    }
    fn runner_timeout_ms(&self) -> Option<f64> {
        self.timeout_ms
    }
    fn slow_trigger(&self) -> &str {
        &self.slow_trigger
    }
    fn runner_kind(&self, project: &str) -> &str {
        self.runner_kinds
            .get(project)
            .unwrap_or_else(|| panic!("the golden has no runner kind of project {project:?}"))
    }
}

/// The probes' answers the golden records.
struct TableProbes {
    gone: Vec<i64>,
    running: Vec<i64>,
    slots: Vec<Value>,
    slow_slot: Option<Value>,
}

fn held(value: &Value) -> Option<Vec<HeldPermit>> {
    let list = value.as_array()?;
    Some(
        list.iter()
            .map(|p| HeldPermit {
                record: p["record"].clone(),
                unknown: p["unknown"].as_bool() == Some(true),
            })
            .collect(),
    )
}

impl Probes for TableProbes {
    fn harness_gone(&self, process: &HarnessProcess) -> bool {
        self.gone.contains(&process.pid)
    }
    fn pid_runs(&self, pid: i64) -> bool {
        self.running.contains(&pid)
    }
    fn held_permits(&self, dir: &str, permits: f64, group: &str) -> Option<Vec<HeldPermit>> {
        let slot = self
            .slots
            .iter()
            .find(|s| {
                s["dir"] == dir && js_number(&s["permits"]) == Some(permits) && s["group"] == group
            })
            .unwrap_or_else(|| panic!("the golden has no permits of {dir} {permits} {group}"));
        held(&slot["held"])
    }
    fn slow_slot_permits(&self, permits: f64) -> Option<Vec<HeldPermit>> {
        let slot = self
            .slow_slot
            .as_ref()
            .expect("the golden has no slow slot permits");
        assert_eq!(
            js_number(&slot["permits"]),
            Some(permits),
            "slow slot permits"
        );
        held(&slot["held"])
    }
}

fn list(value: &Value) -> Vec<i64> {
    value
        .as_array()
        .map(|items| items.iter().filter_map(number).collect())
        .unwrap_or_default()
}

/// `{ tempRoots, vt }`: the temp roots and the Node pattern the case's fingerprints are read with.
fn fingerprint_rules(facts: &Value) -> FingerprintRules {
    let roots: Vec<&str> = facts["tempRoots"]
        .as_array()
        .expect("tempRoots")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let vt = match facts["vt"].as_str() {
        Some("node22") => VtPattern::Node22,
        Some("node24.21") => VtPattern::Node24_21,
        other => panic!("unknown vt pattern {other:?}"),
    };
    FingerprintRules {
        roots: TempRoots::new(&roots),
        vt,
    }
}

/// The sections Rust reads for one golden case.
fn sections_of(input: &Value) -> Value {
    let dir = TempDir::new();
    let path = dir.0.join("store.sqlite");
    load(&path, input["rows"].as_array().expect("rows"));
    let daemon = DaemonView(input["daemon"].clone());
    let load_now = HostLoad {
        one_minute: match &input["load"]["oneMinute"] {
            Value::Int(n) => Some(*n as f64),
            Value::Real(x) => Some(*x),
            _ => None,
        },
        cpus: number(&input["load"]["cpus"]).unwrap(),
    };
    let policies: HashMap<String, TablePolicy> = input["policies"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(root, facts)| (root.as_str().unwrap().to_owned(), TablePolicy::of(facts)))
        .collect();
    let probes = TableProbes {
        gone: list(&input["gone"]),
        running: list(&input["pidsRunning"]),
        slots: input["slots"].as_array().cloned().unwrap_or_default(),
        slow_slot: input.get("slowSlotPermits").cloned(),
    };
    let rules = fingerprint_rules(&input["fingerprint"]);
    let load_fn = move || load_now;
    let policy_fn = |root: &str| policies.get(root).map(|p| p as &dyn PolicyView);
    let inputs = Inputs {
        worktree_id: input["worktreeId"].as_str().unwrap(),
        root: input["root"].as_str().unwrap(),
        now: number(&input["now"]).unwrap(),
        daemon: &daemon,
        load: &load_fn,
        policy: &policy_fn,
        probes: &probes,
        fingerprint: &rules,
    };
    let collation = Collation::from_env(|key| std::env::var(key).ok());
    let read = squeal_store::read(&path, StoreKind::Main, |s| {
        states_sections(s, &inputs, &collation)
    })
    .unwrap_or_else(|e| panic!("{e}"));
    Value::Object(read)
}

#[test]
fn reproduces_every_golden_case() {
    let text = contract("status-states/states.jsonl");
    let mut failures = Vec::new();
    let mut cases = 0;
    for line in text.lines().filter(|l| !l.is_empty()) {
        let case = squeal_json::parse(line).unwrap();
        let kind = case["kind"].as_str().unwrap_or("");
        assert_eq!(kind, "states", "unknown kind {kind:?} in states.jsonl");
        let name = case["name"].as_str().unwrap().to_owned();
        let expected = &case["output"];
        let actual = sections_of(&case["input"]);
        cases += 1;
        for (key, want) in expected.as_object().unwrap().iter() {
            let key = key.as_str().unwrap();
            let want = squeal_json::to_string(want);
            let got = actual.get(key).map(squeal_json::to_string);
            if got.as_deref() != Some(want.as_str()) {
                failures.push(format!(
                    "{name}: {key}\n  want {want}\n  got  {}",
                    got.unwrap_or_else(|| "(absent)".to_owned())
                ));
            }
        }
        for (key, _) in actual.as_object().unwrap().iter() {
            if expected.get(key.as_str().unwrap()).is_none() {
                failures.push(format!(
                    "{name}: {} is present, TypeScript has none",
                    key.as_str().unwrap()
                ));
            }
        }
        // The whole object too, so the sections' order is held as well.
        if failures.is_empty() {
            assert_eq!(
                squeal_json::to_string(&actual),
                squeal_json::to_string(expected),
                "{name}"
            );
        }
    }
    assert!(cases > 0, "states.jsonl holds no case");
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
