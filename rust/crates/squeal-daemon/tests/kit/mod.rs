//! 032-308: run exported plays on scratch journals. Only the TypeScript
//! judge knows assertion expectations and the permitted failing lines.
mod fixture;
mod readers;
mod tree;

use crate::engine::Repo;
use fixture::Fixture;
use squeal_json::{Object, Value, object, parse};
use std::{collections::HashMap, fs, io::Write, path::Path, process::Command};
use tree::Tree;

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}
fn array(value: &Value) -> &[Value] {
    value.as_array().unwrap()
}

fn play(plan: &Value, bindings: &Value) -> Value {
    let mut fixture = Fixture {
        plan,
        bindings,
        external: Default::default(),
    };
    let mut errors = Vec::new();
    let mut steps = vec![];
    let repo = Repo::init(|root| fixture.plant(root));
    let mut trees = HashMap::<&str, Tree>::new();
    for op in array(&plan["steps"]) {
        let name = text(&op["tree"]);
        let kind = text(&op["kind"]);
        eprintln!("{} {name} {} {kind}", text(&plan["id"]), op["at"]);
        let mut step = Object::new();
        for field in ["at", "tree", "kind"] {
            step.insert(field, op[field].clone());
        }
        if matches!(kind, "open" | "restart") {
            let root = match (name, kind) {
                ("a", "open") => repo.root.clone(),
                ("b", "open") => {
                    let peer = repo.linked();
                    fixture.plant(&peer);
                    peer
                }
                ("a", "restart") => {
                    trees.remove(name).unwrap().retire().unwrap();
                    repo.root.clone()
                }
                _ => panic!("unknown checkout: {op}"),
            };
            let tree = Tree::open(&repo, root, &fixture, &format!("{name}-{kind}"));
            step.insert(
                "listed",
                tree.kit()
                    .listed
                    .iter()
                    .map(|f| &f.path)
                    .collect::<Vec<_>>(),
            );
            assert!(trees.insert(name, tree).is_none());
        } else {
            let tree = trees.get_mut(name).unwrap();
            match kind {
                "switch" => (),
                "lacks" | "holds" => step.insert("readers", readers::closure(tree.kit(), op)),
                "edit" => {
                    tree.edit(&mut fixture, op);
                    readers::edit(&repo, tree.kit(), op, &mut step);
                }
                "run" => {
                    assert_eq!(name, "a", "peer is discovery-only");
                    tree.run(&plan["tests"], &op["cut"], &mut step);
                }
                _ => panic!("unknown action: {op}"),
            }
        }
        steps.push(step);
    }
    for (name, tree) in trees {
        if let Err(e) = tree.retire() {
            errors.push(format!("retire {name}: {e}"));
        }
    }
    if let Err(e) = repo.close() {
        errors.push(format!("close scratch repository: {e}"));
    }
    for dir in fixture.external {
        if let Err(e) = fs::remove_dir_all(&dir) {
            errors.push(format!("remove {}: {e}", dir.display()));
        }
    }
    object! {"id" => text(&plan["id"]), "steps" => steps, "errors" => errors}
}

fn bridge(mode: &str, file: &Path) -> Value {
    let out = Command::new(std::env::var_os("SQUEAL_NODE").expect("set SQUEAL_NODE"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
        .args(["--import", "tsx", "test/kit/export-plans.ts", mode])
        .arg(file)
        .output()
        .unwrap();
    if !out.status.success() && mode == "--judge" && !out.stdout.is_empty() {
        let score = parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
        for form in array(&score["forms"]) {
            if !matches!(text(&form["verdict"]), "PASS" | "KNOWN") {
                eprintln!("{form}");
            }
        }
        panic!("kit judge rejected the plays");
    }
    assert!(out.status.success(), "{mode}: {out:?}");
    let text = if mode == "--judge" {
        String::from_utf8(out.stdout).unwrap()
    } else {
        fs::read_to_string(file).unwrap()
    };
    parse(&text).unwrap()
}

fn expected_ids() -> Vec<String> {
    let mut ids = vec![];
    for pack in [
        "vitest",
        "node-test",
        "jest-29",
        "jest-30",
        "pytest-3.10",
        "pytest-3.13",
    ] {
        for k in 1..=10 {
            let id = format!("{pack}/K{k}");
            ids.push(id.clone());
            let variants: &[&str] = match (pack, k) {
                ("vitest", 8) => &["step-down", "it.fails, step-down"],
                ("node-test", 5) => &["--require", "quoted NODE_OPTIONS"],
                ("node-test", 10) => &["slow"],
                ("jest-29" | "jest-30", 5) => &["setupFilesAfterEnv"],
                ("pytest-3.10" | "pytest-3.13", 5) => &["conftest.py"],
                _ => &[],
            };
            ids.extend(variants.iter().map(|v| format!("{id}/{v}")));
        }
    }
    ids
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv with managed Python 3.10 and 3.13"]
fn journal_matrix() {
    let scratch = tempfile::tempdir().unwrap();
    let plans = bridge("--export", &scratch.path().join("plans.json"));
    let plans = plans.as_array().unwrap();
    let ids = expected_ids();
    assert_eq!(plans.len(), 69);
    assert_eq!(
        plans
            .iter()
            .map(|p| p["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ids
    );
    let bindings = bridge("--prepare", &scratch.path().join("bindings.json"));
    let facts = scratch.path().join("facts.json");
    let played = plans
        .iter()
        .map(|plan| play(plan, &bindings))
        .collect::<Vec<_>>();
    fs::write(&facts, Value::Array(played).to_string()).unwrap();
    let score = bridge("--judge", &facts);
    assert_eq!(score["accepted"], Value::Bool(true));
    let forms = score["forms"].as_array().unwrap();
    assert_eq!(forms.len(), ids.len());
    let mut known = 0;
    for (form, id) in forms.iter().zip(ids) {
        assert_eq!(form["id"], id.as_str());
        // The judge owns assertion semantics. Pin coverage too: deleting a
        // step from the shared exporter and judge must not silently pass.
        let count = match text(&form["scenario"]) {
            "K1" | "K3" => 6,
            "K2" | "K6" | "K9" => 4,
            "K4" | "K5" | "K8" => 5,
            "K7" => 8,
            "K10" => 19,
            other => panic!("unknown scenario: {other}"),
        };
        assert_eq!(array(&form["lines"]).len(), count, "{id}");
        if matches!(id.as_str(), "vitest/K4" | "vitest/K5" | "vitest/K10") {
            assert!(form["known"].as_str().unwrap().starts_with("011 C12:"));
            assert_eq!(form["verdict"], "KNOWN", "{form}");
            known += 1;
        } else {
            assert_eq!(form["verdict"], "PASS", "{form}");
        }
    }
    let pass = forms.len() - known;
    assert_eq!((pass, known), (66, 3));
    writeln!(
        std::io::stderr(),
        "K1-K10: {pass} PASS, {known} KNOWN (Vitest K4/K5/K10, 011 C12), 0 FAIL, 0 UNEXPECTED PASS"
    )
    .unwrap();
    scratch.close().unwrap();
}
