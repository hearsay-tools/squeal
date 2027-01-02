//! 032-1425. A daemon that starts has the walks of its store at once, and its own
//! runner says later what the tests import now. Until then no status may call a
//! result current that it found by such a walk.
use super::*;
use squeal_json::{Value, parse};

const WAIT: &str = "--wait=60000";

/// Four tests pass, the daemon ends, and what leads the import of the first one
/// leads to a file that fails it then. Nothing that Squeal compares tells so, and
/// its runner needs two seconds to say it. The daemon that comes next runs.
fn led_elsewhere() -> Repo {
    let r = Repo::new();
    r.only_vitest("globals:false", "");
    r.put("vitest.config.mjs", CONFIG);
    r.put("one.mjs", "export default 1;");
    r.put("two.mjs", "export default 0;");
    for n in 0..4 {
        let from = if n == 0 { "./pick.mjs" } else { "./one.mjs" };
        let test = format!(
            "import {{test}} from 'vitest';import v from '{from}';test('t',()=>{{if(!v)throw Error('red')}});"
        );
        r.put(&format!("t{n}.test.mjs"), &test);
    }
    let git = |args: &[&str]| assert!(r.cmd("git").args(args).status().unwrap().success());
    git(&["add", "-A"]);
    let user = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
    git(&[&user[..], &["commit", "-qm", "tests"]].concat());
    let _ = fs::remove_dir_all(r.root.join("node_modules"));
    pnpm::install(&r.root);
    fs::write(r.root.join("node_modules/.pick"), "one").unwrap();
    let (code, text) = cli(&r, &r.root, &["run", "--all", WAIT]);
    assert_eq!(code, Some(0), "{text}");
    let squeal = r.root.join(".git/squeal");
    until(|| logs(&squeal).contains("4 of 4 stored for other worktrees"));
    let (code, text) = cli(&r, &r.root, &["stop"]);
    assert_eq!(code, Some(0), "{text}");
    fs::write(r.root.join("node_modules/.pick"), "two").unwrap();
    let (code, text) = cli(&r, &r.root, &["start"]);
    assert_eq!(code, Some(0), "{text}");
    r
}

/// The exit code, what it printed, and the same as JSON.
fn status(r: &Repo, args: &[&str]) -> (Option<i32>, Value) {
    let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    let out = cmd.args(["status", "--json"]).args(args).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    (out.status.code(), parse(&text).unwrap())
}

fn fails(r: &Repo, args: &[&str]) {
    let (code, told) = status(r, &[&[WAIT][..], args].concat());
    let logs = logs(&r.root.join(".git/squeal"));
    assert_eq!(code, Some(1), "{args:?}: {} {logs}", told["selection"]);
    assert!(
        logs.contains("4 taken over from other worktrees"),
        "the scene needs them: {logs}"
    );
}

#[test]
#[ignore = "requires pnpm install"]
fn a_wait_for_a_test_waits_for_the_walk_of_this_daemon() {
    fails(&led_elsewhere(), &["t0.test.mjs"]);
}
#[test]
#[ignore = "requires pnpm install"]
fn so_does_one_for_a_folder() {
    fails(&led_elsewhere(), &["."]);
}
/// Nothing reads it by the walks from before.
#[test]
#[ignore = "requires pnpm install"]
fn so_does_one_for_a_source_that_a_test_reads_only_now() {
    fails(&led_elsewhere(), &["two.mjs"]);
}
/// It ends with what edits changed, and holds for no other file (032-1132). In a
/// large repository the daemon confirms for half a minute after its start.
#[test]
#[ignore = "requires pnpm install"]
fn one_without_a_name_says_what_is_not_confirmed() {
    let r = led_elsewhere();
    let (code, text) = cli(&r, &r.root, &["status", WAIT]);
    assert_eq!(code, Some(0), "{text}");
    let last = text.lines().last().unwrap();
    assert!(
        last.contains(" test files current; not confirmed yet: "),
        "{text}"
    );
    fails(&r, &["t0.test.mjs"]);
    let (_, text) = cli(&r, &r.root, &["status", WAIT]);
    assert!(!text.contains("not confirmed yet"), "{text}");
}

/// Once the daemon has looked its results up, and not yet read what `t0` imports.
fn open(r: &Repo) {
    until(|| logs(&r.root.join(".git/squeal")).contains("4 taken over from other worktrees"));
}

#[test]
#[ignore = "requires pnpm install"]
fn a_status_answers_at_once_and_says_what_is_not_confirmed() {
    let r = led_elsewhere();
    open(&r);
    let (code, told) = status(&r, &["t0.test.mjs"]);
    let named = &told["selection"];
    assert_eq!(code, Some(3), "{named}");
    assert_eq!(named["reason"], "pending", "{named}");
    assert_eq!(named["testFiles"][0]["state"], "pending", "{named}");
    let (_, text) = cli(&r, &r.root, &["status"]);
    let line = "Not confirmed yet: the results of ";
    assert!(text.contains(line), "{text}");
    let (code, text) = cli(&r, &r.root, &["status", "--wait=300", "t0.test.mjs"]);
    assert_eq!(code, Some(3), "{text}");
    let why = "still pending at revision 0; not confirmed yet: the results of 1 test file";
    assert!(text.contains(why), "{text}");
    let (_, told) = status(&r, &[]);
    assert!(told["unconfirmedImports"].as_i64() > Some(0), "{told}");
    fails(&r, &["t0.test.mjs"]);
    let (_, text) = cli(&r, &r.root, &["status"]);
    assert!(!text.contains(line), "{text}");
}
