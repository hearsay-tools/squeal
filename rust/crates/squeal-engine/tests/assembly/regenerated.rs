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
    for target in ["restore", "module", "generator"] {
        let t = Scratch::new("race");
        let body = format!("const p='./gen/built.mjs';{WRITE}{LOAD}await pause();");
        fixture(&t, "gen/\n", &body);
        let module = "gen/built.mjs";
        let start = if target == "restore" {
            "export default 2"
        } else {
            "export default 1"
        };
        t.write(module, start);
        let edited = if target == "generator" {
            "a.test.mjs"
        } else {
            module
        };
        let file = fs::File::open(t.0.join("repo").join(edited)).unwrap();
        let mtime = file.metadata().unwrap().modified().unwrap();
        fs::write(t.0.join("gate"), "").unwrap();
        let mut e = WorktreeEngine::start(t.reg(), observed(&["a"]), 0).unwrap();
        paused(&t, &mut e);
        match target {
            "restore" => t.write(module, start),
            "module" => t.write(module, "export default 3"),
            _ => spec(&t, edited, &body.replace("default 1", "default 3")),
        }
        file.set_modified(mtime).unwrap();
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
            "const p='./gen/built.mjs';fs.writeFileSync(p,'export default 1 //'+process.hrtime.bigint());{LOAD}await pause();if(n!==1)throw Error('wrong');"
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
                // Let the watcher publish the new bytes before the report.
                if run > 1 {
                    fs::remove_file(t.0.join("entered")).unwrap();
                    fs::write(t.0.join("gate"), "").unwrap();
                    paused(&t, &mut e);
                    let before = e.status().revision;
                    e.reconcile();
                    until(|| {
                        assert!(pump(&mut e, 0).is_none());
                        e.status().revision > before
                    });
                    fs::remove_file(t.0.join("gate")).unwrap();
                }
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
    for (pool, tracked) in [("forks", false), ("vmThreads", true)] {
        let t = Scratch::new(pool);
        let body = format!(
            "const p='./gen/built.mjs';{WRITE}const n=(await import('./gen/built.mjs')).default;if(n!==1)throw Error('wrong');"
        );
        fixture(&t, if tracked { "" } else { "gen/\n" }, &body);
        if tracked {
            // Listing can transform the literal before the run.
            t.write("gen/built.mjs", "export default 1");
            git(&t, &["add", "gen/built.mjs"]);
        }
        t.write(
            "vitest.config.mjs",
            &format!("export default {{test:{{cache:false,pool:'{pool}'}}}};"),
        );
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        saves(&mut e);
        // The literal import is in the graph by now. On a generator
        // edit the new bytes must reach Vite, not the cached transform.
        spec(&t, "a.test.mjs", &body.replace("default 1", "default 2"));
        e.reconcile();
        let first = result(&mut e, 0);
        assert_ne!(first.files[0].decision, Decision::Accepted);
        let next = result(&mut e, 0);
        let file = &next.files[0];
        assert_eq!(file.decision, Decision::Accepted, "{pool}: {file:?}");
        assert_eq!(file.failures.len(), 1);
        e.shutdown().unwrap();
    }
}

// Like a warm store: otherwise a first observation could refuse even a bad proof.
fn observed(names: &[&str]) -> Seed {
    let rows = names.iter().map(|name| object! {
        "testFile"=> object! {"project"=>"", "path"=>format!("{name}.test.mjs")},
        "paths"=>array!["gen/built.mjs",format!("__snapshots__/{name}.test.mjs.snap")],"directories"=>array![]
    }).collect::<Vec<_>>();
    Seed {
        observed: Some(object! {"observed"=>squeal_json::Value::Array(rows)}),
        ..Seed::default()
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_writers_cannot_vouch_for_each_other_even_when_the_last_one_restores_the_first() {
    let t = Scratch::new("collision");
    let body = format!(
        r#"const p='./gen/built.mjs';let first;
        try{{fs.mkdirSync('../first');first=true}}catch{{first=false}}
        while(!first && !fs.existsSync('../loaded'))await new Promise(r=>setTimeout(r,5));
        fs.writeFileSync(p,first?'export default 1':'export default 2');
        {LOAD}
        fs.writeFileSync('../loaded','');{WRITE}"#
    );
    spec(&t, "b.test.mjs", &body);
    fixture(&t, "gen/\n", &body);
    t.write("gen/built.mjs", "export default 1");
    let mut e = WorktreeEngine::start(t.reg(), observed(&["a", "b"]), 0).unwrap();
    let batch = result(&mut e, 0);
    assert_eq!(batch.files.len(), 2);
    for file in batch.files {
        assert_ne!(file.decision, Decision::Accepted, "{file:?}");
    }
    e.shutdown().unwrap();
}
