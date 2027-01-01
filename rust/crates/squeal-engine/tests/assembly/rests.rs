//! 032-585. A test that changes what it reads with every run gets no result.
//! It runs again ever more seldom, but it is never given up: an edit made
//! during such a run cannot be told from the test's own, and needs a run.
use super::scratch::start;
use super::*;
#[path = "rests/peer.rs"]
mod peer;

const CHILD: &str = "execFileSync('/bin/sh',['-c','/bin/date +%N > left']);";

/// One refused run at this time. Does the file rest after it?
fn refused(e: &mut WorktreeEngine, now: u64) -> bool {
    assert_ne!(result(e, now).files[0].decision, Decision::Accepted);
    // The rest starts with the next step, which the daemon makes at once.
    until(|| {
        assert!(pump(e, now).is_none());
        e.control().ready
    });
    let file = &e.status().files[0];
    assert!(!file.current);
    file.phase == Some(Phase::Unknown)
}

fn reason(e: &WorktreeEngine) -> String {
    let state = e.status().files[0].known.as_ref().unwrap().states[0].clone();
    assert_eq!(state.outcome, Outcome::Unknown);
    state.summary.unwrap().to_string_lossy().into_owned()
}

/// Nothing starts at this time, for as long as a run takes.
fn quiet(e: &mut WorktreeEngine, now: u64) {
    let end = Instant::now() + Duration::from_millis(700);
    while Instant::now() < end {
        assert!(pump(e, now).is_none(), "ran at {now}");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!e.status().running);
    assert_eq!(e.status().files[0].phase, Some(Phase::Unknown));
}

/// Background work waits so long after an edit, and the first change of a file
/// that no run has read before counts as one.
const HOLD: u64 = 120_000;

