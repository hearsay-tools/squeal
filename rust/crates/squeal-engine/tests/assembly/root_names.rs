//! 032-910. A test that lists the worktree itself has the names there in its
//! key, but not those that git ignores: they come and go all the time.
//!
//! Three of these tests do not run on macOS: its watcher does not say which entry
//! of the root moved, so a run there is refused also for an ignored one. It runs
//! up to three times and can stay without a result, never with a wrong pass.
use super::root_entries::{Act, ENTRIES, IGNORED};
use super::scratch::{git, paused, project, saves, spec, start};
use super::*;
use squeal_engine::assembly::FileStatus;

const LIST: &str = "fs.readdirSync('.');";

/// Runs until nothing is due. How often each file ran, by its log.
fn settle(t: &Scratch, e: &mut WorktreeEngine) -> Vec<usize> {
    until(|| {
        pump(e, 0);
        let files = e.status().files;
        let done = |f: &FileStatus| f.current || f.phase == Some(Phase::Unknown);
        !files.is_empty() && e.control().ready && !e.status().running && files.iter().all(done)
    });
    let files = e.status().files;
    let log = fs::read_to_string(t.0.join("ran")).unwrap_or_default();
    let of = |f: &FileStatus| log.lines().filter(|l| *l == f.file.path).count();
    files.iter().map(of).collect()
}

fn logged(name: &str, body: &str) -> String {
    format!("fs.appendFileSync('../ran','{name}\\n');{body}")
}

/// Nothing runs for as long as a run takes.
fn quiet(e: &mut WorktreeEngine) {
    let end = Instant::now() + Duration::from_millis(500);
    while Instant::now() < end {
        assert!(pump(e, 0).is_none());
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Ten files list the root, and three of them also make and remove an ignored
/// entry there, at the same time. Each runs once.
#[cfg_attr(
    not(target_os = "macos"),
    test,
    ignore = "requires SQUEAL_NODE and pnpm install"
)]
#[cfg_attr(
    target_os = "macos",
    expect(
        dead_code,
        reason = "032-910: FSEvents does not name the entries of the root"
    )
)]
fn readers_beside_writers_of_ignored_names_run_once() {
    for (make, drop) in [
        ("fs.writeFileSync(p,'1')", "fs.rmSync(p)"),
        ("fs.mkdirSync(p)", "fs.rmSync(p,{recursive:true})"),
    ] {
        let t = Scratch::new("crowd");
        let body = |n: usize| {
            let own = format!(
                "const p='tmp-{n}-'+i;{make};await new Promise(r=>setTimeout(r,60));{LIST}{drop};"
            );
            let own = if n < 3 { &own } else { "" };
            let wait = "await new Promise(r=>setTimeout(r,20));";
            logged(
                &format!("t{n}.test.mjs"),
                &format!("for(let i=0;i<4;i++){{{own}{LIST}{wait}}}"),
            )
        };
        for n in 1..10 {
            spec(&t, &format!("t{n}.test.mjs"), &body(n));
        }
        let a = body(0).replace("t0.test", "a.test");
        // Of the two ignored forms, only one is for folders alone.
        let ignore = if make.contains("mkdir") {
            "tmp-*/\n"
        } else {
            "tmp-*\n"
        };
        let mut e = start(&t, ignore, &[], &[], &a);
        assert_eq!(settle(&t, &mut e), [1; 10]);
        assert!(e.status().files.iter().all(|f| f.current));
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn only_a_name_that_git_does_not_ignore_runs_the_test_again() {
    let t = Scratch::new("root-names");
    let mut e = start(
        &t,
        "*.log\n/out/\n",
        &["src/x"],
        &[],
        &logged("a.test.mjs", LIST),
    );
    assert_eq!(settle(&t, &mut e), [1]);
    let key = e.status().files[0].key.clone();
    for ignored in ["b.log", "out/x"] {
        fs::create_dir_all(t.0.join("repo").join(ignored).parent().unwrap()).unwrap();
        t.write(ignored, "");
        e.reconcile();
        quiet(&mut e);
        assert_eq!(e.status().files[0].key, key, "{ignored}");
        assert!(e.status().files[0].current);
    }
    fs::remove_file(t.0.join("repo/b.log")).unwrap();
    e.reconcile();
    quiet(&mut e);
    let mut runs = 1;
    let root = t.0.join("repo");
    // An untracked file, a folder that git says nothing of, and a tracked file
    // of an ignored name.
    let adds: [&dyn Fn(); 6] = [
        &|| t.write("new", ""),
        &|| fs::remove_file(root.join("new")).unwrap(),
        &|| fs::create_dir(root.join("empty")).unwrap(),
        &|| fs::remove_dir(root.join("empty")).unwrap(),
        &|| {
            t.write("kept.log", "");
            git(&t, &["add", "-f", "kept.log"]);
        },
        &|| fs::remove_file(root.join("kept.log")).unwrap(),
    ];
    for add in adds {
        add();
        e.reconcile();
        until(|| {
            pump(&mut e, 0);
            e.status().files[0].key != key || runs % 2 == 0
        });
        runs += 1;
        assert_eq!(settle(&t, &mut e), [runs]);
        assert!(e.status().files[0].current);
    }
    assert_eq!(e.status().files[0].key, key);
    e.shutdown().unwrap();
}

/// Nobody can tell what a test saw that lists the root meanwhile.
fn entries_that_move_and_move_back(jest: bool) {
    let mut wrong = vec![];
    let home = Scratch::new("root-kit");
    let kit = jest.then(|| {
        let install =
            "import {installJest} from './test/helpers/jest-env.ts'; console.log(installJest(30));";
        PathBuf::from(cancel::fixture(&home, install)).join("node_modules/jest")
    });
    let kit = kit.map(|at| at.canonicalize().unwrap());
    for (name, act, want) in ENTRIES {
        for first in [true, false] {
            let t = Scratch::new("root-flash");
            let body = format!("{LIST}await pause();{LIST}");
            let file = if jest { "a.test.cjs" } else { "a.test.mjs" };
            project(&t, IGNORED, &["kept", "src/x"], &[], &body);
            if let Some(kit) = &kit {
                std::os::unix::fs::symlink(kit, t.0.join("repo/node_modules/jest")).unwrap();
                t.write("squeal.config.json", r#"{"jest":[{"name":"kit","config":"jest.config.cjs"}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
                t.write(
                    "jest.config.cjs",
                    "module.exports={testEnvironment:'node',testMatch:['<rootDir>/a.test.cjs']};",
                );
                fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
                spec(&t, file, &body);
                git(&t, &["add", "-A"]);
            }
            t.write("extra", "");
            fs::create_dir(t.0.join("repo/tmp-stands")).unwrap();
            let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
            if !first {
                saves(&mut e);
                spec(&t, file, &format!("{body}/*edited*/"));
            }
            let _ = fs::remove_file(t.0.join("entered"));
            fs::write(t.0.join("gate"), "").unwrap();
            e.reconcile();
            paused(&t, &mut e);
            let (at, aside) = (t.0.join("repo").join(name), t.0.join("aside"));
            match act {
                Act::File => {
                    fs::write(&at, "").unwrap();
                    fs::remove_file(&at).unwrap();
                }
                Act::Folder => {
                    fs::create_dir(&at).unwrap();
                    fs::remove_dir(&at).unwrap();
                }
                Act::Away => {
                    fs::rename(&at, &aside).unwrap();
                    fs::rename(&aside, &at).unwrap();
                }
            }
            fs::remove_file(t.0.join("gate")).unwrap();
            let decision = result(&mut e, 0).files[0].decision;
            if (decision == Decision::Accepted) != want {
                wrong.push((name, act, want, first));
            }
            e.shutdown().unwrap();
        }
    }
    assert!(
        wrong.is_empty(),
        "(name, act, wanted, first run): {wrong:?}"
    );
}

#[cfg_attr(
    not(target_os = "macos"),
    test,
    ignore = "requires SQUEAL_NODE and pnpm install"
)]
#[cfg_attr(
    target_os = "macos",
    expect(
        dead_code,
        reason = "032-910: FSEvents does not name the entries of the root"
    )
)]
fn entries_that_move_and_move_back_refuse_a_vitest_run_unless_ignored() {
    entries_that_move_and_move_back(false);
}

