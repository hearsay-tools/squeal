//! 032-891. What a run is when the memory of the machine runs out.
use super::*;

/// The test process and its host tell their value.
#[cfg(target_os = "linux")]
const TELL: &str = "const of=p=>fs.readFileSync(`/proc/${p}/oom_score_adj`,'utf8').trim();fs.writeFileSync('../told',of(process.pid)+' '+of(process.ppid))";

/// The kernel ends a run before the daemon, whose loss costs every worktree.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_runner_and_its_tests_end_before_the_daemon() {
    let own = fs::read_to_string("/proc/self/oom_score_adj").unwrap();
    let own: i32 = own.trim().parse().unwrap();
    let want = (own.max(0) + 500).min(1000);
    let vitest = Scratch::new("vitest");
    scratch::project(&vitest, "", &[], &[], TELL);
    let node = Scratch::new("node");
    node.write(
        "a.test.mjs",
        &format!(
            "import test from 'node:test';import fs from 'node:fs';test('works',()=>{{{TELL}}});"
        ),
    );
    node.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    for t in [vitest, node] {
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        until(|| {
            pump(&mut e, 0);
            assert!(e.status().problem.is_none(), "{:?}", e.status());
            fs::read_to_string(t.0.join("told")).is_ok_and(|s| !s.is_empty())
        });
        e.shutdown().unwrap();
        let told = fs::read_to_string(t.0.join("told")).unwrap();
        assert_eq!(told, format!("{want} {want}"), "{:?}", t.0);
    }
}

/// Steps with a clock that runs 20 times faster, so that no pause costs time.
/// Says how each run ended.
fn fast(
    e: &mut WorktreeEngine,
    start: Instant,
    done: impl Fn(&WorktreeEngine) -> bool,
) -> Vec<Decision> {
    let mut said = vec![];
    until(|| {
        let batch = pump(e, 20 * start.elapsed().as_millis() as u64);
        said.extend(batch.iter().flat_map(|b| &b.files).map(|f| f.decision));
        done(e)
    });
    said
}

fn why(e: &WorktreeEngine) -> String {
    let known = e.status().files.first().and_then(|f| f.known.clone());
    let state = known.map(|k| k.states[0].clone());
    let why = state.and_then(|s| (s.outcome == Outcome::Unknown).then_some(s.summary?));
    why.map(|w| w.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// It runs again and again, with longer and longer pauses, and is no failure.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_runner_that_is_ended_in_each_run_is_the_reason_and_not_the_inputs() {
    let t = Scratch::new("host");
    let body = "if(fs.existsSync('../kill')){process.kill(process.ppid,'SIGKILL');await new Promise(()=>{})}";
    fs::write(t.0.join("kill"), "").unwrap();
    let mut e = scratch::start(&t, "", &[], &[], body);
    let start = Instant::now();
    for runs in [3, 4] {
        let lost = format!(
            "{runs} runs in a row were lost (vitest: exited (signal: 9 (SIGKILL))); next run not before "
        );
        let told = format!(" {runs} runs in a row");
        let said = fast(&mut e, start, |e| {
            (" ".to_owned() + &why(e)).contains(&told)
        });
        assert!(!said.contains(&Decision::Accepted), "{said:?}");
        assert!(why(&e).starts_with(&lost), "{}", why(&e));
    }
    fs::remove_file(t.0.join("kill")).unwrap();
    let said = fast(&mut e, start, |e| {
        e.status().files.first().is_some_and(|f| f.current)
    });
    assert_eq!(said.last(), Some(&Decision::Accepted));
    let known = e.status().files[0].known.clone().unwrap();
    assert!(known.states.iter().all(|s| s.outcome == Outcome::Pass));
    e.shutdown().unwrap();
}

/// The kernel counts its kills. Here a file does, and `kill()` in the test
/// raises it.
fn counted(name: &str, body: &str) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new(name);
    let kill = "const kill=()=>{const n=+fs.readFileSync('../vmstat','utf8').split(' ').at(-1);fs.writeFileSync('../vmstat','pgfault 9\\noom_kill '+(n+1))};";
    let run = "fs.appendFileSync('../runs','.');";
    scratch::project(&t, "", &[], &[], &format!("{kill}{run}{body}"));
    fs::write(t.0.join("vmstat"), "pgfault 9\noom_kill 41").unwrap();
    let mut reg = t.reg();
    reg.vmstat = t.0.join("vmstat");
    let e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    (t, e)
}

fn current(e: &WorktreeEngine) -> bool {
    e.status().files.first().is_some_and(|f| f.current)
}

fn outcome(e: &WorktreeEngine) -> Outcome {
    e.status().files[0].known.as_ref().unwrap().states[0].outcome
}

