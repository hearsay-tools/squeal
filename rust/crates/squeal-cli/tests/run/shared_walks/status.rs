//! 032-1425. A daemon that starts has the walks of its store at once, and its own
//! runner says later what the tests import now. Until then no status may call a
//! result current that it found by such a walk.
use super::*;
use squeal_json::{Value, object, parse};
use std::time::{Duration, Instant};

const WAIT: &str = "--wait=60000";
const OPEN: &str = "so a failure may still come";
const HELP: &str = " status --wait <test file>` waits for the confirmed result of one";

/// What leads the import reads `.pick`. With `slow` it leads where it did, two
/// seconds later. With `broken` no runner starts, with `ends` it is gone as soon as
/// somebody asks for the list of `t0`, and with `hangs` it never answers. `leaves`
/// starts a process that outlives the runner and holds its output open.
fn config() -> String {
    let to = "if(to==='two')await new Promise(done=>setTimeout(done,2000));";
    let more = "if(to==='ends')process.exit(3);
     if(to==='hangs')await new Promise(()=>setInterval(()=>{},1000));
     if(to!=='one')await new Promise(done=>setTimeout(done,2000));
     if(to==='slow')return at+'/one.mjs';";
    let at = "const at=import.meta.dirname;";
    let broken = "const at=import.meta.dirname;
     const now=readFileSync(at+'/node_modules/.pick','utf8');
     if(now.startsWith('leaves'))spawn('sleep',['40'],{detached:true,stdio:'inherit'}).unref();
     if(now==='broken'||now==='leaves, broken')throw Error('no such plugin');";
    assert!(CONFIG.contains(to) && CONFIG.contains(at));
    CONFIG.replace(to, more).replace(at, broken).replace(
        "import {readFileSync}",
        "import {spawn} from 'node:child_process';import {readFileSync}",
    )
}

