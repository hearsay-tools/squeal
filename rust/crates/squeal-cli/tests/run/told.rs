//! 032-1318. A test writes its picture into a folder that Git ignores, and looks
//! at it. Its failure is told, and no result of it is saved.
use super::repo::Repo;
use squeal_json::Value;
use std::{
    fs,
    time::{Duration, Instant},
};

const D: &str = "d.test.mjs";

/// `works` fails after `ms`, beside `other`. Each run that ends leaves a line in `ends`.
fn repo(ms: u32) -> Repo {
    let r = Repo::new();
    r.only_vitest("globals:true,testTimeout:30000", "");
    r.put(".gitignore", "node_modules/\nout/\n");
    fs::create_dir(r.root.join("out")).unwrap();
    r.put("out/old", "");
    let shot = "const p='out/shot-'+process.hrtime.bigint();if(!fs.existsSync(p))fs.writeFileSync(p,'1');fs.readFileSync(p);";
    let wait = format!("await new Promise((r)=>setTimeout(r,{ms}));");
    let end = "fs.appendFileSync('../ends','x');throw Error('ouch')";
    r.put(
        D,
        &format!("import fs from 'node:fs';test('works',async()=>{{{shot}{wait}{end}}});test('other',()=>{{}});"),
    );
    r
}

/// A folder that each run makes anew, and one that a program of the test fills.
const CLEAN: &str = "fs.rmSync('out/d',{recursive:true,force:true});fs.mkdirSync('out/d');if(!fs.existsSync('out/d/a'))fs.writeFileSync('out/d/a',''+Date.now());fs.readFileSync('out/d/a');";
const CHILD: &str = "fs.mkdirSync('out/d',{recursive:true});execFileSync('/bin/sh',['-c','date +%N > out/d/a']);fs.readFileSync('out/d/a');";
const MANUAL: &str = r#"{"coverage":{"enabled":false},"checks":[{"name":"browser","runner":"vitest","at":"manual"}]}"#;

/// As `repo`, and it fails for what `src.mjs` says.
fn imports(shape: &str, config: &str, ms: u32) -> Repo {
    let r = repo(ms);
    r.put("squeal.config.json", config);
    r.put("src.mjs", "export const ok=false;");
    r.put(
        D,
        &format!("import fs from 'node:fs';import{{execFileSync}}from'node:child_process';import{{ok}}from'./src.mjs';test('works',async()=>{{{shape}await new Promise((r)=>setTimeout(r,{ms}));fs.appendFileSync('../ends','x');if(!ok)throw Error('ouch')}});"),
    );
    r
}

fn ends(r: &Repo) -> usize {
    fs::read(r.root.join("../ends")).map_or(0, |all| all.len())
}

