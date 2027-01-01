//! 032-1324. A folder below an ignored one, where the names at launch do not
//! go. The run wrote in it and only asked whether it is there.
use super::*;

const OWN: &str = "fs.writeFileSync('out/a/shot-'+Date.now(),'x');";
const MAKE: &str = "fs.mkdirSync('out/a',{recursive:true});";
const LOOK: &str = "if(!fs.existsSync('out/a'))throw Error('no folder');";

fn engine(t: &Scratch, old: &str, body: &str) -> WorktreeEngine {
    start(t, "out/\n", &[], &[old], body)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_stood_keeps_the_result_until_it_goes() {
    for body in [
        [MAKE, LOOK, OWN].concat(),
        [LOOK, MAKE, OWN].concat(),
        ["fs.statSync('out/a');", OWN].concat(),
        [
            MAKE,
            LOOK,
            "execFileSync('/bin/sh',['-c','printf 1 > out/a/$$']);",
        ]
        .concat(),
    ] {
        let t = Scratch::new("stood");
        let mut e = engine(&t, "out/a/old", &body);
        saves(&mut e);
        fs::remove_dir_all(t.0.join("repo/out/a")).unwrap();
        e.reconcile();
        let mut at = 0;
        until(|| {
            at += 50;
            pump(&mut e, at).is_some() || !e.status().files[0].current
        });
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_came_during_the_run_does_not() {
    let t = Scratch::new("came");
    let body = ["fs.existsSync('out/a');await pause();", MAKE, OWN].concat();
    fs::write(t.0.join("gate"), "").unwrap();
    let mut e = engine(&t, "out/b/old", &body);
    paused(&t, &mut e);
    fs::create_dir(t.0.join("repo/out/a")).unwrap();
    fs::remove_file(t.0.join("gate")).unwrap();
    assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    // It is there from now on.
    saves(&mut e);
    e.shutdown().unwrap();
}
