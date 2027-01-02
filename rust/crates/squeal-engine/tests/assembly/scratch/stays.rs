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
    // Whoever wrote there or asked before: nobody can have another file by this name.
    for (before, after) in [
        (
            "",
            "execFileSync('/bin/sh',['-c','printf other > \"$1\"','sh',f]);",
        ),
        ("fs.existsSync(f);", ""),
    ] {
        let body = format!(
            "const d=fs.mkdtempSync('out/a/t-');const f=d+'/f';{before}fs.writeFileSync(f,'1');{after}fs.readFileSync(f);"
        );
        all_runs(&body, &[true]);
    }
    all_runs(
        "const d=await fs.promises.mkdtemp('out/t-');execFileSync('touch',[d+'/c']);read(d+'/c','');",
        &[true],
    );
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
        "if(fs.existsSync('out/m'))throw Error('second');fs.writeFileSync('out/m','');",
        "const n='out/n'+process.pid+Date.now();fs.mkdirSync(n);fs.writeFileSync(n+'/f','1');read(n+'/f','1');",
    ] {
        println!("{more}");
        let t = Scratch::new("stays-not");
        let body = format!("const d=fs.mkdtempSync('out/t-');{NEW}{more}");
        let mut e = start(&t, "out/\n", &[], &["out/a/old"], &body);
        assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
        e.shutdown().unwrap();
    }
}
