//! The Rust policy against the TypeScript 0.1.812 pool, step by step.

use super::replay::replay;
use squeal_json::{Value, parse, to_string};
use std::path::Path;
use std::process::Command;

fn scenarios() -> Value {
    parse(include_str!("scenarios.json")).unwrap()
}

/// Every scenario's Rust observations equal `recorded`'s, step by step.
fn compare(recorded: &Value) {
    let scenarios = scenarios();
    let list = scenarios.as_array().unwrap();
    assert_eq!(recorded.as_object().unwrap().len(), list.len());
    for s in list {
        let name = s["name"].as_str().unwrap();
        let ts = recorded[name]
            .as_array()
            .unwrap_or_else(|| panic!("{name} not recorded"));
        let rust = replay(s);
        assert_eq!(ts.len(), rust.len(), "{name}: step count");
        for (i, (t, r)) in ts.iter().zip(&rust).enumerate() {
            let (t, r) = (to_string(t), to_string(r));
            assert!(
                t == r,
                "{name} step {i} {}\n  TS   {t}\n  Rust {r}",
                to_string(&s["steps"][i])
            );
        }
    }
}

#[test]
fn rust_policy_matches_recorded_typescript_steps() {
    compare(&parse(include_str!("expected.json")).unwrap());
}

/// Regenerates the TypeScript side from the repository's `src/core/capacity`
/// (unchanged since `squeal--v0.1.812`) and checks the recording is current.
/// From `rust/`, after `pnpm install --frozen-lockfile` at the repository root:
/// `SQUEAL_NODE=$(command -v node) cargo test -p squeal-scheduler --test capacity_host -- --ignored`
#[test]
#[ignore = "needs pnpm install and an absolute SQUEAL_NODE, see host/NOTES.md"]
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
            "rust/crates/squeal-scheduler/tests/capacity_host/oracle.mjs",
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
        to_string(&live),
        to_string(&recorded),
        "expected.json is out of date"
    );
    compare(&live);
}
