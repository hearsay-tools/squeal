//! 032-1152 B1/B2: a parseable file can still lose an unrelated edit.
use super::*;

const SECONDARY: [&str; 2] = [
    ".config/opencode/config.json",
    ".config/opencode/opencode.jsonc",
];
const NEXT: &str = "0.2.0-beta.105";

fn attempt(h: &Path, shell: bool, version: Option<&str>) -> Command {
    let mut c = cmd(h, shell);
    c.arg("--yes");
    if let Some(v) = version {
        c.args(["--version", v]);
        if shell {
            c.args(["--pi", "--opencode", "--claude"]);
        }
    } else {
        c.arg("--rollback");
    }
    c
}

fn refuses(shell: bool, version: Option<&str>) {
    let tmp = machine();
    let h = tmp.path();
    install(h, true);
    if version == Some(NEXT) {
        fixture::release(h, NEXT);
    }
    let before = |name: &str| fs::read_to_string(h.join(name)).unwrap();
    let history = before("native/previous.json");
    let current = h.join("native/current").read_link().unwrap();
    for (name, field) in [
        (PI, r#""mine":9007199254740993"#),
        (PI, r#""mine":{"x":1,"\u0078":1}"#),
        (OC, r#""mine":[1.0000000000000001]"#),
        ("claude/settings.json", r#""mine":1,"mine":2"#),
    ] {
        let saved = before(name);
        let changed = saved.replacen('{', &format!("{{{field},"), 1);
        write(h, name, &changed);
        if !shell {
            let out = attempt(h, shell, version).arg("--check").output().unwrap();
            assert!(
                String::from_utf8_lossy(&out.stderr).contains(name),
                "{out:?}"
            );
        }
        let out = attempt(h, shell, version).output().unwrap();
        let msg = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && msg.contains(name) && msg.contains("retry"),
            "{name} {field} {out:?}"
        );
        assert_eq!(before(name), changed);
        assert_eq!(before("native/previous.json"), history);
        assert_eq!(h.join("native/current").read_link().unwrap(), current);
        assert!(!h.join("native/pending.json").exists());
        write(h, name, &saved);
    }
}

#[test]
fn rust_refuses_lossy_rollback() {
    refuses(false, None);
}
#[test]
fn shell_refuses_lossy_rollback() {
    refuses(true, None);
}
#[test]
fn rust_refuses_lossy_update_and_reinstall() {
    refuses(false, Some(NEXT));
    refuses(false, Some(BETA));
}
#[test]
fn shell_refuses_lossy_update_and_reinstall() {
    refuses(true, Some(NEXT));
    refuses(true, Some(BETA));
}

fn tuple(path: &str, shell: bool, version: Option<&str>) {
    let tmp = machine();
    let h = tmp.path();
    fs::rename(h.join(OC), h.join(path)).unwrap();
    install(h, true);
    let read = || parse(&fs::read_to_string(h.join(path)).unwrap()).unwrap();
    let entry = read()["plugin"][1].clone();
    assert!(entry.as_str().unwrap().ends_with("opencode/current"));
    let edited = squeal_json::object! {"plugin"=>squeal_json::array!["other",squeal_json::array![entry,squeal_json::object!{"mine"=>7}]]};
    write(h, path, &to_string(&edited));
    if let Some(v) = version {
        fixture::release(h, v);
        ok(&mut attempt(h, shell, Some(v)));
        assert_eq!(read(), edited);
        assert!(!h.join(OC).exists());
    }
    ok(&mut attempt(h, shell, None));
    assert_eq!(read()["plugin"], squeal_json::array!["other"]);
}

#[test]
fn rust_removes_the_secondary_registration_by_source() {
    for v in [None, Some(NEXT), Some(BETA)] {
        for path in SECONDARY {
            tuple(path, false, v);
        }
    }
}
#[test]
fn shell_removes_the_secondary_registration_by_source() {
    for v in [None, Some(NEXT), Some(BETA)] {
        for path in SECONDARY {
            tuple(path, true, v);
        }
    }
}

#[test]
fn escaped_strings_and_exact_decimal_values_remain_editable() {
    for shell in [true, false] {
        let tmp = machine();
        let h = tmp.path();
        install(h, true);
        let text = fs::read_to_string(h.join(PI)).unwrap().replacen(
            '{',
            r#"{"note":"\"x\":9007199254740993","mine":[1.00,10e1,1.5e-6],"#,
            1,
        );
        write(h, PI, &text);
        ok(&mut attempt(h, shell, None));
        let doc = parse(&fs::read_to_string(h.join(PI)).unwrap()).unwrap();
        assert_eq!(to_string(&doc["mine"]), "[1,100,0.0000015]");
        assert_eq!(doc["note"], parse(&text).unwrap()["note"]);
    }
}

#[test]
fn first_switch_also_refuses_a_lossy_document() {
    for shell in [true, false] {
        let tmp = machine();
        let h = tmp.path();
        let text = r#"{"mine":1e400,"plugin":["other"]}"#;
        write(h, OC, text);
        let out = attempt(h, shell, Some(BETA)).output().unwrap();
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(OC),
            "{out:?}"
        );
        assert_eq!(fs::read_to_string(h.join(OC)).unwrap(), text);
        assert_eq!(fs::read_to_string(h.join("bin/squeal")).unwrap(), TS);
        assert!(!h.join("native/current").is_symlink());
    }
}