#[cfg_attr(
    not(target_os = "macos"),
    test,
    ignore = "requires SQUEAL_NODE and pnpm install"
)]
#[cfg_attr(
    target_os = "macos",
    expect(
        dead_code,
        reason = "032-910: FSEvents does not name the entries of the root"
    )
)]
fn entries_that_move_and_move_back_refuse_a_jest_run_unless_ignored() {
    entries_that_move_and_move_back(true);
}

/// Two tests that each see what the other makes. No order of their runs ends.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn files_that_disturb_each_other_there_run_three_times_and_say_why() {
    let t = Scratch::new("root-pair");
    let body = |name: &str| {
        let wait = "await new Promise(r=>setTimeout(r,250));";
        logged(
            name,
            &format!(
                "{LIST}fs.mkdirSync('own-'+'{name}');{wait}{LIST}fs.rmdirSync('own-'+'{name}');"
            ),
        )
    };
    spec(&t, "b.test.mjs", &body("b.test.mjs"));
    let mut e = start(&t, "", &[], &[], &body("a.test.mjs"));
    let runs = settle(&t, &mut e);
    assert!(runs.iter().all(|&n| n <= 3), "{runs:?}");
    quiet(&mut e);
    for file in e.status().files {
        assert_eq!(file.phase, Some(Phase::Unknown));
        let state = &file.known.as_ref().unwrap().states[0];
        let why = state.summary.as_ref().unwrap().to_string_lossy();
        assert!(why.starts_with("files or folders came or went"), "{why}");
        assert!(why.contains("runs again after an edit"), "{why}");
    }
    // An edit of one gives it a run, alone and so with a result.
    spec(&t, "a.test.mjs", LIST);
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        e.status().files[0].current
    });
    e.shutdown().unwrap();
}
