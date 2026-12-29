//! 032-1123: a damaged selection cannot implicitly release its old members.
use super::Repo;

fn held(at: &str, hot: bool, error: &str) {
    let r = Repo::new();
    let config = |selector: &str| {
        format!(
            r#"{{"nodeTest":[{{"name":"app","include":["**/*.test.mjs"]}}],
        "checks":[{{"name":"held","runner":"nodeTest","quietMs":600000,{selector}}},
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
    for name in ["a", "b", "free"] {
        r.put(
            &format!("{name}.test.mjs"),
            &format!(
                r#"import t from 'node:test'; import fs from 'node:fs';
            t('mark',()=>fs.appendFileSync('../marks','{name} '));"#
            ),
        );
    }
    let file = "squeal.config.json";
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
    let answer = r.json(&["status", "--wait", "20000", "x.test.mjs", "--json"], 0);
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
    let fixed = r.json(&["status", "--wait", "20000", "free.test.mjs", "--json"], 0);
    assert!(fixed.get("configFallback").is_none());
    assert!(marks().split_whitespace().all(|m| m == "free"));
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
