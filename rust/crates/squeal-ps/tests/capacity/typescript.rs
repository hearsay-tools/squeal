//! The Rust windows against TypeScript 0.1.812 `createTreeCpu` and `createHostCpu` over the
//! same fixture trees, step by step.

use std::path::Path;
use std::process::Command;

use squeal_json::{Value, parse};

use super::replay::{Seen, replay, scenarios};

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Null => None,
        Value::Int(i) => Some(*i as f64),
        Value::Real(r) => Some(*r),
        other => panic!("not a number: {other:?}"),
    }
}

/// Every scenario's Rust observations equal `recorded`'s, exactly.
fn compare(recorded: &Value) {
    let list = scenarios();
    assert_eq!(recorded.as_object().unwrap().len(), list.len());
    for s in &list {
        let name = s["name"].as_str().unwrap();
        let ts = recorded[name]
            .as_array()
            .unwrap_or_else(|| panic!("{name} not recorded"));
        let rust = replay(s);
        assert_eq!(ts.len(), rust.len(), "{name}: step count");
        for (i, (t, r)) in ts.iter().zip(&rust).enumerate() {
            let same = match r {
                Seen::Open { tree, host } => {
                    t["tree"].as_bool() == Some(*tree) && t["host"].as_bool() == Some(*host)
                }
                Seen::Read(w) => number(&t["tree"]) == w.tree && number(&t["host"]) == w.host,
                Seen::Reset => t.is_null(),
            };
            assert!(same, "{name} step {i}: TS {t:?}, Rust {r:?}");
        }
    }
}

#[test]
fn rust_windows_match_recorded_typescript_steps() {
    compare(&parse(include_str!("expected.json")).unwrap());
}

/// Regenerates the TypeScript side from the repository's `src/core/capacity/cores.ts` and
/// `src/core/ps` (unchanged since `squeal--v0.1.812`) and checks the recording is current.
/// From `rust/`, after `pnpm install --frozen-lockfile` at the repository root:
/// `SQUEAL_NODE=$(command -v node) cargo test -p squeal-ps --test capacity -- --ignored typescript`
#[test]
#[ignore = "needs pnpm install and an absolute SQUEAL_NODE, see capacity/NOTES.md"]
fn recorded_typescript_steps_match_the_live_oracle() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let node = std::env::var_os("SQUEAL_NODE").expect("SQUEAL_NODE");
    assert!(Path::new(&node).is_absolute());
    let out = Command::new(node)
        .current_dir(&root)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .args([
            "--import",
            "tsx",
            "rust/crates/squeal-ps/tests/capacity/oracle.mjs",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let live = parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
    let recorded = parse(include_str!("expected.json")).unwrap();
    assert_eq!(
        squeal_json::to_string(&live),
        squeal_json::to_string(&recorded),
        "expected.json is out of date"
    );
    compare(&live);
}
