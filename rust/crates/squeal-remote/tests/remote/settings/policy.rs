//! Project keys stay owned by squeal-policy, never by the user's machine configuration.
use squeal_json::{Value, parse};
use squeal_policy::{ConfigFile, LoadedPolicy};
fn load(s: &str) -> LoadedPolicy {
    LoadedPolicy::of(&ConfigFile::Object(
        parse(s).unwrap().as_object().unwrap().clone(),
    ))
}

#[test]
fn policy_defaults_veto_and_valid_project_shapes() {
    let d = load("{}");
    assert!(d.problems.is_empty());
    let defaults = parse(
        r#"{
        "allowed":true,"needsRepository":[],"alwaysLocal":[],"ignoredInputs":"here","setup":null
    }"#,
    )
    .unwrap();
    assert_eq!(d.policy.get("remote"), Some(&defaults));
    assert_eq!(
        d.policy.get("requires"),
        Some(&parse(r#"{"commands":[]}"#).unwrap())
    );
    for input in [
        r#"{"remote":{"allowed":false,"needsRepository":["test/git/**","x.ts"],
            "alwaysLocal":["proc-live.ts"],"ignoredInputs":"refuse",
            "setup":".squeal/remote-setup.sh"},"requires":{"commands":["git","python3"]}}"#,
        r#"{"requires":{"commands":{
            "packages/web/e2e/*.e2e.ts":["google-chrome",{"command":"ffmpeg","version":"-version"}],
            "*":["git",{"command":"node"}]}}}"#,
    ] {
        let p = load(input);
        assert!(p.problems.is_empty(), "{:?}", p.problems);
        for (k, v) in parse(input).unwrap().as_object().unwrap().iter() {
            assert_eq!(p.policy.get(k.as_str().unwrap()), Some(v));
        }
    }
    assert_eq!(load(r#"{"remote":{"setup":null}}"#).policy, d.policy);
    for bad in [
        r#""/usr/local/bin/setup.sh""#,
        r#""../setup.sh""#,
        r#"".git/hooks/x""#,
        r#""""#,
        r#""a//b""#,
        "3",
    ] {
        let p = load(&format!(r#"{{"remote":{{"setup":{bad}}}}}"#));
        assert_eq!(p.policy, d.policy);
        assert_eq!(p.problems.len(), 1);
    }
    let bad = load(
        r#"{"remote":{"allowed":"no","target":"box","alwaysLocal":"test/**",
            "needsRepository":[1],"ignoredInputs":"local"},"requires":{"commands":"git","repository":true}}"#,
    );
    assert_eq!(bad.policy, d.policy);
    assert_eq!(bad.problems.len(), 7);
    assert_eq!(
        bad.problems[0],
        r#""remote.allowed" must be true or false, got "no""#
    );
    assert_eq!(bad.problems[1], r#"unknown key "remote.target""#);
}

#[test]
fn policy_keeps_good_globs_and_commands_and_reports_each_bad_index() {
    let p = load(
        r#"{"requires":{"commands":["git","/usr/bin/python3","-v","two words","test/**"]},
           "remote":{"needsRepository":["test/git/**","!test/x.ts"],"alwaysLocal":["test/ps/**","!test/x.ts"]}}"#,
    );
    assert_eq!(p.problems.len(), 6);
    assert_eq!(
        p.policy.get("requires").unwrap()["commands"],
        Value::from(vec!["git"])
    );
    let remote = p.policy.get("remote").unwrap();
    assert_eq!(remote["alwaysLocal"], Value::from(vec!["test/ps/**"]));
    assert_eq!(remote["needsRepository"], Value::from(vec!["test/git/**"]));
    let p = load(
        r#"{"requires":{"commands":{"!e2e/**":["google-chrome"],"e2e/**":"google-chrome",
            "web/**":["google-chrome","/usr/bin/chromium",{"command":"ffmpeg","version":""},
            {"command":"ffmpeg","args":"-v"},{"name":"ffmpeg"},3]}}}"#,
    );
    assert_eq!(
        p.policy.get("requires").unwrap()["commands"],
        parse(r#"{"web/**":["google-chrome"]}"#).unwrap()
    );
    assert_eq!(p.problems.len(), 7);
    for i in 1..=5 {
        assert!(
            p.problems[i + 1]
                .as_str()
                .unwrap()
                .contains(&format!("requires.commands.web/**[{i}]"))
        );
    }
}

#[test]
fn remote_policy_keys_are_documented() {
    let reference =
        include_str!("../../../../../../plugins/claude-code/skills/squeal/references/policy.md");
    for (key, val) in [
        ("remote.allowed", "true"),
        ("requires.commands", "[]"),
        ("remote.needsRepository", "[]"),
        ("remote.alwaysLocal", "[]"),
        ("remote.ignoredInputs", "\"here\""),
        ("remote.setup", "null"),
    ] {
        assert!(reference.contains(&format!("| `{key}` | `{val}` |")));
    }
    assert!(
        reference
            .contains("lacks google-chrome for packages/web/e2e/*.e2e.ts; these files run here")
    );
}
