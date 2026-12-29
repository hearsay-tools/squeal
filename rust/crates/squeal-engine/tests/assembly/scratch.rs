//! 032-526. A run's own scratch files inside the repository keep its result.
//! What another process may have written, or a file that stood there before
//! the run, does not become scratch because the run touched it too.
use super::*;
use std::path::Path;

/// A Vitest file with `body` in it. `pause()` waits while `../gate` exists.
/// `tracked` files and then `names` stand there before the engine starts.
pub(super) fn start(
    t: &Scratch,
    ignore: &str,
    tracked: &[&str],
    names: &[&str],
    body: &str,
) -> WorktreeEngine {
    project(t, ignore, tracked, names, body);
    WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
}

/// The same without an engine.
pub(super) fn project(t: &Scratch, ignore: &str, tracked: &[&str], names: &[&str], body: &str) {
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    t.write(".gitignore", &format!("node_modules/\n{ignore}"));
    fs::create_dir(t.0.join("repo/node_modules")).unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        t.0.join("repo/node_modules/vitest"),
    )
    .unwrap();
    t.write("package.json", r#"{"type":"module"}"#);
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['*.test.mjs']}};",
    );
    spec(t, "a.test.mjs", body);
    for name in tracked {
        put(t, name);
    }
    git(t, &["add", "-A"]);
    for name in names {
        put(t, name);
    }
}

pub(super) fn spec(t: &Scratch, name: &str, body: &str) {
    // Of Jest if it is CommonJS.
    let head = if name.ends_with(".cjs") {
        "const fs=require('fs');"
    } else {
        "import {it} from 'vitest';import fs from 'node:fs';import {execFileSync} from 'node:child_process';"
    };
    t.write(
        name,
        &format!(
            r#"{head}
const pause=async()=>{{fs.writeFileSync('../entered','');while(fs.existsSync('../gate'))await new Promise(r=>setTimeout(r,10))}};
const read=(p,want)=>{{const got=fs.readFileSync(p,'utf8');if(got!==want)throw Error(p+' is '+got)}};
it('works',async()=>{{{body}}},30000);"#
        ),
    );
}

fn put(t: &Scratch, name: &str) {
    fs::create_dir_all(t.0.join("repo").join(name).parent().unwrap()).unwrap();
    t.write(name, "old");
}

pub(super) fn git(t: &Scratch, args: &[&str]) {
    let out = Command::new("/usr/bin/git")
        .current_dir(t.0.join("repo"))
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?} {out:?}");
}

/// Saved after at most one rerun.
pub(super) fn saves(e: &mut WorktreeEngine) {
    let mut seen = vec![result(e, 0).files[0].decision];
    if seen[0] != Decision::Accepted {
        seen.push(result(e, 0).files[0].decision);
    }
    assert_eq!(seen.last(), Some(&Decision::Accepted), "{seen:?}");
    let file = &e.status().files[0];
    assert!(file.current);
    assert_eq!(
        file.known.as_ref().unwrap().states[0].outcome,
        Outcome::Pass
    );
}

/// Never saved, and named with the reason by the very run after which the next
/// one waits: the third in a row.
pub(super) fn gives_up(e: &mut WorktreeEngine, reason: &str) {
    let mut keys = vec![];
    loop {
        let batch = result(e, 0);
        assert_ne!(batch.files[0].decision, Decision::Accepted);
        keys.push(batch.files[0].key.clone());
        let file = &e.status().files[0];
        assert!(!file.current);
        let done = file.phase == Some(Phase::Unknown);
        assert_eq!(file.known.is_some(), done, "{keys:?}");
        if done {
            break;
        }
        assert!(keys.len() < 3, "{keys:?}");
    }
    let state = &e.status().files[0].known.as_ref().unwrap().states[0].clone();
    assert_eq!(state.outcome, Outcome::Unknown);
    let summary = state.summary.as_ref().unwrap().to_string_lossy();
    assert!(summary.starts_with(reason), "{summary}");
}

/// Run until `../entered` exists: the test is in `pause()`.
pub(super) fn paused(t: &Scratch, e: &mut WorktreeEngine) {
    until(|| {
        assert!(pump(e, 0).is_none());
        t.0.join("entered").exists()
    });
}

