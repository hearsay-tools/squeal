//! `test/contracts/status-states/states.jsonl`: each case's store is loaded from its rows into a
//! fresh database with `test/contracts/store/schema.sql`, and the sections Rust reads from it
//! must equal TypeScript's, byte for byte as `JSON.stringify` writes them. Each worktree's policy
//! facts are computed from the files at its root (row 032-15), and must equal the facts the case
//! records, which TypeScript's functions gave.

mod common;

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use common::{TempDir, contract, facts_json, root_of, test_file};

use rusqlite::Connection;
use rusqlite::types::Value as Sql;
use squeal_code::Collation;
use squeal_json::Value;
use squeal_keys::volatile::{TempRoots, VtPattern};
use squeal_states::model::{TestFileRef, number};
use squeal_states::{
    DaemonView, FingerprintRules, HarnessProcess, HeldPermit, HostLoad, Inputs, PolicyFacts,
    PolicyView, Probes, states_sections,
};
use squeal_store::StoreKind;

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

/// A policy number as the JS number it is (`f64`): `quietMs` and the Stop wait take any finite
/// number of at least 0, the counts any whole number, `i64` or not.
fn js_number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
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

/// Each worktree root's policy facts, computed from its recorded files; each must equal the
/// facts the case records for that root.
fn policies_of(name: &str, input: &Value) -> HashMap<String, Rc<dyn PolicyView>> {
    let recorded = input["policies"].as_object().expect("policies");
    let files = input["rootFiles"].as_object().expect("rootFiles");
    let roots = |o: &squeal_json::Object| -> Vec<String> {
        o.iter()
            .map(|(root, _)| root.as_str().expect("a root").to_owned())
            .collect()
    };
    assert_eq!(roots(files), roots(recorded), "{name}: the roots");
    files
        .iter()
        .map(|(root, files)| {
            let root = root.as_str().unwrap();
            let dir = root_of(files);
            let absent = TempDir::new();
            let at = dir
                .as_ref()
                .map_or(absent.0.join("absent"), |d| d.0.clone());
            let facts = PolicyFacts::read(&at).unwrap_or_else(|e| panic!("{name}: {root}: {e}"));
            let want = &input["policies"][root];
            let refs: Vec<TestFileRef> = want["files"]
                .as_array()
                .expect("the recorded files")
                .iter()
                .map(test_file)
                .collect();
            assert_eq!(
                squeal_json::to_string(&facts_json(&facts, &refs)),
                squeal_json::to_string(want),
                "{name}: the policy facts of {root}"
            );
            (root.to_owned(), Rc::new(facts) as Rc<dyn PolicyView>)
        })
        .collect()
}

/// The sections Rust reads for one golden case.
fn sections_of(name: &str, input: &Value) -> Value {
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
    let policies = policies_of(name, input);
    let probes = TableProbes {
        gone: list(&input["gone"]),
        running: list(&input["pidsRunning"]),
        slots: input["slots"].as_array().cloned().unwrap_or_default(),
        slow_slot: input.get("slowSlotPermits").cloned(),
    };
    let rules = fingerprint_rules(&input["fingerprint"]);
    let load_fn = move || load_now;
    let policy_fn = |root: &str| policies.get(root).cloned();
    let collation = Collation::from_env(|key| std::env::var(key).ok());
    let read = squeal_store::read(&path, StoreKind::Main, |s| {
        let wt = input["worktreeId"].as_str().unwrap();
        let row = squeal_store::repos::worktree(s, wt)?;
        let latest = squeal_store::repos::latest_revision(s, wt)?;
        let inputs = Inputs {
            worktree_id: wt,
            worktree: row.as_ref(),
            latest: latest.as_ref(),
            root: input["root"].as_str().unwrap(),
            now: number(&input["now"]).unwrap(),
            daemon: &daemon,
            queue: &squeal_states::Queue::Stored,
            load: &load_fn,
            policy: &policy_fn,
            probes: &probes,
            fingerprint: &rules,
        };
        states_sections(s, &inputs, &collation).map(|sections| sections.json)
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
        let actual = sections_of(&name, &case["input"]);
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
