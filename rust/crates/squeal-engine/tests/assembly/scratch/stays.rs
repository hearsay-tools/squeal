//! 032-1424. A test that never removes the folder that `mkdtemp` made for it.
use super::*;

const NEW: &str = "fs.writeFileSync(d+'/f','1');fs.mkdirSync(d+'/a');read(d+'/f','1');\
if(fs.existsSync(d+'/none'))throw Error('there');";

fn all_runs(body: &str, runs: &[bool]) {
    println!("{body}");
    let t = Scratch::new("stays");
    let mut e = start(&t, "out/\n", &[], &["out/a/old"], body);
    for &saved in runs {
        let decision = result(&mut e, 0).files[0].decision;
        assert_eq!(decision == Decision::Accepted, saved, "{decision:?}");
    }
    assert!(e.status().files[0].current);
    e.reconcile();
    for _ in 0..50 {
        assert!(pump(&mut e, 0).is_none());
        std::thread::sleep(Duration::from_millis(4));
    }
    assert!(e.status().files[0].current);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_left_folder_with_a_random_name_keeps_the_result() {
    for dir in ["out", "out/a"] {
        let make = format!("const d=fs.mkdtempSync('{dir}/t-');{NEW}");
        all_runs(&make, &[true]);
        all_runs(&format!("{make}fs.rmSync(d,{{recursive:true}});"), &[true]);
    }
    all_runs(
        &format!(
            "fs.mkdirSync('out',{{recursive:true}});const d=fs.mkdtempSync('out/t-');{NEW}fs.readdirSync(d);"
        ),
        &[true],
    );
    // Whoever asked before: nobody can have a file by this name.
    for body in [
        "const d=fs.mkdtempSync('out/a/t-');const f=d+'/f';fs.existsSync(f);fs.writeFileSync(f,'1');fs.readFileSync(f);",
        &format!("const d=await fs.promises.mkdtemp('out/t-');{NEW}"),
        // The time of this run is as good.
        &format!("const d='out/t-'+process.pid+'-'+Date.now();fs.mkdirSync(d);{NEW}"),
        &format!("const d='out/a/'+Date.now()+'/b';fs.mkdirSync(d,{{recursive:true}});{NEW}"),
    ] {
        all_runs(body, &[true]);
    }
}

/// The next run finds the folder around it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_folder_around_it_costs_a_second_run() {
    for dir in ["out/new", "out/a/new"] {
        let body = format!(
            "fs.mkdirSync('{dir}',{{recursive:true}});const d=fs.mkdtempSync('{dir}/t-');{NEW}"
        );
        all_runs(&body, &[false, true]);
    }
}

/// What the next run can find is no result, whatever lies beside it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_the_next_run_can_find_says_nothing() {
    for more in [
        "fs.readdirSync('out');",
        // The row leaves out a listing of a folder that the run wrote too.
        "fs.mkdirSync('out',{recursive:true});fs.readdirSync('out');",
        "fs.mkdirSync('out',{recursive:true});fs.readdirSync('out',{recursive:true});",
        "fs.mkdirSync('out',{recursive:true});fs.statSync('out');fs.readdirSync('out');",
        "fs.cpSync('out','copy',{recursive:true});fs.rmSync('copy',{recursive:true});",
        // Nobody knows what another program looked at.
        "execFileSync('/bin/ls',['out']);",
        "if(fs.existsSync('out/m'))throw Error('second');fs.writeFileSync('out/m','');",
        "const n='out/n'+process.pid;fs.mkdirSync(n);fs.writeFileSync(n+'/f','1');read(n+'/f','1');",
    ] {
        println!("{more}");
        let t = Scratch::new("stays-not");
        let body = format!("const d=fs.mkdtempSync('out/t-');{NEW}{more}");
        let mut e = start(&t, "out/\n", &[], &["out/a/old"], &body);
        assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
        e.shutdown().unwrap();
    }
}

/// The next run makes its folder in the one around it, and fails without that.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_left_folder_needs_the_folder_around_it() {
    for (dir, made, gone) in [
        ("out", "", "out"),
        ("out/a/b", "", "out/a"),
        (
            "out/a/b",
            "fs.mkdirSync('out/a',{recursive:true});",
            "out/a/b",
        ),
    ] {
        for more in [NEW, "if(fs.existsSync(d+'/none'))throw Error('there');"] {
            let body = format!("{made}const d=fs.mkdtempSync('{dir}/t-');{more}");
            println!("{gone} {body}");
            let old = format!("{dir}/old");
            let t = Scratch::new("around");
            let mut e = start(&t, "out/\n", &[], &[&old], &body);
            let (mut observed, mut decision) = (None, None);
            until(|| {
                observed = e.learned().cloned().or(observed.take());
                decision = pump(&mut e, 0).map(|batch| batch.files[0].decision);
                decision.is_some()
            });
            assert_eq!(decision, Some(Decision::Accepted));
            // Another worktree takes the result over by its key: only with the folder there.
            let key = e.status().files[0].key.clone();
            for there in [true, false] {
                let t = Scratch::new("around-next");
                let names = if there { &[old.as_str()][..] } else { &[] };
                project(&t, "out/\n", &[], names, &body);
                let seed = Seed {
                    observed: observed.clone(),
                    ..Seed::default()
                };
                let mut next = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
                until(|| next.status().ready || pump(&mut next, 0).is_some());
                assert_eq!(next.status().files[0].key == key, there, "{there}");
                next.shutdown().unwrap();
            }
            fs::remove_dir_all(t.0.join("repo").join(gone)).unwrap();
            e.reconcile();
            let mut at = 0;
            until(|| {
                at += 50;
                pump(&mut e, at).is_some() || !e.status().files[0].current
            });
            e.shutdown().unwrap();
        }
    }
}