fn learned(e: &WorktreeEngine, path: &str) -> bool {
    e.learned().is_some_and(|v| {
        let paths = v["observed"][0]["paths"].as_array().unwrap();
        paths.iter().any(|p| p.as_str() == Some(path))
    })
}

/// As `result`, with whether the run taught the key `path`.
fn teaches(e: &mut WorktreeEngine, path: &str) -> (Decision, bool) {
    let mut taught = false;
    let mut decision = None;
    until(|| {
        taught |= learned(e, path);
        decision = pump(e, 0).map(|b| b.files[0].decision);
        decision.is_some()
    });
    (decision.unwrap(), taught)
}

const MAKE: &str = "const d=fs.mkdtempSync('DIRs-');fs.writeFileSync(d+'/f','1');read(d+'/f','1');\
fs.readdirSync(d);fs.rmSync(d,{recursive:true});";
/// The runner sees no write of a child, so it reports the reads of `f` and `c`.
const CHILD: &str = r#"const d=fs.mkdtempSync('DIRs-');
execFileSync('/bin/sh',['-c','printf 1 >"$1/f";/bin/mkdir "$1/c"','sh',d]);read(d+'/f','1');
fs.readdirSync(d+'/c',{recursive:true});fs.rmSync(d,{recursive:true});"#;

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ignored_scratch_directory_is_saved_and_names_no_input() {
    for (body, ignore, dir, names) in [
        (MAKE, "s-*/\n", "", &[][..]),
        (CHILD, "s-*/\n", "", &[]),
        // The ignored parent stood before the run, with a file of its own.
        (MAKE, ".tmp/\n", ".tmp/", &[".tmp/old"]),
        (CHILD, ".tmp/\n", ".tmp/", &[".tmp/old"]),
    ] {
        let t = Scratch::new("ignored");
        let body = body.replace("DIR", dir);
        let mut e = start(&t, ignore, &[], names, &body);
        saves(&mut e);
        // Another run, another name. Neither is in the key.
        let key = e.status().files[0].key.clone();
        spec(&t, "a.test.mjs", &format!("{body}/*edited*/"));
        e.reconcile();
        saves(&mut e);
        assert_ne!(e.status().files[0].key, key);
        spec(&t, "a.test.mjs", &body);
        e.reconcile();
        saves(&mut e);
        assert_eq!(e.status().files[0].key, key);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_unignored_module_seen_as_two_revisions_is_saved() {
    for name in ["src/.tmp-'+process.pid+'", "src/.tmp-fixed"] {
        let t = Scratch::new("module");
        fs::write(t.0.join("gate"), "").unwrap();
        let body = format!(
            "const d='{name}';fs.mkdirSync(d);fs.writeFileSync(d+'/part.mjs','1');
await pause();read(d+'/part.mjs','1');fs.rmSync(d,{{recursive:true}});fs.writeFileSync('../gone','');
while(!fs.existsSync('../end'))await new Promise(r=>setTimeout(r,10));"
        );
        let mut e = start(&t, "", &["src/main.mjs"], &[], &body);
        paused(&t, &mut e);
        let before = e.status().revision;
        e.reconcile();
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            e.status().revision == before + 1
        });
        fs::remove_file(t.0.join("gate")).unwrap();
        until(|| t.0.join("gone").exists());
        e.reconcile();
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            e.status().revision == before + 2
        });
        fs::write(t.0.join("end"), "").unwrap();
        saves(&mut e);
        e.shutdown().unwrap();
    }
}

