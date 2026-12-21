//! Personal settings beyond 372's bounds against TypeScript 0.1.812 (row 032-403, decision
//! 25924): files over 1 MiB, nesting far past 1,000, numeric spellings, repeated and escaped
//! names, array-index order, malformed UTF-8, truncated text and many projects. Where Node 22's
//! `JSON.stringify` throws on a deep value a problem quotes (from depth 4,165, measured on Boat),
//! Rust says the note Node 26 says and must not fail. Ignored like `ts`: needs `SQUEAL_NODE`.

use crate::fixture::*;
use crate::ts::{Case, case_json, same, typescript};
use std::path::Path;

fn arrays(depth: usize) -> String {
    format!("{}{}", "[".repeat(depth), "]".repeat(depth))
}

/// Each config with the main worktree's root as `main`, as raw bytes.
fn configs(main: &Path) -> Vec<Vec<u8>> {
    let main = main.display();
    let deep = 1_000_000;
    let mut out: Vec<String> = vec![
        // Over 1 MiB, the caps after a large unknown value.
        format!(
            r#"{{"pad":"{}","capacity":{{"hostSlots":2,"projects":{{"{main}":{{"slots":1}}}}}}}}"#,
            "x".repeat(3 << 20)
        ),
        // Deep unknown values beside every cap.
        format!(
            r#"{{"x":{a},"capacity":{{"deep":{a},"hostSlots":2,"backgroundShare":0.25,"projects":{{"{main}":{{"slots":1}}}}}}}}"#,
            a = arrays(deep)
        ),
        // Deep invalid values at known keys: below and above Node 22's stringify limit.
        format!(r#"{{"capacity":{{"hostSlots":{}}}}}"#, arrays(3_000)),
        format!(
            r#"{{"capacity":{{"hostSlots":2,"projects":{{"{main}":{{"slots":{}}},"/q":{}}}}},"runner":{}}}"#,
            arrays(100_000),
            arrays(5_000),
            format!("{}1{}", r#"{"a":"#.repeat(100_000), "}".repeat(100_000))
        ),
        // Numeric spellings.
        format!(r#"{{"capacity":{{"hostSlots":2.0,"projects":{{"{main}":{{"slots":20e-1}}}}}}}}"#),
        r#"{"capacity":{"hostSlots":2e0,"backgroundShare":5e-1}}"#.into(),
        r#"{"capacity":{"hostSlots":1e400,"backgroundShare":-0}}"#.into(),
        // Repeated and escaped names, array-index order, a quoted object in that order.
        format!(
            r#"{{"b":1,"10":1,"capacity":{{"hostSlots":5,"host\u0053lots":3,"projects":{{"{main}":{{"slots":2}},"{main}/":{{"slots":1}},"\/rel":{{"slots":1}}}},"groupSlotScope":{{"b":1,"2":[1.0,-0],"a":"\ud800","b":"\u0041"}}}},"2":1,"b":2}}"#
        ),
        r#"{"capacity":{"hostSlots":2},"capacity":{"backgroundShare":0.5}}"#.into(),
        // Objects printed as written around reordered ones, empties and repeats.
        r#"{"capacity":{"hostSlots":{"a":{"2":1,"1":{"c":[],"c":{}}},"b":[{"k":{}},{}],"e":{},"f":[[],{"0":0,"x":1}]}}}"#.into(),
        // Truncated and invalid deep text.
        "[".repeat(deep),
        format!(r#"{{"capacity":{{"hostSlots":2}},"x":{}]}}"#, arrays(deep)),
        arrays(deep),
    ];
    // Many projects, each spelled twice, the main root among them.
    let mut many = String::from(r#"{"capacity":{"hostSlots":3,"projects":{"#);
    for i in 0..50_000 {
        many.push_str(&format!(
            r#""/r/{i}":{{"slots":2}},"/r/{i}/../{i}":{{"slots":1}},"#
        ));
    }
    many.push_str(&format!(r#""{main}":{{"slots":2}}}}}}}}"#));
    out.push(many);
    let mut bytes: Vec<Vec<u8>> = out.into_iter().map(String::into_bytes).collect();
    // Malformed UTF-8 inside a string, in a name and outside any string.
    let mut utf8 = br#"{"capacity":{"hostSlots":2,"groupSlotScope":""#.to_vec();
    utf8.extend_from_slice(b"\xff\xc3\"},\"\xfe\":1}");
    bytes.push(utf8);
    let mut outside = br#"{"capacity":{"hostSlots":2}}"#.to_vec();
    outside.insert(1, 0xff);
    bytes.push(outside);
    bytes
}

#[test]
#[ignore = "needs SQUEAL_NODE and the TypeScript tree"]
fn ts_large_deep_and_odd_settings_match_typescript() {
    let l = Layouts::new("ts-403");
    let t = &l.tmp;
    let fallback = t.path("fallback");
    let main = std::fs::canonicalize(t.path("main")).unwrap();
    let mut cases = Vec::new();
    for (k, bytes) in configs(&main).into_iter().enumerate() {
        let path = t.path(&format!("cfg-{k}/squeal/config.json"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        for cpus in [1, 8] {
            cases.push(Case {
                tree: l.main(),
                env: Env::new(&fallback).set(
                    "XDG_CONFIG_HOME",
                    t.path(&format!("cfg-{k}")).to_str().unwrap(),
                ),
                cpus,
                last: None,
            });
        }
    }
    let ts = typescript(&cases, &fallback);
    assert_eq!(ts.len(), cases.len());
    let mut threw = Vec::new();
    for (c, t) in cases.iter().zip(&ts) {
        if t["error"].is_null() {
            same(c, t);
            continue;
        }
        // TypeScript threw (Node 22's stringify): Rust gives settings and a note instead.
        let s = try_settings(&c.tree, &c.env, c.cpus).expect("no refusal of a regular file");
        assert!(s.note.is_some(), "{}", case_json(c));
        threw.push(t["error"].as_str().unwrap_or_default().to_owned());
    }
    // Report which cases this Node could not say, for the row's evidence.
    eprintln!(
        "403 differential: {} cases, TypeScript threw on {}: {:?}",
        cases.len(),
        threw.len(),
        threw
    );
}
