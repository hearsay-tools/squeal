//! 032-585. A test that changes what it reads with every run gets no result.
//! It runs again ever more seldom, but it is never given up: an edit made
//! during such a run cannot be told from the test's own, and needs a run.
use super::scratch::start;
use super::*;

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
    let own = "const s=String(performance.now())+Math.random();fs.writeFileSync('left',s);read('left',s);";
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
        for wait in [60_000, 120_000] {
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