/// The brief's third case. The directory's own stamp moved, and nothing says
/// who moved it, so 032-523's refusal of a moved listing stands.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_temporary_file_in_a_listed_directory_stays_refused_and_is_named() {
    let t = Scratch::new("listed");
    let body = "fs.readdirSync('data');fs.writeFileSync('data/t','1');read('data/t','1');fs.rmSync('data/t');";
    let mut e = start(&t, "", &["data/one"], &[], body);
    gives_up(&mut e, "inputs changed during 3 runs in a row");
    e.shutdown().unwrap();
    // Without the listing the same file is scratch.
    let t = Scratch::new("unlisted");
    let mut e = start(&t, "", &["data/one"], &[], body.split_once(';').unwrap().1);
    saves(&mut e);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_stood_before_the_run_is_no_scratch() {
    let rewrite = |p: &str| format!("read('{p}','old');fs.writeFileSync('{p}','old');");
    let remove =
        |p: &str| format!("read('{p}','old');fs.rmSync('{p}');fs.writeFileSync('{p}','old');");
    for (ignore, tracked, names, path, body) in [
        (
            "",
            &["data/one"][..],
            &[][..],
            "data/one",
            rewrite("data/one"),
        ),
        ("", &[], &["data/new"], "data/new", remove("data/new")),
        ("*.log\n", &[], &["x.log"], "x.log", rewrite("x.log")),
        // Only the ignored directory was ever listed, not the file.
        (
            ".tmp/\n",
            &[],
            &[".tmp/old"],
            ".tmp/old",
            remove(".tmp/old"),
        ),
    ] {
        let t = Scratch::new("stood");
        let mut e = start(&t, ignore, tracked, names, &body);
        gives_up(
            &mut e,
            &format!("inputs changed during 3 runs in a row ({path}"),
        );
        e.shutdown().unwrap();
    }
}

