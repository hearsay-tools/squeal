//! 032-784, 032-787. What a test found missing, or asked of a `.git`, can come
//! or change later. Then the old result says nothing about the next run.
use super::scratch::{project, saves, start};
use super::*;

/// The clock runs: what the watch heard is looked at once it is quiet.
fn next(e: &mut WorktreeEngine, start: Instant) -> ResultBatch {
    let mut batch = None;
    until(|| {
        batch = pump(e, start.elapsed().as_millis() as u64);
        batch.is_some()
    });
    batch.unwrap()
}

/// `appear` ends the old result, and the test runs again. When `leave` has
/// undone it, the old one is back. `told`: by the watch alone, without waiting
/// for the next full look. Not so, the test has listed the name: a run that
/// found it there has taught the listing, so the test runs once more instead.
pub(super) fn follows(
    e: &mut WorktreeEngine,
    told: bool,
    appear: impl FnOnce(),
    leave: impl FnOnce(),
) {
    follows_to(e, told, true, appear, leave);
}
/// Not `back`: the keys stay other ones, so it runs once more and passes.
pub(super) fn follows_to(
    e: &mut WorktreeEngine,
    told: bool,
    back: bool,
    appear: impl FnOnce(),
    leave: impl FnOnce(),
) {
    let start = Instant::now();
    let key = e.status().files[0].key.clone();
    appear();
    if !told {
        e.reconcile();
    }
    while next(e, start).files[0].decision != Decision::Accepted {}
    let file = &e.status().files[0];
    assert_ne!(file.key, key);
    let states = &file.known.as_ref().unwrap().states;
    assert_eq!(states[0].outcome, Outcome::Fail);
    leave();
    if !told {
        e.reconcile();
    }
    until(|| {
        pump(e, start.elapsed().as_millis() as u64);
        let file = &e.status().files[0];
        let known = file.known.as_ref();
        let passed = known.is_some_and(|k| k.states[0].outcome == Outcome::Pass);
        let same = file.key == key;
        let expected = if back { same || !told } else { !same };
        file.current && expected && passed
    });
}

/// The reviewer's two cases first: with a look at the folder and without.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_a_run_missed_in_a_folder_it_made_is_an_input() {
    let find = "if(fs.existsSync('tmp/bad'))throw Error('found');";
    let make = "fs.mkdirSync('tmp',{recursive:true});";
    for (names, body) in [
        (
            &["tmp/old"][..],
            format!("{make}if(!fs.existsSync('tmp'))throw Error('none');{find}"),
        ),
        (&["tmp/old"], format!("{make}{find}")),
        // The folder is the run's own, but the next run makes the same one.
        (
            &[],
            format!("{make}{find}if(fs.readdirSync('tmp').length==0)fs.rmdirSync('tmp');"),
        ),
        // One level more, and a folder that nothing has.
        (
            &["tmp/old"],
            format!(
                "{make}fs.mkdirSync('tmp/a',{{recursive:true}});if(fs.existsSync('tmp/a/bad'))throw Error('found');fs.rmSync('tmp/a',{{recursive:true}});{find}"
            ),
        ),
        (
            &["tmp/old"],
            format!("{make}try{{fs.readdirSync('tmp/bad')}}catch{{return}}throw Error('found');"),
        ),
    ] {
        for folder in [false, true] {
            println!("{folder} {body}");
            let t = Scratch::new("later-name");
            let mut e = start(&t, "tmp/\n", &[], names, &body);
            saves(&mut e);
            let bad = t.0.join("repo/tmp/bad");
            // The watch does not hear of a folder in one that git ignores.
            let listed = body.contains("readdirSync('tmp/bad')");
            follows(
                &mut e,
                !listed,
                || match folder {
                    true => fs::create_dir_all(&bad).unwrap(),
                    false => {
                        fs::create_dir_all(bad.parent().unwrap()).unwrap();
                        // A listing finds something in a folder alone.
                        if listed {
                            fs::create_dir(&bad).unwrap();
                        } else {
                            fs::write(&bad, "").unwrap();
                        }
                    }
                },
                || {
                    let _ = fs::remove_file(&bad).or_else(|_| fs::remove_dir(&bad));
                    if names.is_empty() {
                        let _ = fs::remove_dir(bad.parent().unwrap());
                    }
                },
            );
            e.shutdown().unwrap();
        }
    }
}

