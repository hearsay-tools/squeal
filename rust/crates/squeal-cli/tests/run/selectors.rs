//! 032-1123: a damaged selection cannot implicitly release its old members.
use super::Repo;
use std::{io::Write, process::Stdio};

// A real turn keeps a pause group from running for legitimate reasons.
fn active(r: &Repo) {
    for (name, event) in [
        ("session-start", "SessionStart"),
        ("user-prompt-submit", "UserPromptSubmit"),
    ] {
        let payload = squeal_json::object! {
            "cwd"=>r.root.to_str().unwrap(),
            "session_id"=>"active",
            "hook_event_name"=>event,
            "source"=>"startup",
            "prompt"=>"continue"
        };
        let mut child = r
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .args(["hook", "claude-code", name])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(squeal_json::to_string(&payload).as_bytes())
            .unwrap();
        assert!(child.wait_with_output().unwrap().status.success());
    }
}

fn held(at: &str, hot: bool, error: &str) {
    let r = Repo::new();
    let config = |selector: &str| {
        format!(
            r#"{{"nodeTest":[{{"name":"app","include":["**/*.test.mjs"]}}],
        "checks":[{{"name":"held","runner":"nodeTest",{selector}}},
                  {{"name":"explicit","runner":"nodeTest","at":"edit","tests":["x.test.mjs"]}}],
        "baseline":{{"onStart":"lookup-then-run-missing"}}}}"#
        )
    };
    let good = format!(r#""at":"{at}","tests":["a.test.mjs","b.test.mjs"]"#);
    let bad = match error {
        "tests" => good.replace("\"b.test.mjs\"", "7"),
        "at" => good.replace(at, "bad"),
        key => good.replace("\"at\"", &format!("\"{key}\"")),
    };
    let file = "squeal.config.json";
    if at == "pause" && hot {
        r.put(file, &config(&good));
        r.cli(&["start"], 0);
        active(&r);
    }
    for name in ["a", "b", "free"] {
        r.put(
            &format!("{name}.test.mjs"),
            &format!(
                r#"import t from 'node:test'; import fs from 'node:fs';
            t('mark',()=>fs.appendFileSync('../marks','{name} '));"#
            ),
        );
    }
    let marks = || std::fs::read_to_string(r.root.join("../marks")).unwrap_or_default();
    if hot {
        r.put(file, &config(&good));
        r.cli(&["start"], 0);
        r.cli(&["status", "--wait", "20000", "free.test.mjs"], 0);
        assert_eq!(marks(), "free ");
    }
    r.put(file, &config(&bad));
    if !hot {
        r.cli(&["start"], 0);
    }
    r.put(
        "x.test.mjs",
        "import t from 'node:test';t('changed',()=>{});",
    );
    r.cli(&["status", "--wait", "20000", "x.test.mjs"], 0);
    let answer = r.json(&["status", "--json"], 0);
    assert!(
        answer["configFallback"]
            .as_str()
            .is_some_and(|s| s.contains("squeal.config.json:2") && s.contains("held")),
        "{answer:?}"
    );
    // Give the daemon a complete edit pass without asking for a manual file.
    r.wait_for_status();
    let expected: i64 = if !hot && error == "tests" { 1 } else { 2 };
    let current = r.json(&["status", "--json"], 0);
    assert!(
        !marks().contains('a') && !marks().contains('b'),
        "{at} hot={hot} {error} ran {}",
        marks()
    );
    assert_eq!(
        current["testFileCounts"]["current"], expected,
        "{current:?}"
    );
    r.put(file, &config(&good));
    r.cli(&["status", "--wait", "20000", "free.test.mjs"], 0);
    let fixed = r.json(&["status", "--json"], 0);
    assert!(fixed.get("configFallback").is_none());
    if at != "pause" || hot {
        assert!(marks().split_whitespace().all(|m| m == "free"));
    }
}

#[test]
fn manual_reload() {
    held("manual", true, "tests");
}
#[test]
fn manual_cold() {
    held("manual", false, "tests");
}
#[test]
fn pause_reload() {
    held("pause", true, "tests");
}
#[test]
fn pause_cold() {
    held("pause", false, "tests");
}
#[test]
fn bad_trigger() {
    for key in ["at", "run", "when"] {
        for hot in [false, true] {
            held("manual", hot, key);
        }
    }
}
