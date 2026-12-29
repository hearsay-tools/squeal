//! Row 032-11: every line of `test/contracts/policy/cases.jsonl` reproduced.
//!
//! Each case builds its worktree root in a temporary directory as the generator did
//! (`test/contracts/policy/generate.ts`), runs the Rust reader and compares its output with the
//! line's, as `JSON.stringify` text with the root written `<root>`. A kind with no reader fails.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use squeal_json::{Object, Value};
use squeal_policy::status::{config_problems, ignored_config, vitest_excluded};
use squeal_policy::{LoadedPolicy, POLICY_FILE, load_policy};

const CASES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../test/contracts/policy/cases.jsonl"
);

/// Writes the case's `squeal.config.json` and other files at `root`.
fn write_case(root: &Path, input: &Value) {
    let file = &input["file"];
    let path = root.join(POLICY_FILE);
    let text = || {
        file["text"]
            .as_js_str()
            .expect("text")
            .to_string_lossy()
            .into_owned()
    };
    match file["kind"].as_str().expect("a file kind") {
        "text" => fs::write(&path, text()).unwrap(),
        "bytes" => fs::write(&path, hex(file["hex"].as_str().unwrap())).unwrap(),
        "missing" => {}
        "directory" => fs::create_dir(&path).unwrap(),
        "loop" => symlink(POLICY_FILE, &path).unwrap(),
        "unreadable" => {
            fs::write(&path, text()).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
            assert!(
                fs::read(&path).is_err(),
                "a mode-000 file is readable here (root?)"
            );
        }
        other => panic!("unknown file kind {other}"),
    }
    for (name, content) in input["files"]
        .as_object()
        .into_iter()
        .flat_map(Object::iter)
    {
        let at = root.join(name.as_str().unwrap());
        match content.as_js_str() {
            Some(text) => fs::write(at, text.to_string_lossy().as_bytes()).unwrap(),
            None => fs::create_dir(at).unwrap(),
        }
    }
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

fn strings(list: &[squeal_json::JsString]) -> Value {
    Value::Array(list.iter().map(Value::from).collect())
}

/// The top-level keys of `policy` whose JSON differs from the defaults', in its order.
fn changed(policy: &Object, defaults: &Object) -> Object {
    policy
        .iter()
        .filter(|(key, value)| {
            let default = key.as_str().and_then(|key| defaults.get(key));
            default.map(squeal_json::to_string) != Some(squeal_json::to_string(value))
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn reproduce(kind: &str, root: &Path, input: &Value, defaults: &LoadedPolicy) -> Option<Value> {
    let loaded = load_policy(root);
    let mut out = Object::new();
    match kind {
        "defaults" => return Some(Value::Object(loaded.policy)),
        "load" => {
            out.insert("changed", changed(&loaded.policy, &defaults.policy));
            out.insert("problems", strings(&loaded.problems));
            out.insert("unparsed", loaded.unparsed);
            out.insert("unknownKeys", strings(&loaded.unknown_keys));
            if let Some(problems) = config_problems(&loaded) {
                out.insert("configProblems", strings(problems));
            }
        }
        "ignoredConfig" => {
            let own = input["own"].as_str().expect("own");
            let rules = ignored_config(&loaded, input["daemon"].as_str(), own);
            if !rules.is_empty() {
                let rules: Vec<Value> = rules.iter().map(|r| r.to_value()).collect();
                out.insert("ignoredConfig", rules);
            }
        }
        "vitestExcluded" => {
            let excluded = vitest_excluded(root, &loaded);
            if !excluded.projects.is_empty() {
                out.insert("vitestExcluded", strings(&excluded.projects));
            }
            if !excluded.files.is_empty() {
                out.insert("vitestExcludedFiles", strings(&excluded.files));
            }
        }
        _ => return None,
    }
    Some(Value::Object(out))
}

#[test]
fn reproduces_every_case() {
    let lines = fs::read_to_string(CASES).expect("cases.jsonl");
    let scratch: PathBuf =
        std::env::temp_dir().join(format!("squeal-policy-contract-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).unwrap();
    let defaults = LoadedPolicy::defaults();
    let (mut matched, mut failures) = (0, Vec::new());
    for (number, line) in lines.lines().enumerate() {
        let case = squeal_json::parse(line).expect("a case is JSON");
        let kind = case["kind"].as_str().expect("a case has a kind");
        let at = format!(
            "line {} {kind} {:?}",
            number + 1,
            case["name"].as_str().unwrap_or("")
        );
        let root = scratch.join(number.to_string());
        fs::create_dir(&root).unwrap();
        write_case(&root, &case["input"]);
        let actual = reproduce(kind, &root, &case["input"], &defaults);
        let expected = squeal_json::to_string(&case["output"]);
        let root_text = root.to_str().unwrap();
        match actual.map(|v| squeal_json::to_string(&v).replace(root_text, "<root>")) {
            None => failures.push(format!("{at}: no reader for this kind")),
            Some(actual) if actual == expected => matched += 1,
            Some(actual) => {
                failures.push(format!("{at}:\n  expected {expected}\n  actual   {actual}"))
            }
        }
        let config = root.join(POLICY_FILE);
        if fs::symlink_metadata(&config).is_ok_and(|m| m.is_file()) {
            fs::set_permissions(&config, fs::Permissions::from_mode(0o600)).unwrap();
        }
    }
    fs::remove_dir_all(&scratch).unwrap();
    assert!(
        failures.is_empty(),
        "{} of {} cases differ:\n{}",
        failures.len(),
        matched + failures.len(),
        failures.join("\n")
    );
    assert!(matched > 300, "only {matched} cases read");
}

#[test]
fn bounded_policy_reads_only_a_regular_file_up_to_one_mib() {
    use squeal_policy::load_bounded_policy;
    let root = std::env::temp_dir().join(format!("squeal-bounded-policy-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let path = root.join(POLICY_FILE);
    assert_eq!(
        load_bounded_policy(&root).unwrap(),
        LoadedPolicy::defaults()
    );

    let target = root.join("target");
    fs::write(&target, "{}").unwrap();
    symlink(&target, &path).unwrap();
    assert!(load_bounded_policy(&root).is_err());
    fs::remove_file(&path).unwrap();

    let mut bytes = br#"{"runner":{"tierSize":42}}"#.to_vec();
    bytes.resize(1 << 20, b' ');
    fs::write(&path, &bytes).unwrap();
    assert_eq!(load_bounded_policy(&root).unwrap(), load_policy(&root));
    bytes.push(b' ');
    fs::write(&path, &bytes).unwrap();
    assert!(load_bounded_policy(&root).is_err());
    fs::write(&path, "{").unwrap();
    assert_eq!(
        load_bounded_policy(&root).unwrap().problems,
        load_policy(&root).problems
    );
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_bad_group_field_does_not_move_manual_files_to_edit() {
    use squeal_policy::{facts::PolicyFacts, load_bounded_policy};
    let root = std::env::temp_dir().join(format!("squeal-groups-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    for (fields, wanted, other) in [
        (
            r#""tests":["a.js"],"at":"manual","limits":{"maxParallel":0}"#,
            "manual",
            "edit",
        ),
        (
            r#""tests":["a.js"],"at":"manual","extra":1"#,
            "manual",
            "edit",
        ),
        (
            r#""tests":["a.js"],"at":"manual","after":["missing"]"#,
            "manual",
            "edit",
        ),
        (
            r#""tests":["a.js"],"at":"stop","quietMs":-1"#,
            "stop",
            "edit",
        ),
        (r#""tests":["a.js"],"at":"soon""#, "manual", "edit"),
        (r#""tests":["a.js",false],"at":"edit""#, "manual", "manual"),
    ] {
        let source = format!(r#"{{"checks":[{{"name":"suite","runner":"vitest",{fields}}}]}}"#);
        fs::write(root.join(POLICY_FILE), source).unwrap();
        let p = load_bounded_policy(&root).unwrap();
        assert!(!p.problems.is_empty());
        assert!(
            !p.problems
                .iter()
                .any(|e| e.to_string_lossy().contains("left out"))
        );
        let facts = PolicyFacts::of(&root, &p).unwrap();
        let at = |file: &str| {
            &facts
                .group_of("", &file.encode_utf16().collect::<Vec<_>>())
                .at
        };
        assert_eq!(at("a.js"), wanted, "{fields}");
        assert_eq!(at("b.js"), other, "{fields}");
    }
    fs::remove_dir_all(&root).unwrap();
}
