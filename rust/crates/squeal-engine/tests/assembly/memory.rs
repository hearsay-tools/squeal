//! 032-891. What a run is when the memory of the machine runs out.
use super::*;

/// The test process and its host tell their value.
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