/// The runs from `now` on until the file rests. Returns when the last one was.
fn rests(e: &mut WorktreeEngine, now: u64) -> u64 {
    let row = [0, 1, 2].map(|n| refused(e, now + n * HOLD));
    assert_eq!(row, [false, false, true]);
    now + 2 * HOLD
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_that_changes_its_inputs_with_every_run_runs_ever_more_seldom() {
    let own = "fs.existsSync('left');const s=String(performance.now())+Math.random();fs.writeFileSync('left',s);read('left',s);";
    let child = format!("{CHILD}fs.readFileSync('left');");
    let adds = "fs.writeFileSync('data/'+process.hrtime.bigint(),'1');fs.readdirSync('data');";
    let child_adds =
        "execFileSync('/bin/sh',['-c','printf 1 > data/$(/bin/date +%N)']);fs.readdirSync('data');";
    for (ignore, body, name) in [
        ("left\n", own, "left"),
        ("left\n", &child, "left"),
        ("", &child, "left"),
        ("", adds, "data/"),
        ("", child_adds, "data/"),
    ] {
        let t = Scratch::new("loops");
        let mut e = start(&t, ignore, &["data/one"], &[], body);
        let mut now = rests(&mut e, 0);
        let why = reason(&e);
        assert!(why.contains(" 3 runs in a row") || why.starts_with("3 runs in a row"));
        assert!(why.contains(&format!("({name}")), "{why}");
        assert!(why.contains("; next run not before "), "{why}");
        quiet(&mut e, now + 29_000);
        now += 30_000;
        // Below no ignored folder somebody else can have moved it (032-1324).
        let waits = match ignore {
            "" => [60_000, 120_000],
            _ => [3_600_000, 7_200_000],
        };
        for wait in waits {
            assert!(refused(&mut e, now));
            quiet(&mut e, now + wait - 1_000);
            now += wait;
        }
        assert!(reason(&e).contains("5 runs in a row"), "{}", reason(&e));
        // Its successor owes it a run, since an edit can have been in the last.
        let owed = e.handover().queued;
        assert_eq!(owed.len(), 1);
        assert_eq!(owed[0].1, e.status().files[0].key);
        e.shutdown().unwrap();
    }
}

/// Edits by hand during the very run after which the test rests. Whatever a
/// person does there, the next run sees it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_during_the_last_run_before_a_rest_is_not_lost() {
    type Edit = fn(&Scratch);
    let edits: [(&str, bool, Edit); 6] = [
        ("code -1", true, |t| {
            t.write("n.mjs", "export default -1;");
        }),
        ("changed", false, |t| t.write("data/one", "changed")),
        ("left=mine", false, |t| t.write("left", "mine")),
        ("three", false, |t| {
            let data = t.0.join("repo/data");
            fs::rename(data.join("two"), data.join("three")).unwrap();
        }),
        ("four", false, |t| t.write("data/four", "4")),
        ("list=one ", false, |t| {
            fs::remove_file(t.0.join("repo/data/two")).unwrap();
        }),
    ];
    for ignore in ["left\n", "left\nn.mjs\n"] {
        for (seen, code, edit) in &edits {
            let t = Scratch::new("last");
            t.write("n.mjs", "export default 1;");
            let body = format!(
                "const n=(await import('./n.mjs')).default;const d=fs.readFileSync('data/one','utf8');\
const l=fs.existsSync('left')?fs.readFileSync('left','utf8'):'';const list=fs.readdirSync('data').join(' ');\
{CHILD}fs.appendFileSync('../ran',`code ${{n}} ${{d}} left=${{l.trim()}} list=${{list}} \\n`);await pause();"
            );
            let mut e = start(&t, ignore, &["data/one", "data/two"], &[], &body);
            assert!(!refused(&mut e, 0));
            assert!(!refused(&mut e, HOLD));
            fs::write(t.0.join("gate"), "").unwrap();
            fs::remove_file(t.0.join("entered")).unwrap();
            until(|| {
                assert!(pump(&mut e, 2 * HOLD).is_none());
                t.0.join("entered").exists()
            });
            edit(&t);
            fs::remove_file(t.0.join("gate")).unwrap();
            assert_eq!(refused(&mut e, 2 * HOLD), !code, "{seen}");
            let wait = if *code { HOLD } else { 30_000 };
            refused(&mut e, 2 * HOLD + wait);
            let ran = fs::read_to_string(t.0.join("ran")).unwrap();
            assert!(ran.lines().last().unwrap().contains(seen), "{seen}: {ran}");
            e.shutdown().unwrap();
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_or_a_request_while_it_rests_runs_it_at_once() {
    let t = Scratch::new("again");
    let body = format!("{CHILD}fs.readFileSync('left');fs.readFileSync('data/one');");
    let mut e = start(&t, "left\n", &["data/one"], &[], &body);
    rests(&mut e, 0);
    t.write("data/one", "new");
    e.reconcile();
    let now = rests(&mut e, 3 * HOLD);
    // Neither an unrelated edit nor another scan.
    t.write("other.txt", "x");
    e.reconcile();
    quiet(&mut e, now + 1_000);
    let file = e.status().files[0].file.clone();
    e.request(std::slice::from_ref(&file), now + 60_000)
        .unwrap();
    let now = rests(&mut e, now + 2_000);
    e.request_live_forced(&[file]).unwrap();
    rests(&mut e, now + 3_000);
    e.shutdown().unwrap();
}

/// The engine sees the write in the middle of the run and cuts it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_long_test_that_changes_its_own_input_rests_too() {
    for ignore in ["left\n", ""] {
        let t = Scratch::new("long");
        let body = format!(
            "fs.readFileSync('left');{CHILD}await new Promise(r=>setTimeout(r,700));fs.readFileSync('left');"
        );
        let mut e = start(&t, ignore, &[], &["left"], &body);
        let now = rests(&mut e, 0);
        assert!(reason(&e).contains("(left)"), "{}", reason(&e));
        quiet(&mut e, now + 29_000);
        assert!(refused(&mut e, now + 30_000));
        e.shutdown().unwrap();
    }
}

/// An agent that edits one source file again and again, so that every run of
/// its test is refused. Each of these edits is known, whatever the runner says
/// about the files that a test loaded.
fn edited_during_every_run(t: &Scratch, source: &str, text: impl Fn(u32) -> String) {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    // The first run can only learn what the test loads.
    if result(&mut e, 0).files[0].decision != Decision::Accepted {
        assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    }
    fs::write(t.0.join("gate"), "").unwrap();
    t.write(source, &text(0));
    e.reconcile();
    for n in 1..=6 {
        let _ = fs::remove_file(t.0.join("entered"));
        // No time passes, so only an edit's own run can start.
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            t.0.join("entered").exists()
        });
        t.write(source, &text(n));
        fs::remove_file(t.0.join("gate")).unwrap();
        let rested = refused(&mut e, 0);
        assert!(!rested, "{source}: rests after edit {n}");
        fs::write(t.0.join("gate"), "").unwrap();
    }
    fs::remove_file(t.0.join("gate")).unwrap();
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn edits_of_one_source_file_during_every_run_never_make_it_rest() {
    let t = Scratch::new("agent");
    let body = "if((await import('./n.mjs')).default<0)throw 1;await pause();";
    super::scratch::project(&t, "", &["data/one"], &[], body);
    t.write("n.mjs", "export default 100;");
    edited_during_every_run(&t, "n.mjs", |n| format!("export default {n};"));

    let t = Scratch::new("agent-node");
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    let wait = "fs.writeFileSync('../entered','');while(fs.existsSync('../gate'))await new Promise(r=>setTimeout(r,10));";
    // One that the imports of the test name, and one that only the run shows.
    t.write("a.test.mjs", &format!("import test from 'node:test';import fs from 'node:fs';import {{createRequire}} from 'node:module';\
const name='./n.cjs';test('works',async()=>{{createRequire(import.meta.url)(name);{wait}}});"));
    t.write("n.cjs", "module.exports=100;");
    edited_during_every_run(&t, "n.cjs", |n| format!("module.exports={n};"));

    let t = Scratch::new("agent-python");
    super::python::python(&t);
    t.write("test_sample.py", "import helper, os, time\n\ndef test_sample():\n    open('../entered', 'w').close()\n    while os.path.exists('../gate'):\n        time.sleep(0.01)\n");
    t.write("helper.py", "n = 100\n");
    edited_during_every_run(&t, "helper.py", |n| format!("n = {n}\n"));
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_or_request_ends_even_a_long_rest_after_unchanged_refusals() {
    let t = Scratch::new("unchanged");
    let body = "read('.tmp/old','old');fs.writeFileSync('.tmp/old','old');";
    let mut e = start(&t, ".tmp/\n", &[], &[".tmp/old"], body);
    let now = rests(&mut e, 0) + 30_000;
    assert!(refused(&mut e, now));
    let why = reason(&e);
    assert!(why.contains("4 runs in a row (.tmp/old)"), "{why}");
    assert!(why.contains("next try in 1 hour"), "{why}");
    quiet(&mut e, now + 3_599_999);
    let now = now + 3_600_000;
    assert!(refused(&mut e, now));
    let why = reason(&e);
    assert!(why.contains("5 runs in a row (.tmp/old)"), "{why}");
    assert!(why.contains("squeal retry"), "{why}");
    assert!(why.contains("next try in 2 hours"), "{why}");
    t.write("other.txt", "x");
    e.reconcile();
    let now = now + 3_600_000;
    quiet(&mut e, now);
    assert_eq!(reason(&e), why);
    let file = e.status().files[0].file.clone();
    e.request(&[file], now + 60_000).unwrap();
    let now = rests(&mut e, now) + 30_000;
    assert!(refused(&mut e, now));
    let config = fs::read_to_string(t.0.join("repo/squeal.config.json")).unwrap();
    let more = config.replacen('{', "{\"runner\":{\"tierSize\":1},", 1);
    t.write("squeal.config.json", &more);
    e.reconcile();
    let now = rests(&mut e, now + HOLD) + 30_000;
    assert!(refused(&mut e, now));
    super::scratch::spec(&t, "a.test.mjs", "throw Error('real failure');");
    e.reconcile();
    let out = result(&mut e, now + HOLD).files.remove(0);
    assert_eq!(out.decision, Decision::Accepted);
    assert!(out.states.iter().any(|s| s.outcome == Outcome::Fail));
    e.shutdown().unwrap();
}

/// 032-1318. The same test with a failure: the first run tells it, and after one more
/// run the file rests until an edit, or until somebody asks for it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_failure_after_a_write_over_an_input_is_told_and_rests() {
    let t = Scratch::new("told");
    let body = "read('.tmp/old','old');fs.writeFileSync('.tmp/old','old');throw Error('told');";
    let mut e = start(&t, ".tmp/\n", &[], &[".tmp/old"], body);
    let told = |e: &mut WorktreeEngine, now| {
        let out = result(e, now).files.remove(0);
        assert_eq!(out.decision, Decision::Seen);
        assert!(out.states.iter().any(|s| s.outcome == Outcome::Fail));
    };
    told(&mut e, 0);
    told(&mut e, 0);
    for now in [31_000, HOLD, 3_600_000, 10_800_000] {
        quiet(&mut e, now);
        assert!(!e.status().files[0].current);
    }
    let file = e.status().files[0].file.clone();
    e.request(&[file], 10_800_000).unwrap();
    told(&mut e, 10_800_000);
    super::scratch::spec(&t, "a.test.mjs", "read('.tmp/old','old');");
    e.reconcile();
    let out = result(&mut e, 10_800_000 + HOLD).files.remove(0);
    assert_eq!(out.decision, Decision::Accepted);
    assert!(out.states.iter().all(|s| s.outcome == Outcome::Pass));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_outside_writer_stops_after_five_runs() {
    let t = Scratch::new("writer");
    let mut e = start(
        &t,
        ".tmp/\n",
        &[],
        &[".tmp/old"],
        "read('.tmp/old','old');await pause();",
    );
    let fifth = 2 * HOLD + 30_000 + 3_600_000;
    for now in [0, HOLD, 2 * HOLD, 2 * HOLD + 30_000, fifth] {
        fs::write(t.0.join("gate"), "").unwrap();
        until(|| {
            assert!(pump(&mut e, now).is_none());
            t.0.join("entered").exists()
        });
        // An outside build replaces an ignored file with equal bytes.
        t.write(".tmp/new", "old");
        fs::rename(t.0.join("repo/.tmp/new"), t.0.join("repo/.tmp/old")).unwrap();
        fs::remove_file(t.0.join("entered")).unwrap();
        fs::remove_file(t.0.join("gate")).unwrap();
        assert_eq!(refused(&mut e, now), now >= 2 * HOLD);
    }
    quiet(&mut e, fifth + 7_199_999);
    assert_eq!(
        result(&mut e, fifth + 7_200_000).files[0].decision,
        Decision::Accepted
    );
    e.shutdown().unwrap();
}

/// 032-872. No key holds such a name, so another run at the same key is refused as
/// well. After its three runs the file costs nothing until an edit, or until somebody
/// asks for it: time and what git writes there start none.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_that_asks_for_a_name_in_git_that_no_key_holds_rests_until_an_edit() {
    const HOUR: u64 = 3_600_000;
    for body in [
        "fs.readFileSync('.git/index');",
        "fs.existsSync('.git/packed-refs');",
        "fs.existsSync('.git');fs.existsSync('.git/packed-refs');",
    ] {
        println!("{body}");
        let t = Scratch::new("git-rests");
        let mut e = start(&t, "", &[], &[], body);
        let mut now = rests(&mut e, 0);
        let why = reason(&e);
        assert!(why.contains("names in .git that no key holds"), "{why}");
        assert!(why.ends_with("; it runs again after an edit, or when you ask"));
        let runs = |e: &WorktreeEngine| e.handover().queued.len();
        let owed = runs(&e);
        for wait in [31_000, HOUR, 2 * HOUR, 30 * HOUR] {
            now += wait;
            quiet(&mut e, now);
        }
        scratch::git(&t, &["pack-refs", "--all"]);
        scratch::git(&t, &["update-index", "--index-version=4"]);
        e.reconcile();
        now += HOUR;
        quiet(&mut e, now);
        assert_eq!(runs(&e), owed);
        // An edit makes another key, which has three runs of its own.
        scratch::spec(&t, "a.test.mjs", &format!("{body}//edit\n"));
        e.reconcile();
        now = rests(&mut e, now + HOLD);
        now += 30 * HOUR;
        quiet(&mut e, now);
        // Nothing in there is read any more: it is saved.
        scratch::spec(&t, "a.test.mjs", "");
        e.reconcile();
        let saved = (1..=2).any(|n| {
            let batch = result(&mut e, now + n * HOLD);
            batch.files[0].decision == Decision::Accepted
        });
        assert!(saved);
        e.shutdown().unwrap();
    }
}