/// Four tests pass, the daemon ends, and what leads the import of the first one
/// leads to a file that fails it then. Nothing that Squeal compares tells so, and
/// its runner needs two seconds to say it. The daemon that comes next runs.
fn led_elsewhere() -> Repo {
    started("two")
}
fn started(pick: &str) -> Repo {
    started_with(pick, 0, &["run", "--all"])
}
/// `more` tests read what `t0` reads, and only what `asks` names has a result.
fn started_with(pick: &str, more: usize, asks: &[&str]) -> Repo {
    let r = Repo::new();
    r.only_vitest("globals:false", "");
    r.put("vitest.config.mjs", &config());
    let deny = r#"{"testCommand":{"denyWhenCurrent":true}}"#;
    r.put("squeal.config.json", deny);
    r.put("one.mjs", "export default 1;");
    r.put("two.mjs", "export default 0;");
    for n in 0..4 {
        let from = if n == 0 { "./pick.mjs" } else { "./one.mjs" };
        let test = format!(
            "import {{test}} from 'vitest';import v from '{from}';test('t',()=>{{if(!v)throw Error('red')}});"
        );
        r.put(&format!("t{n}.test.mjs"), &test);
    }
    for n in 0..more {
        let test = "import {test} from 'vitest';import './pick.mjs';test('m',()=>{});";
        r.put(&format!("m{n}.test.mjs"), test);
    }
    let git = |args: &[&str]| assert!(r.cmd("git").args(args).status().unwrap().success());
    git(&["add", "-A"]);
    let user = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
    git(&[&user[..], &["commit", "-qm", "tests"]].concat());
    let _ = fs::remove_dir_all(r.root.join("node_modules"));
    pnpm::install(&r.root);
    fs::write(r.root.join("node_modules/.pick"), "one").unwrap();
    let (code, text) = cli(&r, &r.root, &["start"]);
    assert_eq!(code, Some(0), "{text}");
    let (code, text) = cli(&r, &r.root, &[asks, &[WAIT]].concat());
    assert_eq!(code, Some(0), "{text}");
    let squeal = r.root.join(".git/squeal");
    let stored = format!("{0} of {0} stored for other worktrees", 4 + more);
    until(|| logs(&squeal).contains(&stored));
    let (code, text) = cli(&r, &r.root, &["stop"]);
    assert_eq!(code, Some(0), "{text}");
    fs::write(r.root.join("node_modules/.pick"), pick).unwrap();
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
    // No pass: in the sentence of the count, both times, with what can come and helps.
    for start in ["Known failures: 0; ", "Returned on quiet: "] {
        let line = text.lines().find(|l| l.starts_with(start)).unwrap();
        for part in [" not confirmed yet, as ", OPEN, HELP] {
            assert!(line.contains(part), "{line}");
        }
        assert!(!line.contains("current"), "{line}");
    }
    let (_, told) = status(&r, &[WAIT]);
    let wait = &told["wait"];
    assert_eq!(wait["complete"].as_bool(), Some(false), "{wait}");
    assert_eq!(wait["unconfirmedImports"], told["unconfirmedImports"]);
    let note = told["unconfirmedNote"].as_str().unwrap();
    assert!(note.contains(OPEN) && note.contains(HELP), "{note}");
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
    // From the first moment on, also before the daemon has listed the tests.
    let line = " not confirmed yet, as Squeal still reads what ";
    while !logs(&r.root.join(".git/squeal")).contains("4 taken over from other worktrees") {
        let (_, text) = cli(&r, &r.root, &["status"]);
        assert!(text.contains(line), "{text}");
        assert!(!text.contains("all 4 test files current"), "{text}");
    }
    let (code, told) = status(&r, &["t0.test.mjs"]);
    let named = &told["selection"];
    assert_eq!(code, Some(3), "{named}");
    assert_eq!(named["reason"], "pending", "{named}");
    assert_eq!(named["testFiles"][0]["state"], "pending", "{named}");
    let (_, text) = cli(&r, &r.root, &["status"]);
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

/// Most often a list turns out to be the same. Then nothing runs, and the wait ends
/// with the next look, not with an ordinary one a second later.
#[test]
#[ignore = "requires pnpm install"]
fn a_wait_ends_right_after_its_list_is_confirmed() {
    let r = started("slow");
    let done = std::thread::scope(|s| {
        let folder = r.root.join(".git/squeal");
        let done = s.spawn(move || {
            until(|| logs(&folder).contains("all confirmed here"));
            Instant::now()
        });
        let (code, told) = status(&r, &[WAIT, "t0.test.mjs"]);
        let ended = Instant::now();
        assert_eq!(code, Some(0), "{}", told["selection"]);
        assert!(told["unconfirmedImports"].is_null(), "{told}");
        ended.saturating_duration_since(done.join().unwrap())
    });
    assert!(done < Duration::from_millis(900), "{done:?}");
}

/// Tests without a result read the same source, and nothing runs them. Then too the
/// wait has the lists that it holds for read first, not when their turn comes.
#[test]
#[ignore = "requires pnpm install"]
fn a_wait_for_a_source_goes_before_the_lists_of_other_tests() {
    let asks = ["status", "t1.test.mjs", "t2.test.mjs", "m7.test.mjs"];
    let r = started_with("slow", 60, &asks);
    let (code, told) = status(&r, &[WAIT, "one.mjs"]);
    assert_eq!(code, Some(3), "{}", told["selection"]);
    let left = told["unconfirmedImports"].as_i64();
    assert!(left > Some(30), "{left:?} {}", told["selection"]);
}

/// A wait for a test holds for no list but its own.
#[test]
#[ignore = "requires pnpm install"]
fn a_wait_for_another_test_does_not_hold() {
    let r = led_elsewhere();
    let (code, told) = status(&r, &[WAIT, "t2.test.mjs"]);
    assert_eq!(code, Some(0), "{}", told["selection"]);
    assert!(told["unconfirmedImports"].as_i64() > Some(0), "{told}");
    let (code, told) = status(&r, &[WAIT, "one.mjs"]);
    let named = &told["selection"];
    // `t0` still counts to its readers.
    assert_eq!(code, Some(0), "{named}");
    assert_eq!(named["complete"].as_bool(), Some(true), "{named}");
    assert_eq!(named["testFiles"].as_array().unwrap().len(), 3, "{named}");
}

#[test]
#[ignore = "requires pnpm install"]
fn two_waits_at_once() {
    let r = led_elsewhere();
    std::thread::scope(|s| {
        let named = s.spawn(|| fails(&r, &["t0.test.mjs"]));
        let all = s.spawn(|| status(&r, &[WAIT]));
        let (code, told) = all.join().unwrap();
        assert_eq!(code, Some(0), "{told}");
        assert!(told["unconfirmedImports"].as_i64() > Some(0), "{told}");
        named.join().unwrap();
    });
}

/// An edit of what the other tests read, while the list of `t0` is open.
#[test]
#[ignore = "requires pnpm install"]
fn an_edit_while_lists_are_open() {
    let r = led_elsewhere();
    open(&r);
    r.put("one.mjs", "export default 0;");
    for name in ["t1.test.mjs", "one.mjs", "t0.test.mjs"] {
        fails(&r, &[name]);
    }
}

/// The runner cannot start, so no list comes. The wait says why before its limit,
/// also if the configuration leaves a process behind.
#[test]
#[ignore = "requires pnpm install"]
fn a_list_that_no_runner_can_confirm() {
    for pick in ["broken", "leaves, broken"] {
        let r = started(pick);
        for args in [&["t0.test.mjs"][..], &["one.mjs"], &[]] {
            let (code, told) = status(&r, &[&[WAIT][..], args].concat());
            let at = |what: &str| told[what]["waitedMs"].as_i64();
            let waited = at("selection").or(at("wait"));
            assert!(waited < Some(20_000), "{pick}: {told}");
            assert_eq!(code, Some(3), "{pick}: {told}");
            let why = told["failedRunners"].to_string();
            assert!(why.contains("no such plugin"), "{pick}: {told}");
        }
    }
}
/// The runner is gone each time that it is asked, or never answers. Then the limit
/// ends the wait, without a verdict, and the text says what it waited for.
#[test]
#[ignore = "requires pnpm install"]
fn a_list_that_never_comes() {
    for (pick, why) in [
        (
            "hangs",
            "not confirmed yet: the results of 1 test file, as Squeal still reads",
        ),
        (
            "ends",
            "the daemon has not confirmed its list of test files yet",
        ),
    ] {
        let r = started(pick);
        for name in ["t0.test.mjs", "two.mjs"] {
            let from = Instant::now();
            let (code, text) = cli(&r, &r.root, &["status", "--wait=6000", name]);
            println!("{pick} {name} {code:?} {:?}\n{text}", from.elapsed());
            assert_eq!(code, Some(3), "{pick} {name}: {text}");
            assert!(from.elapsed() < Duration::from_secs(9), "{pick} {name}");
            assert!(
                text.contains(why) || name == "two.mjs",
                "{pick} {name}: {text}"
            );
        }
    }
}
/// What a status of all tests says while lists are open is no pass, in text and JSON.
fn no_pass(r: &Repo, args: &[&str]) -> Value {
    let (_, text) = cli(r, &r.root, &[&["status"], args].concat());
    assert!(text.contains(OPEN), "{args:?}: {text}");
    for line in text.lines().filter(|l| l.contains("nown failures")) {
        let open = line.contains(OPEN) && line.contains(HELP);
        assert!(open && !line.contains("current"), "{args:?}: {text}");
    }
    let (_, told) = status(r, args);
    assert!(told["unconfirmedImports"].as_i64() > Some(0), "{told}");
    let note = told["unconfirmedNote"].as_str().unwrap();
    assert!(note.contains(OPEN), "{note}");
    if let wait @ Value::Object(_) = &told["wait"] {
        assert_eq!(wait["complete"].as_bool(), Some(false), "{wait}");
        assert_eq!(wait["unconfirmedImports"], told["unconfirmedImports"]);
    }
    told
}
/// The limit can come before the daemon has said whether lists are open. That is not
/// known then, and no pass.
#[test]
#[ignore = "requires pnpm install"]
fn a_limit_that_ends_before_the_daemon_says_it_leaves_no_pass() {
    let r = started("hangs");
    open(&r);
    for limit in ["--wait=0", "--wait=1", "--wait=25"] {
        for _ in 0..5 {
            let told = no_pass(&r, &[limit]);
            assert!(!told["wait"].is_null(), "{told}");
            let untold = told["unconfirmedUntold"].as_bool() == Some(true);
            assert!(untold || limit != "--wait=0", "{told}");
        }
        let (code, text) = cli(&r, &r.root, &["status", limit, "t0.test.mjs"]);
        assert_eq!(code, Some(3), "{limit}: {text}");
    }
}
/// Nor is it known from one that does not answer. Without a wait nothing vouches for
/// the store then either.
#[test]
#[cfg(target_os = "linux")]
#[ignore = "requires pnpm install"]
fn a_daemon_that_does_not_answer_leaves_no_pass() {
    use crate::daemon::deadline::{daemon_pid, signal};
    struct Stopped(String);
    impl Drop for Stopped {
        fn drop(&mut self) {
            signal(&self.0, "CONT");
        }
    }
    let r = started("hangs");
    open(&r);
    let stopped = Stopped(daemon_pid(&r.root.join(".git")));
    signal(&stopped.0, "STOP");
    let (_, text) = cli(&r, &r.root, &["status"]);
    assert!(text.contains("No verdict"), "{text}");
    assert!(!text.contains("all 4 test files current"), "{text}");
    let told = no_pass(&r, &["--wait=1000"]);
    assert_eq!(told["unconfirmedUntold"].as_bool(), Some(true), "{told}");
    for args in [&["t0.test.mjs"][..], &["--wait=1000", "t0.test.mjs"]] {
        let (code, text) = cli(&r, &r.root, &[&["status"], args].concat());
        assert_eq!(code, Some(3), "{text}");
    }
}
/// A process that the configuration leaves behind holds nothing up by itself.
#[test]
#[ignore = "requires pnpm install"]
fn a_process_that_is_left_behind_holds_no_wait() {
    let r = started("leaves");
    let (code, told) = status(&r, &["--wait=30000", "t2.test.mjs"]);
    assert_eq!(code, Some(0), "{}", told["selection"]);
}

/// While the daemon runs, a tool writes the tsconfig that ours extends, and Git
/// ignores it. With it an import for types only loads its module, which fails. Only
/// the next daemon's runner reads that. No plugin of the project is in it.
#[test]
#[ignore = "requires pnpm install"]
fn without_a_plugin_the_next_runner_can_find_another_list_too() {
    let r = Repo::new();
    r.only_vitest("globals:false", "");
    for folder in ["src", "dist"] {
        fs::create_dir(r.root.join(folder)).unwrap();
    }
    r.put(".gitignore", "node_modules\ndist/\n");
    r.put("tsconfig.json", r#"{"extends":"./dist/tsconfig.json"}"#);
    r.put("dist/tsconfig.json", "{}");
    r.put(
        "src/types.ts",
        "export interface X{a:1}\nthrow new Error('loaded');",
    );
    r.put(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['*.test.ts'],maxWorkers:2}};",
    );
    r.put("src/core.ts", "export const one=1;");
    r.put(
        "src/built.ts",
        "import {one} from './core';import {X} from './types';export const v:number=one;export type Y=X;",
    );
    let test = "import {test,expect} from 'vitest';import {v} from './src/built';test('a',()=>expect(v).toBe(1));";
    r.put("a.test.ts", test);
    for n in 0..4 {
        r.put(
            &format!("b{n}.test.ts"),
            "import {test} from 'vitest';test('b',()=>{});",
        );
    }
    let git = |args: &[&str]| assert!(r.cmd("git").args(args).status().unwrap().success());
    git(&["add", "-A"]);
    let user = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
    git(&[&user[..], &["commit", "-qm", "tests"]].concat());
    let _ = fs::remove_dir_all(r.root.join("node_modules"));
    pnpm::install(&r.root);
    let (code, said) = cli(&r, &r.root, &["run", "--all", WAIT]);
    assert_eq!(code, Some(0), "{said}");
    let squeal = r.root.join(".git/squeal");
    let stored = || logs(&squeal).matches("stored for other worktrees").count();
    until(|| stored() > 0);
    let strict = r#"{"compilerOptions":{"verbatimModuleSyntax":true}}"#;
    r.put("dist/tsconfig.json", strict);
    std::thread::sleep(Duration::from_millis(500));
    r.put("src/core.ts", "export const one=1;// edited");
    r.put("src/more.ts", "export const more=1;");
    cli(&r, &r.root, &["status", WAIT, "src/core.ts"]);
    let end = Instant::now() + Duration::from_secs(90);
    while stored() < 2 {
        assert!(Instant::now() < end, "{}", logs(&squeal));
        std::thread::sleep(Duration::from_millis(50));
    }
    let (code, said) = cli(&r, &r.root, &["stop"]);
    assert_eq!(code, Some(0), "{said}");
    let (code, said) = cli(&r, &r.root, &["start"]);
    assert_eq!(code, Some(0), "{said}");
    std::thread::scope(|s| {
        for n in 0..4 {
            let r = &r;
            s.spawn(move || {
                let (code, told) = status(r, &[WAIT, &format!("b{n}.test.ts")]);
                assert_eq!(code, Some(0), "{}", told["selection"]);
            });
        }
        let (code, told) = status(&r, &[WAIT, "a.test.ts"]);
        assert_eq!(code, Some(1), "{} {}", told["selection"], logs(&squeal));
    });
}

