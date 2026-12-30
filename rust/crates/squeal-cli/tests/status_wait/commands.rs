//! 032-1175: file identities stay root-relative, pasteable commands do not.
use super::{Repo, fs, guard::configure_lookup, parse};

fn from_sub(r: &Repo, args: &[&str], code: i32) -> (String, String) {
    let out = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .current_dir(r.root.join("sub"))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{args:?} {out:?}");
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn retry_and_its_wait_work_from_a_subfolder() {
    let r = configure_lookup();
    fs::create_dir(r.root.join("sub")).unwrap();
    r.run(&["start"], 0);
    let (json, text) = from_sub(&r, &["status", "--json", "../x.test.mjs"], 3);
    let v = parse(&json).unwrap();
    let f = &v["selection"]["testFiles"][0];
    assert_eq!(f["path"], "x.test.mjs");
    assert_eq!(f["command"], "squeal retry ../x.test.mjs");
    assert!(text.contains("`squeal retry ../x.test.mjs`"), "{text}");
    let (retry, _) = from_sub(&r, &["retry", "../x.test.mjs"], 0);
    assert!(
        retry.contains("squeal status --wait 60000 ../x.test.mjs"),
        "{retry}"
    );
    from_sub(&r, &["status", "--wait", "60000", "../x.test.mjs"], 0);
}

#[test]
fn asked_and_failed_retry_quote_the_callers_path() {
    let r = configure_lookup();
    fs::create_dir(r.root.join("sub")).unwrap();
    let file = "./--odd name.test.mjs";
    fs::write(
        r.root.join("sub").join(file),
        "import test from 'node:test';test('bad',()=>{throw Error('ouch')});",
    )
    .unwrap();
    r.run(&["start"], 0);
    let (outstanding, _) = from_sub(&r, &["status", "--full", file], 3);
    assert!(
        outstanding
            .lines()
            .any(|line| line.contains("../x.test.mjs") && line.contains("'./--odd name.test.mjs'")),
        "{outstanding}"
    );
    let (asked, _) = from_sub(&r, &["status", "--wait=10000", file], 1);
    assert!(
        asked.contains("`squeal retry './--odd name.test.mjs'`"),
        "{asked}"
    );
    let (retry, _) = from_sub(&r, &["retry", file, "--reason", "environment"], 0);
    assert!(
        retry.contains("squeal status --wait 60000 './--odd name.test.mjs'"),
        "{retry}"
    );
}

#[test]
fn another_groups_run_uses_the_callers_path() {
    let r = Repo::new();
    fs::create_dir(r.root.join("sub")).unwrap();
    fs::rename(r.root.join("x.test.mjs"), r.root.join("two words.test.mjs")).unwrap();
    fs::write(r.root.join("squeal.config.json"), r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"checks":[{"name":"suite","runner":"nodeTest","tests":["**/y.test.mjs"],"at":"manual"}],"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#).unwrap();
    let (text, _) = from_sub(
        &r,
        &["run", "suite", "../two words.test.mjs", "--wait=10000"],
        3,
    );
    assert!(
        text.contains("`squeal run tests '../two words.test.mjs'`"),
        "{text}"
    );
    from_sub(
        &r,
        &["run", "tests", "../two words.test.mjs", "--wait=10000"],
        0,
    );
}