/// Repair 1. Git names none of these, so its silence proved them absent. The
/// run removes each, so a saved PASS would fail when run by hand.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_git_does_not_name_is_no_scratch_when_it_stood_before_the_run() {
    type Make = fn(&Path);
    let dir: Make = |p| fs::create_dir_all(p).unwrap();
    let fifo: Make = |p| {
        let out = Command::new("/usr/bin/mkfifo").arg(p).status().unwrap();
        assert!(out.success());
    };
    // Through its directory's descriptor: a socket path has about 100 bytes.
    let socket: Make = |p| {
        let dir = fs::File::open(p.parent().unwrap()).unwrap();
        let fd = std::os::fd::AsRawFd::as_raw_fd(&dir);
        let near = Path::new("/proc/self/fd").join(fd.to_string());
        let name = p.file_name().unwrap();
        if near.exists() {
            drop(std::os::unix::net::UnixListener::bind(near.join(name)).unwrap());
        } else {
            // No such way on macOS: make it at a short path and move it.
            let short = PathBuf::from(format!("/tmp/squeal-{}.sock", std::process::id()));
            drop(std::os::unix::net::UnixListener::bind(&short).unwrap());
            fs::rename(short, p).unwrap();
        }
    };
    let nested: Make = |p| fs::create_dir_all(p.join("a/b")).unwrap();
    let mut saved = vec![];
    for (ignore, name, make) in [
        ("", "empty", dir),
        ("", "src/deep/empty", dir),
        ("", "holds-empty", nested),
        ("", "pipe", fifo),
        ("", "src/pipe", fifo),
        ("", "socket", socket),
        ("*.x\n", "empty.x", dir),
        ("*.x\n", "pipe.x", fifo),
    ] {
        let t = Scratch::new("silent");
        fs::create_dir_all(t.0.join("repo/src")).unwrap();
        fs::create_dir_all(t.0.join("repo").join(name).parent().unwrap()).unwrap();
        make(&t.0.join("repo").join(name));
        let body = format!(
            "if(!fs.existsSync('{name}'))throw Error('gone');fs.rmSync('{name}',{{recursive:true}});"
        );
        let mut e = start(&t, ignore, &["src/main.mjs"], &[], &body);
        if result(&mut e, 0).files[0].decision == Decision::Accepted {
            saved.push(name);
        }
        e.shutdown().unwrap();
    }
    assert!(saved.is_empty(), "{saved:?}");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_made_after_the_last_pass_and_before_launch_is_no_scratch() {
    for (ignore, name) in [("", "late"), ("late/\n", "late/f"), (".tmp/\n", ".tmp/f")] {
        let t = Scratch::new("late");
        // Gone after the run, as scratch would be.
        let body = format!("if(fs.existsSync('{name}'))fs.rmSync('{name}');");
        let mut e = start(&t, ignore, &[], &[".tmp/old"], &body);
        e.hold_until(Some(u64::MAX));
        until(|| {
            pump(&mut e, 0);
            e.status().ready
        });
        put(&t, name);
        e.hold_until(None);
        let (decision, taught) = teaches(&mut e, name);
        assert_ne!(decision, Decision::Accepted, "{name}");
        assert!(!taught, "a rewritten path is learned under its own field");
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_another_process_writes_during_the_run_stays_an_input() {
    // An input changed and changed back, beside scratch of the run's own.
    let t = Scratch::new("reverted");
    fs::write(t.0.join("gate"), "").unwrap();
    let make = MAKE.replace("DIR", "");
    let body = format!("await pause();read('data/one','old');{make}");
    let seen = "const seen=fs.existsSync('data/one');";
    let mut e = start(&t, "", &["data/one"], &[], &format!("{seen}{body}"));
    paused(&t, &mut e);
    t.write("data/one", "new");
    t.write("data/one", "old");
    fs::remove_file(t.0.join("gate")).unwrap();
    assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    saves(&mut e);
    // Again, now that the key holds the input.
    fs::remove_file(t.0.join("entered")).unwrap();
    fs::write(t.0.join("gate"), "").unwrap();
    spec(&t, "a.test.mjs", &format!("{seen}{body}/*edited*/"));
    e.reconcile();
    paused(&t, &mut e);
    t.write("data/one", "new");
    t.write("data/one", "old");
    fs::remove_file(t.0.join("gate")).unwrap();
    assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    saves(&mut e);
    e.shutdown().unwrap();

    // A new file the run only read, even one that is gone again.
    for (ignore, name) in [("", "new"), ("*.log\n", "new.log")] {
        let t = Scratch::new("foreign");
        fs::write(t.0.join("gate"), "").unwrap();
        let body = format!("await pause();if(fs.existsSync('{name}'))read('{name}','old');{make}");
        let mut e = start(&t, ignore, &[], &[], &body);
        paused(&t, &mut e);
        put(&t, name);
        fs::remove_file(t.0.join("gate")).unwrap();
        let (decision, taught) = teaches(&mut e, name);
        assert_ne!(decision, Decision::Accepted, "{name}");
        assert!(taught, "{name}");
        saves(&mut e);
        // From now on it keys the result.
        t.write(name, "gone");
        e.reconcile();
        until(|| {
            pump(&mut e, 0);
            !e.status().files[0].current
        });
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ignored_file_from_before_the_run_still_keys_it() {
    // The second run writes its directory too, which alone would be rule A.
    for made in ["", "fs.mkdirSync('.tmp',{recursive:true});"] {
        let t = Scratch::new("config");
        let body = format!("{made}fs.readFileSync('.tmp/config');");
        let mut e = start(&t, ".tmp/\n", &[], &[".tmp/config"], &body);
        saves(&mut e);
        let key = e.status().files[0].key.clone();
        t.write(".tmp/config", "changed");
        e.reconcile();
        until(|| {
            pump(&mut e, 0);
            let file = &e.status().files[0];
            file.key != key && !file.current
        });
        e.shutdown().unwrap();
    }
}

/// The daemon commits its claim between preparing a run and sending it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_made_between_preparing_a_run_and_sending_it_is_no_scratch() {
    for (stands, decision) in [(true, Decision::Unstable), (false, Decision::Accepted)] {
        let t = Scratch::new("claimed");
        let body = "if(fs.existsSync('late'))fs.rmdirSync('late');\
else{fs.mkdirSync('late');fs.rmdirSync('late')}";
        let mut e = start(&t, "", &[], &[], body);
        e.require_claims();
        let mut claim = None;
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            claim = e.pending_claim();
            claim.is_some()
        });
        if stands {
            fs::create_dir(t.0.join("repo/late")).unwrap();
        }
        e.send_prepared(claim.unwrap().0, true).unwrap();
        assert_eq!(result(&mut e, 0).files[0].decision, decision);
        e.shutdown().unwrap();
    }
}

/// Unlike the stable. The next run finds what this one left, so its result
/// says nothing about the next one.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_leaves_its_scratch_behind_is_not_saved() {
    let t = Scratch::new("marker");
    let body = "if(fs.existsSync('marker'))throw Error('found');fs.writeFileSync('marker','1');";
    let mut e = start(&t, "", &[], &[], body);
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Unstable);
    // As by hand: the second run fails.
    until(|| {
        pump(&mut e, 0);
        e.status().files[0].current
    });
    let known = e.status().files[0].known.clone().unwrap();
    assert_eq!(known.states[0].outcome, Outcome::Fail);
    e.shutdown().unwrap();

    // A new name each time, so no later run ever finds it.
    let t = Scratch::new("litter");
    let body = "const d=fs.mkdtempSync('s-');fs.writeFileSync(d+'/f','1');read(d+'/f','1');";
    let mut e = start(&t, "s-*/\n", &[], &[], body);
    gives_up(
        &mut e,
        "3 runs in a row left files behind that they had made (s-",
    );
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_directory_left_behind_without_its_file_is_not_saved() {
    let work = "fs.writeFileSync('tmp/f','1');read('tmp/f','1');fs.rmSync('tmp/f');";
    for ignore in ["", "tmp/\n"] {
        for (make, outcome) in [
            ("fs.mkdirSync('tmp',{recursive:true});", Outcome::Pass),
            // The second run cannot make it again.
            ("fs.mkdirSync('tmp');", Outcome::Fail),
        ] {
            let t = Scratch::new("directory");
            let mut e = start(&t, ignore, &[], &[], &format!("{make}{work}"));
            assert_eq!(result(&mut e, 0).files[0].decision, Decision::Unstable);
            assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
            let known = e.status().files[0].known.clone().unwrap();
            assert_eq!(known.states[0].outcome, outcome);
            e.shutdown().unwrap();
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_scratch_file_left_behind_is_an_input_of_the_test_that_reads_it() {
    let t = Scratch::new("left");
    let body = "fs.writeFileSync('left','1');read('left','1');";
    let mut e = start(&t, "left\n", &[], &[], body);
    // The first run made it. To every later one it is a file that stood there.
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Unstable);
    until(|| {
        pump(&mut e, 0);
        e.status().files[0].phase == Some(Phase::Unknown)
    });
    let state = e.status().files[0].known.clone().unwrap().states[0].clone();
    let summary = state.summary.unwrap();
    let summary = summary.to_string_lossy();
    assert!(summary.starts_with("inputs changed during 3 runs in a row (left); next run"));
    spec(
        &t,
        "b.test.mjs",
        "if(fs.existsSync('left'))fs.readFileSync('left');",
    );
    e.reconcile();
    let reader = |e: &WorktreeEngine| {
        let files = e.status().files;
        files
            .iter()
            .any(|f| f.current && f.file.path == "b.test.mjs")
    };
    until(|| {
        pump(&mut e, 0);
        reader(&e)
    });
    t.write("left", "2");
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        !reader(&e)
    });
    e.shutdown().unwrap();
}

/// One tier, two workers, one new name: either may have read the other's file.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_two_files_of_one_run_write_is_neither_ones_own() {
    let t = Scratch::new("shared");
    let body = "fs.writeFileSync('shared','1');read('shared','1');";
    spec(&t, "b.test.mjs", body);
    let mut e = start(&t, "", &[], &[], body);
    let batch = result(&mut e, 0);
    assert_eq!(batch.files.len(), 2);
    for file in &batch.files {
        assert_ne!(file.decision, Decision::Accepted, "{:?}", file.file);
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn reads_its_own_bytes_in_a_new_child_of_an_ignored_subfolder() {
    let t = Scratch::new("nested");
    let body = "fs.mkdirSync('.tmp/nested',{recursive:true});\
                const d=fs.mkdtempSync('.tmp/nested/s-');\
                fs.writeFileSync(d+'/f','1');read(d+'/f','1');\
                fs.rmSync(d,{recursive:true});";
    let mut e = start(&t, ".tmp/\n", &[], &[".tmp/nested/old"], body);
    saves(&mut e);
    e.shutdown().unwrap();
}