/// What a hook of `session` says. The tool is a run of `t0` by hand.
fn hook(r: &Repo, session: &str, name: &str, event: &str) -> String {
    use std::{io::Write, process::Stdio};
    let root = r.root.to_str().unwrap();
    let tool = object! {"command"=>"npx vitest run t0.test.mjs"};
    let input = object! {
        "session_id" => session,
        "hook_event_name" => event,
        "cwd" => root,
        "source" => "startup",
        "tool_name" => "Bash",
        "tool_input" => tool
    };
    let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    cmd.args(["hook", "claude-code", name]);
    cmd.env("CLAUDE_PROJECT_DIR", root);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.to_string().as_bytes()).unwrap();
    drop(stdin);
    String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
}

/// A project can have it keep an agent from running a test that has a current result. By an open list
/// it has none yet.
#[test]
#[ignore = "requires pnpm install"]
fn no_hook_stops_a_run_by_hand_for_a_result_that_is_not_confirmed() {
    let denied = |r: &Repo| {
        hook(r, "s1", "session-start", "SessionStart");
        hook(r, "s1", "pre-tool-use", "PreToolUse")
    };
    let r = started("hangs");
    open(&r);
    for _ in 0..8 {
        let said = denied(&r);
        assert!(!said.contains("holds current results"), "{said}");
        std::thread::sleep(Duration::from_millis(250));
    }
    let r = started("slow");
    let (code, told) = status(&r, &[WAIT, "t0.test.mjs"]);
    assert_eq!(code, Some(0), "{}", told["selection"]);
    until(|| denied(&r).contains("holds current results"));
}

/// What a session's first message counts, while the list of `t0` is open.
#[test]
#[ignore = "requires pnpm install"]
fn no_hook_calls_all_tests_current_while_lists_are_open() {
    let first = |r: &Repo, session: &str| hook(r, session, "session-start", "SessionStart");
    let current = "all 4 test files are current";
    let r = started("hangs");
    open(&r);
    until(|| {
        let said = first(&r, &format!("{:?}", Instant::now()));
        assert!(!said.contains(current), "{said}");
        // `t0`, and others for which the hooks left no time yet.
        let count = said.split("Known failures: 0; ").nth(1).unwrap_or_default();
        count.contains(" not confirmed yet, as Squeal still reads what ")
            && said.contains(OPEN)
            && said.contains(HELP)
            && said.contains("; 4 test files have a result.")
    });
    let r = started("slow");
    let (code, told) = status(&r, &[WAIT, "t0.test.mjs"]);
    assert_eq!(code, Some(0), "{}", told["selection"]);
    until(|| {
        let said = first(&r, &format!("{:?}", Instant::now()));
        assert!(!said.contains(OPEN), "{said}");
        said.contains(current)
    });
}