/// The first plain status that says `part`, or the last one in 15 s.
fn status_with(r: &Repo, part: &str) -> String {
    let end = Instant::now() + Duration::from_secs(15);
    loop {
        // Before the first daemon has a store this says so, and fails.
        let out = r.cmd(env!("CARGO_BIN_EXE_squeal")).arg("status").output();
        let text = String::from_utf8_lossy(&out.unwrap().stdout).into_owned();
        if text.contains(part) || Instant::now() > end {
            return text;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "requires pnpm install"]
fn a_failure_beside_an_unknown_test_is_told() {
    let r = repo(0);
    let wait = ["--wait", "30000"];
    for args in [
        &["run", "tests", D][..],
        &["run", "tests"],
        &["run", "--all"],
    ] {
        let text = r.cli(&[args, &wait].concat(), 1);
        for part in ["ouch", "1 known failure", "1 failure in this run"] {
            assert!(text.contains(part), "{args:?} {part}: {text}");
        }
    }
    let named = ["status", "--wait", "30000", D];
    for args in [&named[..], &["status"]] {
        let text = r.cli(args, if args.len() > 1 { 1 } else { 0 });
        for part in ["FAIL  ", "works", "ouch", "at d.test.mjs:"] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(!text.contains("PASS"), "{text}");
    }
}

/// 032-1333. The known failure of a named file is an answer, told once.
#[test]
#[ignore = "requires pnpm install"]
fn a_told_failure_answers_for_its_file() {
    let r = imports(CHILD, MANUAL, 0);
    r.cli(&["run", "browser", "--wait", "30000"], 1);
    status_with(&r, "Known failures: 1 ");
    let long = ["status", "--wait", "30000", D];
    for args in [&["status", D][..], &long, &["status", "."]] {
        let text = r.cli(args, 1);
        for once in ["FAIL  ", "ouch", "no result of it is saved"] {
            assert_eq!(text.matches(once).count(), 1, "{args:?} {once}: {text}");
        }
        for part in ["1 known failure: 1 test", ", current"] {
            assert!(text.contains(part), "{args:?} {part}: {text}");
        }
        for wrong in ["no verdict", "Unknown (", "Stale ("] {
            assert!(!text.contains(wrong), "{args:?} {wrong}: {text}");
        }
        let mut json = r.cmd(env!("CARGO_BIN_EXE_squeal"));
        let out = json.args(args).arg("--json").output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        let all = squeal_json::parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
        let wait = &all["selection"];
        assert_eq!(wait["result"], "fail", "{wait:?}");
        assert_eq!(wait["code"], 1, "{wait:?}");
        assert!(wait.get("reason").is_none(), "{wait:?}");
        assert_eq!(wait["verdict"]["byClass"]["current"], 1, "{wait:?}");
        assert_eq!(wait["verdict"]["failures"]["tests"], 1, "{wait:?}");
        let file = &wait["testFiles"][0];
        assert_eq!(file["state"], "current", "{file:?}");
        assert_eq!(file["verdict"], "fail", "{file:?}");
        assert_eq!(file["lastRun"]["saved"], Value::Bool(false), "{file:?}");
    }
    // An edit ends that, until the next run.
    r.put("src.mjs", "export const ok = false;");
    status_with(&r, "Earlier failures: 1 ");
    r.cli(&["status", D], 3);
    // And a pass in doubt is none.
    r.put("src.mjs", "export const ok=true;");
    r.cli(&["run", "browser", "--wait", "30000"], 3);
    let text = r.cli(&long, 3);
    assert!(!text.contains("FAIL  "), "{text}");
}

/// 032-1333. The first failure is the answer, as on the stable release. The runs
/// after it only look whether the result can be saved.
#[test]
#[ignore = "requires pnpm install"]
fn a_run_answers_with_the_first_failure() {
    let config = MANUAL;
    for (shape, config, args) in [
        (CLEAN, config, &["run", "browser", D][..]),
        (CHILD, config, &["run", "browser"]),
        (CLEAN, "{}", &["run", "tests", D]),
        (CHILD, "{}", &["run", "--all"]),
    ] {
        let r = imports(shape, config, 1500);
        let text = r.cli(&[args, &["--wait", "30000"]].concat(), 1);
        assert_eq!(ends(&r), 1, "{args:?}: {text}");
        for part in ["ouch", "1 known failure"] {
            assert!(text.contains(part), "{args:?} {part}: {text}");
        }
    }
}

/// 032-1333. The last run failed, and nothing has changed since.
#[test]
#[ignore = "requires pnpm install"]
fn a_told_failure_is_a_known_one() {
    let r = repo(0);
    r.cli(&["run", "tests", D, "--wait", "30000"], 1);
    r.cli(&["status", "--wait", "30000", D], 1);
    let text = r.cli(&["status"], 0);
    assert!(text.contains("Known failures: 1 "), "{text}");
    assert!(!text.contains("Earlier failures"), "{text}");
    let text = r.cli(&["status", D], 1);
    assert!(text.contains("known failures 1"), "{text}");
}

/// 032-1333. The program of the test wrote a file that the test reads, so the next
/// run would have other inputs. That is no reason to call the failure an earlier
/// one. An edit is.
#[test]
#[ignore = "requires pnpm install"]
fn a_told_failure_is_known_until_an_edit() {
    let r = imports(CHILD, MANUAL, 0);
    for _ in 0..2 {
        r.cli(&["run", "browser", "--wait", "30000"], 1);
        // Also after the runs that look whether it can be saved.
        let text = status_with(&r, "Known failures: 1 ");
        assert!(text.contains("Known failures: 1 "), "{text}");
        assert!(!text.contains("Earlier failures"), "{text}");
    }
    r.put("src.mjs", "export const ok = false;");
    let text = status_with(&r, "Earlier failures: 1 ");
    assert!(text.contains("Known failures: 0"), "{text}");
}

/// 032-1333. While another test still runs, an edit repairs what failed. Then the
/// failure from before the edit is no answer.
#[test]
#[ignore = "requires pnpm install"]
fn a_told_failure_is_no_answer_after_an_edit() {
    let config =
        r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"slow","include":["slow.mjs"]}]}"#;
    let r = imports(CLEAN, config, 0);
    r.put("slow.mjs", "import fs from 'node:fs';import {test} from 'node:test';test('slow',async()=>{while(!fs.existsSync(process.cwd()+'/../go'))await new Promise((r)=>setTimeout(r,50))});");
    let body = fs::read_to_string(r.root.join(D)).unwrap();
    // As slow as it takes to be still running when the other test ends.
    let late = body.replace(
        "if(!ok)",
        "if(ok)await new Promise((r)=>setTimeout(r,4000));if(!ok)",
    );
    r.put(D, &late);
    let (code, text) = std::thread::scope(|scope| {
        let run = scope.spawn(|| {
            let all = ["run", "--all", "--wait", "40000"];
            let out = r.cmd(env!("CARGO_BIN_EXE_squeal")).args(all).output();
            let out = out.unwrap();
            (
                out.status.code(),
                String::from_utf8_lossy(&out.stdout).into_owned(),
            )
        });
        let text = status_with(&r, "Known failures: 1 ");
        assert!(text.contains("Known failures: 1 "), "{text}");
        r.put("src.mjs", "export const ok = true;");
        let end = Instant::now() + Duration::from_secs(15);
        while ends(&r) < 2 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
        }
        r.put("../go", "");
        run.join().unwrap()
    });
    assert!(!text.contains("ouch") && !text.contains("FAIL"), "{text}");
    assert_eq!(code, Some(3), "{text}");
}