/// A folder that a run made sure of, after a look at it. The base refused it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_stood_and_leaves_ends_the_result() {
    let body =
        "if(!fs.existsSync('DIR'))throw Error('no folder');fs.mkdirSync('DIR',{recursive:true});";
    for (ignore, dir, tracked, names) in [
        ("tmp/\n", "tmp", &[][..], &["tmp/old"][..]),
        ("", "data", &["data/old"], &[]),
    ] {
        let t = Scratch::new("later-leaves");
        let mut e = start(&t, ignore, tracked, names, &body.replace("DIR", dir));
        saves(&mut e);
        let start = Instant::now();
        let key = e.status().files[0].key.clone();
        fs::remove_dir_all(t.0.join("repo").join(dir)).unwrap();
        next(&mut e, start);
        assert_ne!(e.status().files[0].key, key, "{dir}");
        e.shutdown().unwrap();
    }
}

/// Each run has a new name, or the same one again, and a child process writes
/// there: a runner sees no such write. It costs the test no result.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_a_child_fills_and_the_run_removes_stays_its_own() {
    let child = "execFileSync('/bin/sh',['-c','printf 1 >\"$1/f\"','sh',d]);WAIT;read(d+'/f','1');\
if(fs.existsSync(d+'/no'))throw Error('there');fs.rmSync(d,{recursive:true});";
    for make in [
        "const d=fs.mkdtempSync('tmp/s-');",
        "const d='tmp/s-'+process.hrtime.bigint();fs.mkdirSync(d);",
        "const d='tmp/s';fs.mkdirSync(d);",
    ] {
        // Long enough for the engine to look while the file stands.
        for wait in ["", "await new Promise(r=>setTimeout(r,900))"] {
            println!("{make}{wait}");
            let t = Scratch::new("later-own");
            let body = format!("{make}{}", child.replace("WAIT", wait));
            let mut e = start(&t, "tmp/\n", &[], &["tmp/old"], &body);
            let start = Instant::now();
            for n in 0..4 {
                // The engine knows this name by now, and sees it come and go in
                // the run: that PASS is still refused (032-1324). Nothing cuts
                // its three runs, so no folder is in the way of the next one.
                let refused = n > 0 && make.contains("'tmp/s'") && !wait.is_empty();
                let most = if refused { 3 } else { 2 };
                let mut seen = vec![];
                while seen.last() != Some(&Decision::Accepted) && !(refused && seen.len() == most) {
                    assert!(seen.len() < most, "{n} {seen:?}");
                    let out = next(&mut e, start).files.remove(0);
                    assert!(
                        out.states.iter().all(|s| s.outcome != Outcome::Fail),
                        "{n} {:?}",
                        out.states
                    );
                    assert!(!refused || out.decision == Decision::Stale);
                    seen.push(out.decision);
                }
                println!("{seen:?}");
                let text = fs::read_to_string(t.0.join("repo/a.test.mjs")).unwrap();
                t.write("a.test.mjs", &format!("{text}//{n}\n"));
            }
            e.shutdown().unwrap();
        }
    }
}

/// The daemon stops, the name appears, another one starts on the same store.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_appears_while_no_daemon_runs_ends_the_old_result() {
    let make = "fs.mkdirSync('tmp',{recursive:true});";
    for (name, body) in [
        (
            "tmp/bad",
            format!("{make}if(!fs.existsSync('tmp')||fs.existsSync('tmp/bad'))throw Error('bad');"),
        ),
        (
            "a/b/.git",
            "if(fs.existsSync('a/b/.git')||!fs.existsSync('.git'))throw Error('found');".into(),
        ),
    ] {
        let t = Scratch::new("later-start");
        let mut e = start(&t, "tmp/\n", &["a/b/f"], &["tmp/old"], &body);
        let mut learned = None;
        until(|| {
            e.step(0, 1000).unwrap();
            let Some((id, write)) = e.pending() else {
                return false;
            };
            let done =
                matches!(write, Write::Results(r) if r.files[0].decision == Decision::Accepted);
            learned = e.learned().cloned().or(learned.take());
            e.ack(id).unwrap();
            done
        });
        let key = e.status().files[0].key.clone();
        let mut seed = super::owed::seed_of(&e, true);
        seed.observed = learned;
        e.shutdown().unwrap();
        for there in [false, true] {
            if there {
                fs::create_dir(t.0.join("repo").join(name)).unwrap();
            }
            let mut reg = t.reg();
            reg.incarnation = format!("again-{there}");
            let mut e = WorktreeEngine::start(reg, seed.clone(), 0).unwrap();
            if there {
                let batch = next(&mut e, Instant::now());
                assert_eq!(batch.files[0].decision, Decision::Accepted, "{name}");
                assert_ne!(e.status().files[0].key, key, "{name}");
            } else {
                until(|| {
                    assert!(pump(&mut e, 0).is_none(), "{name}");
                    e.status().ready
                });
                let file = &e.status().files[0];
                assert!(file.current && file.key == key, "{name}");
            }
            e.shutdown().unwrap();
        }
    }
}

