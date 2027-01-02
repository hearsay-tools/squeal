//! 032-784. What a test asked the disk and what says nothing new about it: a
//! folder that stood there before and still does, and a name that nothing had
//! from the start of the run to its end. Each of them refused every run, so the
//! test never got a result.
use super::scratch::{gives_up, paused, saves, start};
use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_stands_before_and_after_the_run_is_no_change() {
    let body = "if(!fs.existsSync('DIR'))throw Error('no folder');fs.mkdirSync('DIR',{recursive:true});\
const d=fs.mkdtempSync('DIR/x-');fs.writeFileSync(d+'/f','1');read(d+'/f','1');fs.rmSync(d,{recursive:true});";
    for (ignore, dir, names) in [
        (".tmp/\n", ".tmp", &[".tmp/old"][..]),
        ("", "data", &["data/old"]),
    ] {
        let t = Scratch::new("harmless-folder");
        let mut e = start(&t, ignore, &[], names, &body.replace("DIR", dir));
        saves(&mut e);
        e.shutdown().unwrap();
    }
}

/// The run finds another worktree than the next one will.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_the_run_makes_removes_or_lists_stays_a_change() {
    // It stays, and a program can have looked for the last one (`scratch/stays.rs`).
    let t = Scratch::new("harmless-made");
    let body = "const d=fs.mkdtempSync('made-');if(!fs.existsSync(d))throw Error('no folder');\
execFileSync('/bin/ls',['.']);";
    let mut e = start(&t, "made-*/\n", &[], &[], body);
    gives_up(
        &mut e,
        "3 runs in a row left files behind that they had made",
    );
    e.shutdown().unwrap();
    // With one name for all runs, only the first run made it.
    let t = Scratch::new("harmless-once");
    let body =
        "fs.mkdirSync('made',{recursive:true});if(!fs.existsSync('made'))throw Error('no folder');";
    let mut e = start(&t, "made/\n", &[], &[], body);
    assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    saves(&mut e);
    e.shutdown().unwrap();
    // It stood there, and is gone.
    let t = Scratch::new("harmless-gone");
    let body = "if(fs.existsSync('old'))fs.rmSync('old',{recursive:true});";
    let mut e = start(&t, "old/\n", &[], &["old/f"], body);
    assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
    // It stood there, and the report does not say that its names are inputs.
    let t = Scratch::new("harmless-names");
    let body = "fs.mkdirSync('data',{recursive:true});if(!fs.existsSync('data')||fs.readdirSync('data').length>1)throw Error('more');";
    let mut e = start(&t, "", &["data/one"], &[], body);
    for _ in 0..3 {
        assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    }
    e.shutdown().unwrap();
    // Its names came and went.
    let t = Scratch::new("harmless-listed");
    let body = "fs.existsSync('data');fs.readdirSync('data');fs.rmSync(fs.mkdtempSync('data/x-'),{recursive:true});";
    let mut e = start(&t, "", &["data/one"], &[], body);
    gives_up(&mut e, "inputs changed during 3 runs in a row");
    e.shutdown().unwrap();
}

/// As a test that hands `--dir=/tmp/x` to something that takes it for a path.
const ASKS: &str = "const p='no-'+process.hrtime.bigint()+'/x/profile';fs.writeFileSync('../asked',p);\
if(fs.existsSync(p))throw Error('there');await pause();";

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_name_that_nothing_ever_had_is_no_change_and_becomes_an_input() {
    let t = Scratch::new("harmless-name");
    let mut e = start(&t, "", &["src/main.mjs"], &[], ASKS);
    saves(&mut e);
    // The accepted run asked for this one. When it is there, it runs again.
    let asked = fs::read_to_string(t.0.join("asked")).unwrap();
    let key = e.status().files[0].key.clone();
    let path = t.0.join("repo").join(asked);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "").unwrap();
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        e.status().files[0].key != key
    });
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_name_is_a_change_when_something_moved_beside_it() {
    let t = Scratch::new("harmless-beside");
    let mut e = start(&t, "", &["src/main.mjs"], &[], ASKS);
    fs::write(t.0.join("gate"), "").unwrap();
    paused(&t, &mut e);
    // Another process has it for a moment. Only the folder above can tell.
    let asked = fs::read_to_string(t.0.join("asked")).unwrap();
    let top = t.0.join("repo").join(asked.split('/').next().unwrap());
    fs::create_dir(&top).unwrap();
    fs::remove_dir(&top).unwrap();
    fs::remove_file(t.0.join("gate")).unwrap();
    assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}