/// Another process of the machine can be ended at any time, so a real failure
/// must not wait for a run without one.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_failure_beside_a_kill_counts_only_when_a_second_run_says_so() {
    use Decision::*;
    let first = "const again=fs.readFileSync('../runs','utf8').length>1;";
    for (name, body, ends, last) in [
        (
            "once",
            "if(!again){kill();throw Error('its child was ended')}",
            &[Unstable, Accepted][..],
            Outcome::Pass,
        ),
        (
            "always",
            "kill();throw Error('real')",
            &[Unstable, Accepted],
            Outcome::Fail,
        ),
        (
            "alone",
            "if(!again)kill();throw Error('real')",
            &[Unstable, Accepted],
            Outcome::Fail,
        ),
        ("none", "throw Error('real')", &[Accepted], Outcome::Fail),
        ("pass", "kill()", &[Accepted], Outcome::Pass),
    ] {
        let (_t, mut e) = counted(name, &format!("{first}{body}"));
        let said = fast(&mut e, Instant::now(), current);
        assert_eq!((said.as_slice(), outcome(&e)), (ends, last), "{name}");
        e.shutdown().unwrap();
    }
}

/// The process of the test is ended, and its runner lives.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_process_that_is_ended_runs_again_and_names_the_memory() {
    let (t, mut e) = counted(
        "worker",
        "if(fs.existsSync('../kill')){kill();process.kill(process.pid,'SIGKILL');await new Promise(()=>{})}",
    );
    fs::write(t.0.join("kill"), "").unwrap();
    let start = Instant::now();
    let said = fast(&mut e, start, |e| !why(e).is_empty());
    assert_eq!(said, [Decision::Unstable; 3]);
    let told = "3 runs in a row ended as the system ran out of memory; next run not before ";
    assert!(why(&e).starts_with(told), "{}", why(&e));
    fs::remove_file(t.0.join("kill")).unwrap();
    assert_eq!(fast(&mut e, start, current), [Decision::Accepted]);
    assert_eq!(outcome(&e), Outcome::Pass);
    e.shutdown().unwrap();
}

/// `node --test` calls such a file failed. It is one without a result while the
/// kernel ends processes, and a failure when the file ended itself.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_node_test_file_that_is_ended_runs_again_unless_it_ended_itself() {
    let (t, reg) = node_test("node-killed", "process.kill(process.pid,'SIGKILL');");
    fs::write(t.0.join("kill"), "").unwrap();
    fs::write(t.0.join("full"), "").unwrap();
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let start = Instant::now();
    let said = fast(&mut e, start, |e| !why(e).is_empty());
    assert_eq!(said, [Decision::Unstable; 3]);
    let told = "3 runs in a row ended as the system ran out of memory; next run not before ";
    assert!(why(&e).starts_with(told), "{}", why(&e));

    fs::remove_file(t.0.join("full")).unwrap();
    assert_eq!(fast(&mut e, start, current), [Decision::Accepted]);
    assert_eq!(outcome(&e), Outcome::Fail);
    let known = e.status().files[0].known.clone().unwrap();
    let text = known.states[0].summary.clone().unwrap();
    let text = text.to_string_lossy();
    assert!(text.contains("ended by SIGKILL"), "{text}");
    e.shutdown().unwrap();
}

/// A test that failed keeps its failure, at the second run as before.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_node_test_file_with_a_failed_test_is_failed() {
    let (t, reg) = node_test("node-failed", "throw Error('real');");
    fs::write(t.0.join("kill"), "").unwrap();
    fs::write(t.0.join("full"), "").unwrap();
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let said = fast(&mut e, Instant::now(), current);
    assert_eq!(said, [Decision::Unstable, Decision::Accepted]);
    assert_eq!(outcome(&e), Outcome::Fail);
    e.shutdown().unwrap();
}

/// A file does `end` while `../kill` is there, and the kernel's count rises
/// with it while `../full` is.
fn node_test(name: &str, end: &str) -> (Scratch, Registration) {
    let t = Scratch::new(name);
    let count = "const n=+fs.readFileSync('../vmstat','utf8').split(' ').at(-1);fs.writeFileSync('../vmstat','oom_kill '+(n+1));";
    t.write(
        "a.test.mjs",
        &format!(
            "import test from 'node:test';import fs from 'node:fs';test('works',()=>{{if(fs.existsSync('../full')){{{count}}}if(fs.existsSync('../kill')){{{end}}}}});"
        ),
    );
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    fs::write(t.0.join("vmstat"), "oom_kill 41").unwrap();
    let mut reg = t.reg();
    reg.vmstat = t.0.join("vmstat");
    (t, reg)
}