/// A store of the release before: its recorder has the number before, and its
/// engine forgot what a test asked for in the folders it made. What came there
/// since can only be found by a run, so the new number must ask for one.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_of_the_recorder_before_runs_again_after_the_upgrade() {
    let t = Scratch::new("later-upgrade");
    let dist =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/claude-code/dist");
    let old = t.0.join("old");
    let copied = Command::new("cp").arg("-r").args([&dist, &old]).status();
    assert!(copied.unwrap().success());
    let cli = old.join("cli/squeal.mjs");
    let text = fs::read_to_string(&cli).unwrap();
    let line = |text: &str| {
        let at = text.find("RECORDER_VERSION = \"").unwrap() + "RECORDER_VERSION = \"".len();
        at..at + text[at..].find('"').unwrap()
    };
    let at = line(&text);
    let before = text[at.clone()].parse::<u32>().unwrap() - 1;
    let mut text = text;
    text.replace_range(at, &before.to_string());
    fs::write(&cli, text).unwrap();
    let reg = |cli: Option<&PathBuf>, name: &str| {
        let mut reg = match cli {
            Some(cli) => t.reg_cli("/usr/bin/git".into(), cli.clone()),
            None => t.reg(),
        };
        reg.incarnation = name.into();
        reg
    };

    let body = "for(const d of ['tmp/one','tmp/two']){fs.mkdirSync(d,{recursive:true});\
if(fs.existsSync(d+'/bad'))throw Error('found');fs.rmSync(d,{recursive:true})}";
    project(&t, "tmp/\n", &[], &["tmp/old"], body);
    let mut e = WorktreeEngine::start(reg(Some(&cli), "old"), Seed::default(), 0).unwrap();
    let mut learned = None;
    until(|| {
        e.step(0, 1000).unwrap();
        let Some((id, write)) = e.pending() else {
            return false;
        };
        let done = matches!(write, Write::Results(r) if r.files[0].decision == Decision::Accepted);
        learned = e.learned().cloned().or(learned.take());
        e.ack(id).unwrap();
        done
    });
    let mut seed = super::owed::seed_of(&e, true);
    e.shutdown().unwrap();
    // Names of another folder stand for those that it forgot.
    let learned = learned.unwrap().to_string();
    assert!(learned.contains("\"tmp/two"), "{learned}");
    let learned = squeal_json::parse(&learned.replace("\"tmp/", "\"gone/")).unwrap();
    seed.observed = Some(learned);

    fs::create_dir(t.0.join("repo/tmp/two")).unwrap();
    t.write("tmp/two/bad", "");
    // Under the old number the pass stays, and is wrong.
    let mut e = WorktreeEngine::start(reg(Some(&cli), "same"), seed.clone(), 0).unwrap();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.status().ready
    });
    assert!(e.status().files[0].current);
    e.shutdown().unwrap();
    let mut e = WorktreeEngine::start(reg(None, "new"), seed, 0).unwrap();
    let start = Instant::now();
    while next(&mut e, start).files[0].decision != Decision::Accepted {}
    let file = &e.status().files[0];
    let states = &file.known.as_ref().unwrap().states;
    assert!(file.current && states[0].outcome == Outcome::Fail);
    e.shutdown().unwrap();
}
