//! 032-1196. A computed import is still an input when the test rebuilds it.
use super::scratch::{git, paused, project, saves, spec};
use super::*;

const WRITE: &str = "fs.writeFileSync(p,'export default 1');";
const LOAD: &str = "const n=(await import(/* @vite-ignore */ p)).default;";

fn fixture(t: &Scratch, ignore: &str, body: &str) {
    project(t, ignore, &[], &[], body);
    fs::create_dir(t.0.join("repo/gen")).unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_unchanged_module_saves_and_an_assertion_edit_reports_the_failure() {
    for (pool, ignore, write) in [
        ("forks", "gen/\n", WRITE),
        ("vmThreads", "", WRITE),
        (
            "threads",
            "",
            "fs.writeFileSync('tmp','export default 1');fs.renameSync('tmp',p);",
        ),
        (
            "vmForks",
            "gen/\n",
            "fs.rmSync(p,{force:true});fs.writeFileSync(p,'export default 1');",
        ),
    ] {
        let t = Scratch::new(pool);
        let body = format!("const p='./gen/built.mjs';{write}{LOAD}if(n!==1)throw Error('wrong');");
        fixture(&t, ignore, &body);
        t.write(
            "vitest.config.mjs",
            &format!("export default {{test:{{cache:false,pool:'{pool}'}}}};"),
        );
        if pool == "threads" {
            t.write("gen/built.mjs", "export default 1");
            git(&t, &["add", "gen/built.mjs"]);
        }
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        saves(&mut e);
        spec(&t, "a.test.mjs", &body.replace("n!==1", "n!==2"));
        e.reconcile();
        let batch = result(&mut e, 0);
        let file = &batch.files[0];
        assert_eq!(file.decision, Decision::Accepted, "{pool}: {file:?}");
        assert_eq!(file.failures.len(), 1);
        assert_eq!(file.transitions.len(), 1);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_later_edit_or_a_different_load_restored_before_settlement_is_not_proof() {
    for restore in [true, false] {
        let t = Scratch::new("race");
        let body = format!("const p='./gen/built.mjs';{WRITE}{LOAD}await pause();");
        fixture(&t, "gen/\n", &body);
        t.write("gen/built.mjs", "export default 2");
        fs::write(t.0.join("gate"), "").unwrap();
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        paused(&t, &mut e);
        t.write(
            "gen/built.mjs",
            if restore {
                "export default 2"
            } else {
                "export default 3"
            },
        );
        fs::remove_file(t.0.join("gate")).unwrap();
        assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_fresh_timestamp_every_run_reports_without_a_current_result() {
    for pool in ["forks", "vmThreads"] {
        let t = Scratch::new(pool);
        let body = format!(
            "const p='./gen/built.mjs';fs.writeFileSync(p,'export default 1 //'+process.hrtime.bigint());{LOAD}if(n!==1)throw Error('wrong');"
        );
        fixture(&t, "gen/\n", &body);
        t.write(
            "vitest.config.mjs",
            &format!("export default {{test:{{cache:false,pool:'{pool}'}}}};"),
        );
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        for (i, want) in [1, 2, 1].into_iter().enumerate() {
            if i > 0 {
                spec(
                    &t,
                    "a.test.mjs",
                    &body.replace("n!==1", &format!("n!=={want}")),
                );
                e.reconcile();
            }
            for run in 1..=4 {
                let batch = result(&mut e, 0);
                let file = &batch.files[0];
                assert_ne!(file.decision, Decision::Accepted);
                if e.status().files[0].phase == Some(Phase::Unknown) {
                    assert_eq!(file.decision, Decision::Seen, "{pool}: {file:?}");
                    assert_eq!(file.transitions.len(), usize::from(i > 0));
                    assert_eq!(file.failures.len(), usize::from(i == 1));
                    break;
                }
                assert!(run < 4, "{pool} did not rest");
            }
        }
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn named_dynamic_import() {
    for pool in ["forks", "vmThreads"] {
        let t = Scratch::new(pool);
        let body = format!(
            "const p='./gen/built.mjs';{WRITE}const n=(await import('./gen/built.mjs')).default;if(n!==1)throw Error('wrong');"
        );
        fixture(&t, "gen/\n", &body);
        t.write(
            "vitest.config.mjs",
            &format!("export default {{test:{{cache:false,pool:'{pool}'}}}};"),
        );
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        saves(&mut e);
        e.shutdown().unwrap();
    }
}