/// A test that reads an ignored file beside what it writes, and says so.
fn reader(is: &str, op: &str) -> Repo {
    let r = repo(0);
    r.put("squeal.config.json", MANUAL);
    fs::create_dir(r.root.join("out/d")).unwrap();
    r.put("out/d/input", is);
    r.put(
        D,
        &format!("import fs from 'node:fs';import{{execFileSync}}from'node:child_process';test('works',async()=>{{{op}const is=fs.readFileSync('out/d/input','utf8');fs.appendFileSync('../ends','x');await new Promise((r)=>setTimeout(r,900));if(is=='bad')throw Error('ouch')}});"),
    );
    r
}

/// Somebody else changes that file while the test that has read it runs. Then the
/// run says nothing of the files as they are now (032-1333).
fn foreign(was: &str, now: &str, op: &str, args: &[&str], code: i32) -> String {
    let r = reader(was, op);
    let text = std::thread::scope(|scope| {
        let run = scope.spawn(|| r.cli(&[args, &["--wait", "30000"]].concat(), code));
        let end = Instant::now() + Duration::from_secs(20);
        while ends(&r) < 1 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        r.put("out/d/input", now);
        run.join().unwrap()
    });
    assert!(ends(&r) > 1, "{text}");
    let known = match now {
        "bad" => "Known failures: 1 ",
        _ => "Known failures: 0",
    };
    let status = status_with(&r, known);
    assert!(status.contains(known), "{status}");
    text
}

const TRACE: &str = "const p='out/d/trace-'+process.hrtime.bigint();if(!fs.existsSync(p))fs.writeFileSync(p,'1');fs.readFileSync(p);";

