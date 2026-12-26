//! 032-760. Somebody waits for the result of an edited test until it is told:
//! its next run is an edit's run, also when nothing was edited just before it.
use super::failed_runner::{install, mixed};
use super::*;
use squeal_scheduler::Kind;

/// The kind of the next run that starts at this time.
#[track_caller]
fn next(e: &mut WorktreeEngine, now: u64) -> Kind {
    let mut kind = None;
    until(|| {
        assert!(pump(e, now).is_none(), "{:?}", e.status());
        kind = e.active_tiers().next().map(|t| t.kind);
        kind.is_some()
    });
    kind.unwrap()
}

/// With each run it writes into an ignored folder that it lists, so its runs
/// are refused and it rests. Then somebody else writes there too.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edited_test_that_rests_goes_first_when_its_folder_moves() {
    let t = Scratch::new("kept-rest");
    t.write("n.mjs", "export default 1;");
    let body = "await import('./n.mjs');\
if(fs.existsSync('../moving'))fs.writeFileSync('out/'+process.hrtime.bigint(),'1');fs.readdirSync('out');";
    let mut e = scratch::start(&t, "out/\n", &[], &["out/one"], body);
    // The first run can only learn what the test loads.
    if result(&mut e, 0).files[0].decision != Decision::Accepted {
        assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    }
    fs::write(t.0.join("moving"), "").unwrap();
    t.write("n.mjs", "export default 2;");
    e.reconcile();
    let rests = |e: &WorktreeEngine| e.status().files[0].phase == Some(Phase::Unknown);
    for n in 1..=3 {
        assert_eq!(next(&mut e, 0), Kind::Edit, "run {n}");
        assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    }
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.control().ready && rests(&e)
    });
    let revision = e.status().revision;
    t.write("out/another", "");
    e.reconcile();
    assert_eq!(next(&mut e, 40_000), Kind::Edit);
    assert_eq!(e.status().revision, revision, "nobody edited anything");
    e.shutdown().unwrap();
}

/// The runner fails before the edited test has run, or before it was edited.
/// It comes back without an edit, for example since its package is there again.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edited_test_goes_first_when_its_failed_runner_is_back() {
    const TEST: &str = "v.spec.mjs";
    for (known, queued) in [(true, true), (true, false), (false, true)] {
        let what = format!("known {known}, queued {queued}");
        let t = mixed("kept-runner");
        install(&t);
        let config = |note: &str| {
            t.write(
                "vite.config.mjs",
                &format!(
                    "// vitest {note}\nimport fs from 'node:fs';\
if(fs.existsSync('../broken'))throw new Error('not today');\
export default {{test:{{include:['*.spec.mjs']}}}};"
                ),
            );
        };
        config("");
        let start = if known {
            "lookup-then-run-missing"
        } else {
            "lookup-only"
        };
        let settings = fs::read_to_string(t.0.join("repo/squeal.config.json")).unwrap();
        t.write(
            "squeal.config.json",
            &settings.replace("lookup-then-run-missing", start),
        );
        // The clock runs: a folder that moves during a look is looked at again
        // a little later, which never comes on a clock that stands (032-777).
        let start = Instant::now();
        let now = || start.elapsed().as_millis() as u64;
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        until(|| {
            pump(&mut e, now());
            let files = e.status().files;
            files.len() == 2 && !e.control().running && files.iter().all(|f| f.current == known)
        });

        // Nothing starts: the machine is busy.
        let busy = |e: &mut WorktreeEngine| {
            e.step_with(now(), 1_000, |_| None, |_| {}).unwrap();
            if let Some((token, _)) = e.pending() {
                e.ack(token).unwrap();
            }
        };
        let edit = || {
            t.write(
                TEST,
                "import {it} from 'vitest'; it('v',()=>{let edited;});",
            )
        };
        let phase = |e: &WorktreeEngine| {
            let files = e.status().files;
            files.iter().find(|f| f.file.path == TEST).map(|f| f.phase)
        };
        if queued {
            edit();
            e.reconcile();
            until(|| {
                busy(&mut e);
                phase(&e) == Some(Some(Phase::Queued)) && e.control().ready
            });
        }
        fs::write(t.0.join("broken"), "").unwrap();
        config("again");
        e.reconcile();
        until(|| {
            busy(&mut e);
            phase(&e).is_none() && e.control().ready && e.failed_runners().len() == 1
        });
        if !queued {
            edit();
            e.reconcile();
            let before = e.status().revision;
            until(|| {
                busy(&mut e);
                e.control().ready && e.status().revision > before
            });
        }
        let revision = e.status().revision;
        fs::remove_file(t.0.join("broken")).unwrap();
        e.retry_failed();
        until(|| {
            busy(&mut e);
            phase(&e).is_some() && e.control().ready
        });
        assert_eq!(e.status().revision, revision, "{what}: no new edit");
        assert_eq!(phase(&e), Some(Some(Phase::Queued)), "{what}");
        let mut kinds = vec![];
        until(|| {
            pump(&mut e, now());
            for tier in e.active_tiers() {
                if !kinds.contains(&tier.kind) {
                    kinds.push(tier.kind);
                }
            }
            let file = e.status().files.into_iter().find(|f| f.file.path == TEST);
            file.unwrap().current
        });
        assert_eq!(kinds, [Kind::Edit], "{what}");
        e.shutdown().unwrap();
    }
}