#[test]
#[ignore = "requires pnpm install"]
fn a_repair_by_somebody_else_during_the_run_ends_its_failure() {
    for (op, args) in [
        (CHILD, &["run", "browser"][..]),
        (TRACE, &["run", "browser", D]),
        (TRACE, &["run", "--all"]),
    ] {
        // A pass beside such writes is not saved.
        let text = foreign("bad", "ok", op, args, 3);
        assert!(!text.contains("ouch"), "{args:?}: {text}");
    }
}

#[test]
#[ignore = "requires pnpm install"]
fn a_break_by_somebody_else_during_the_run_is_told() {
    for (op, args) in [(CHILD, &["run", "browser"][..]), (TRACE, &["run", "--all"])] {
        let text = foreign("ok", "bad", op, args, 1);
        assert!(text.contains("ouch"), "{args:?}: {text}");
    }
}

/// The test writes that file too, after it has read it: so it is not its own alone (032-1324).
#[test]
#[ignore = "requires pnpm install"]
fn a_repair_of_a_file_that_the_test_writes_too_ends_its_failure() {
    const OP: &str =
        "const v=fs.readFileSync('out/d/input','utf8').trim();fs.writeFileSync('out/d/input',v);";
    let r = reader("bad ", OP);
    let run = ["run", "browser", D, "--wait", "30000"];
    r.cli(&run, 1);
    let before = ends(&r);
    r.put("out/d/input", "bad ");
    let text = std::thread::scope(|scope| {
        let run = scope.spawn(|| r.cli(&run, 3));
        let end = Instant::now() + Duration::from_secs(20);
        while ends(&r) == before && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        r.put("out/d/input", "ok");
        run.join().unwrap()
    });
    assert!(!text.contains("ouch"), "{text}");
    let status = status_with(&r, "Known failures: 0");
    assert!(status.contains("Known failures: 0"), "{status}");
}

/// The stable release ran the file since, and its rows take the place of ours.
#[test]
#[ignore = "requires pnpm install"]
fn a_told_failure_is_not_known_by_the_rows_of_another_run() {
    let r = repo(0);
    r.cli(&["run", "tests", D, "--wait", "30000"], 1);
    status_with(&r, "Known failures: 1 ");
    for (foreign, known) in [(false, "Known failures: 1 "), (true, "Known failures: 0")] {
        r.stop();
        r.cli(&["status", D], 3);
        if foreign {
            let rows = "UPDATE known_states SET summary='theirs' WHERE outcome='fail'";
            assert_eq!(r.db().execute(rows, []).unwrap(), 1);
        }
        // Before a daemon runs again and after.
        for start in [false, true] {
            if start {
                r.cli(&["start"], 0);
            }
            let text = status_with(&r, known);
            assert!(text.contains(known), "{foreign} {start}: {text}");
        }
        let code = if foreign { 3 } else { 1 };
        r.cli(&["status", D], code);
    }
}

/// The control of the two above: a change after the run.
#[test]
#[ignore = "requires pnpm install"]
fn a_repair_by_somebody_else_after_the_run_makes_its_failure_an_earlier_one() {
    let r = reader("bad", TRACE);
    // The first run finds the file that no key had before. So the next one answers.
    let run = ["run", "browser", D, "--wait", "30000"];
    r.cli(&run, 1);
    let text = status_with(&r, "Known failures: 1 ");
    assert!(text.contains("Known failures: 1 "), "{text}");
    r.put("out/d/input", "ok");
    let text = status_with(&r, "Earlier failures: 1 ");
    assert!(text.contains("Known failures: 0"), "{text}");
    r.cli(&["status", D], 3);
    let text = r.cli(&run, 3);
    assert!(!text.contains("ouch"), "{text}");
}

/// What `status <file>` says, and its JSON.
fn looks(r: &Repo) -> (String, Value) {
    let look = |args: &[&str]| {
        let out = r.cmd(env!("CARGO_BIN_EXE_squeal")).args(args).output();
        String::from_utf8_lossy(&out.unwrap().stdout).into_owned()
    };
    let text = look(&["status", D]);
    let all = squeal_json::parse(&look(&["status", D, "--json"])).unwrap();
    (text, all)
}

/// The first such look that `is`, or the last one in 20 s.
fn look_with(r: &Repo, is: impl Fn(&str, &Value) -> bool) -> (String, Value) {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let (text, all) = looks(r);
        if is(&text, &all) || Instant::now() > end {
            return (text, all);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn runs(all: &Value) -> bool {
    all["testFilesByPhase"]["running"].as_i64() == Some(1)
}

/// Whatever follows the first runs has ended: for two seconds nothing runs or waits.
fn rests(r: &Repo) {
    let end = Instant::now() + Duration::from_secs(60);
    let mut since = Instant::now();
    while since.elapsed() < Duration::from_secs(2) {
        let (text, all) = looks(r);
        let count = |phase: &str| all["testFilesByPhase"][phase].as_i64().unwrap_or(0);
        if count("running") + count("queued") > 0 {
            since = Instant::now();
        }
        assert!(Instant::now() < end, "{text}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// 032-1333. Somebody else writes an ignored file that the test read, again and
/// again. The run of a manual group goes on, and is shown. An edit ends it.
#[test]
#[ignore = "requires pnpm install"]
fn a_manual_run_is_shown_to_its_end_when_an_ignored_file_moves() {
    let r = imports("fs.readFileSync('out/old');", MANUAL, 5000);
    let source = |n: u32| r.put("src.mjs", &format!("export const ok=false;//{n}"));
    r.cli(&["run", "browser", D, "--wait", "30000"], 1);
    for (turn, edit) in [(0, false), (1, true)] {
        source(turn);
        r.cli(&["run", "browser", D], 0);
        let (text, all) = look_with(&r, |_, all| runs(all));
        assert!(runs(&all), "{turn}: {text}");
        let before = ends(&r);
        let mut checked = 0;
        for write in 0..3 {
            if edit {
                source(9);
                break;
            }
            r.put("out/old", &write.to_string());
            std::thread::sleep(Duration::from_millis(900));
            let (text, all) = looks(&r);
            if ends(&r) > before {
                break;
            }
            let file = &all["selection"]["testFiles"][0];
            let what = format!("{write}: {text}\n{file:?}");
            assert!(text.contains("1 running: d.test.mjs"), "{what}");
            assert!(runs(&all), "{what}");
            assert_eq!(file["reason"], "running", "{what}");
            checked += 1;
        }
        assert!(edit || checked > 0);
        let (text, all) = look_with(&r, |_, all| !runs(all));
        assert!(!runs(&all), "{turn}: {text}");
        assert_eq!(ends(&r) > before, !edit, "{turn}: {text}");
    }
}

/// 032-1333. The failure stays the verdict, and the text says that a run goes on.
#[test]
#[ignore = "requires pnpm install"]
fn a_told_failure_says_that_its_file_runs_again() {
    // Until the run writes its files again, its failure is the one of this key.
    let shape = format!("await new Promise((r)=>setTimeout(r,3000));{CLEAN}");
    let r = imports(&shape, r#"{"coverage":{"enabled":false}}"#, 0);
    r.cli(&["run", "tests", D, "--wait", "30000"], 1);
    let text = status_with(&r, "Known failures: 1 ");
    assert!(text.contains("Known failures: 1 "), "{text}");
    rests(&r);
    r.cli(&["retry", D], 0);
    let again = "; it runs again now";
    let (text, _) = look_with(&r, |text, _| text.contains(again));
    assert!(text.contains(again) && text.contains("ouch"), "{text}");
    // Two calls made each look, so the text alone says when the run has ended. Between one
    // run and the next the list is open and nothing runs: a look that ends just then
    // shows neither, but not two in a row.
    let blind = std::cell::Cell::new(false);
    let (text, _) = look_with(&r, |text, _| {
        let told = text.contains("ouch");
        let shown = told || text.contains("1 running: d.test.mjs");
        let before = blind.replace(!shown);
        assert!(shown || !before, "{text}");
        told && !text.contains(again)
    });
    assert!(!text.contains(again) && text.contains("ouch"), "{text}");
}

/// 032-1333. The failing file has ended, and another one of the same run goes on. Its
/// failure comes with the end of the run: a wait holds until then.
#[test]
#[ignore = "requires pnpm install"]
fn a_wait_holds_while_another_file_of_the_run_goes_on() {
    let r = imports(CLEAN, MANUAL, 0);
    r.put(
        "e.test.mjs",
        "import './src.mjs';test('slow',async()=>{await new Promise((r)=>setTimeout(r,6000))});",
    );
    let run = ["run", "browser", "--wait", "40000"];
    r.cli(&run, 1);
    rests(&r);
    // So that both are due again, and run together.
    r.put("src.mjs", "export const ok=false;//");
    let before = ends(&r);
    r.cli(&run[..2], 0);
    let end = Instant::now() + Duration::from_secs(20);
    while ends(&r) == before && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    // The other file still takes some seconds.
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        let (text, all) = looks(&r);
        let running = all["testFilesByPhase"]["running"].as_i64();
        assert!(text.contains("1 running: d.test.mjs"), "{running:?} {text}");
    }
    let text = r.cli(&["status", "--wait", "40000", D], 1);
    assert!(text.contains("ouch"), "{text}");
}

/// 032-1333. Somebody asks for the file after it has ended, and its run goes on for
/// another file. Then it runs once more, neither never nor twice.
#[test]
#[ignore = "requires pnpm install"]
fn a_file_asked_for_after_it_ended_gets_one_run_more() {
    one_run_more(
        MANUAL,
        0,
        [
            &["retry", D, "--reason", "environment"],
            &["run", "browser", D],
        ],
    );
}

/// The same for an edit's run. That one takes only files that need a like time.
#[test]
#[ignore = "requires pnpm install"]
fn a_file_asked_for_beside_an_edits_run_gets_one_run_more() {
    one_run_more(
        r#"{"coverage":{"enabled":false}}"#,
        2500,
        [
            &["retry", D, "--reason", "environment"],
            &["run", "tests", D],
        ],
    );
}

fn one_run_more(config: &str, ms: u32, asks: [&[&str]; 2]) {
    // It makes its file anew if that is gone, and then its key moves once.
    let once = "const p='out/x';if(!fs.existsSync(p))fs.writeFileSync(p,''+Date.now());fs.readFileSync(p);";
    let pass = "export const ok=true;";
    for ask in asks {
        let r = imports(once, config, ms);
        r.put("src.mjs", pass);
        r.put(
            "e.test.mjs",
            "import './src.mjs';test('slow',async()=>{await new Promise((r)=>setTimeout(r,7000))});",
        );
        let manual = config == MANUAL;
        let group = if manual { "browser" } else { "tests" };
        r.cli(&["run", group, "--wait", "60000"], 0);
        rests(&r);
        let before = ends(&r);
        fs::remove_file(r.root.join("out/x")).unwrap();
        r.put("src.mjs", &format!("{pass}//"));
        if manual {
            r.cli(&["run", group], 0);
        }
        let end = Instant::now() + Duration::from_secs(30);
        while ends(&r) == before && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_millis(1500));
        let (text, _) = looks(&r);
        // What an edit made due waits for its next run as soon as its key has moved.
        let due = text.contains("1 queued behind 1 running: d.test.mjs") && !manual;
        let shown = due || text.contains("1 running: d.test.mjs");
        assert!(shown && !text.contains("Stale"), "{ask:?}: {text}");
        assert_eq!(ends(&r), before + 1, "{ask:?}");
        r.cli(ask, 0);
        // The other file ends, and then what follows.
        let end = Instant::now() + Duration::from_secs(25);
        while ends(&r) < before + 2 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_secs(4));
        assert_eq!(ends(&r), before + 2, "{ask:?}");
        let text = r.cli(&["status", "--wait", "30000", D], 0);
        assert!(text.contains("no known failures"), "{ask:?}: {text}");
        r.stop();
    }
}
