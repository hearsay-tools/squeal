//! 032-1220. The look that closes the listing after a run takes the files that
//! git named last, where nobody told of a change since. The look before the
//! result is saved asks git again, so a change during the run is still found.
use super::git_look::commit;
use super::*;
use squeal_engine::assembly::FileStatus;

/// The run has read `data/a.txt` and a file that no key names yet, and waits.
fn waits(name: &str) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new(name);
    let body = "fs.appendFileSync('../ran','x');read('more/new.txt','old');\
                read('data/a.txt','old');await pause();";
    let tracked = ["data/a.txt", "more/new.txt"];
    scratch::project(&t, "", &tracked, &["data/hidden.txt"], body);
    t.write(
        "squeal.config.json",
        r#"{"inputs":["data/**"],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    // Nobody tells of an edit of this list: it lies outside the worktree.
    let list = t.0.join("ignored");
    fs::write(&list, "hidden.txt\n").unwrap();
    scratch::git(&t, &["config", "core.excludesFile", list.to_str().unwrap()]);
    commit(&t, "first");
    fs::write(t.0.join("gate"), "").unwrap();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    scratch::paused(&t, &mut e);
    (t, e)
}
/// A run that no edit asks for waits until nothing was edited for a while, so
/// the clock of these engines is fast.
fn now() -> u64 {
    static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
    20 * START.elapsed().as_millis() as u64
}
fn goes_on(t: &Scratch) {
    fs::remove_file(t.0.join("gate")).unwrap();
}
/// Its result counts here, and the key is the one of a new start.
fn settles(t: &Scratch, mut e: WorktreeEngine, name: &str) -> Outcome {
    fn end(e: &mut WorktreeEngine) -> (String, Outcome) {
        until(|| {
            pump(e, now());
            let counts = |f: &FileStatus| f.current && f.known.is_some();
            e.control().ready && e.status().files.first().is_some_and(counts)
        });
        let file = &e.status().files[0];
        let known = file.known.as_ref().unwrap();
        (file.key.clone(), known.states[0].outcome)
    }
    let (key, outcome) = end(&mut e);
    e.shutdown().unwrap();
    let mut again = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    assert_eq!(end(&mut again), (key, outcome), "{name}");
    again.shutdown().unwrap();
    outcome
}
type Change = fn(&Scratch);

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_read_something_new_asks_git_once() {
    let excludes: Change = |t| t.write(".git/info/exclude", "nothing\n");
    let index: Change = |t| scratch::git(t, &["rm", "-q", "--cached", "more/new.txt"]);
    let outside: Change = |t| fs::write(t.0.join("ignored"), "").unwrap();
    let cases: [(&str, Change); 5] = [
        ("nothing", |_| ()),
        ("excludes", excludes),
        ("index", index),
        ("commit", |t| commit(t, "next")),
        ("outside", outside),
    ];
    for (name, change) in cases {
        println!("{name}");
        let (t, mut e) = waits(&format!("known-{name}"));
        // Only a regular look that found nothing lets the listing after the run
        // begin without one. The clock stands from then on, so no other comes.
        let (mut at, looks) = (0, e.git_looks());
        until(|| {
            at = now();
            assert!(pump(&mut e, at).is_none());
            e.git_looks() > looks
        });
        until(|| {
            assert!(pump(&mut e, at).is_none());
            e.pending().is_none()
        });
        let before = e.git_looks();
        change(&t);
        goes_on(&t);
        let first = result(&mut e, at).files[0].decision;
        let looks = e.git_looks() - before;
        let said = format!("{name}: {looks} looks, {first:?}");
        match name {
            "nothing" => {
                assert_eq!(first, Decision::Accepted, "{said}");
                // Elsewhere no event tells of everything.
                assert_eq!(looks == 1, cfg!(target_os = "linux"), "{said}");
            }
            // Only the look before the saving can find it.
            "outside" => assert_ne!(first, Decision::Accepted, "{said}"),
            _ => assert!(looks > 1, "{said}"),
        }
        assert_eq!(settles(&t, e, name), Outcome::Pass, "{name}");
    }
}

/// More events than the system keeps, while nobody takes them.
#[cfg(target_os = "linux")]
fn lose_events(t: &Scratch) {
    let most = fs::read_to_string("/proc/sys/fs/inotify/max_queued_events").unwrap();
    let file = t.0.join("repo/noise");
    for _ in 0..=most.trim().parse::<u32>().unwrap() / 2 {
        fs::write(&file, "").unwrap();
        fs::remove_file(&file).unwrap();
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_during_the_run_takes_no_result_told_or_not() {
    for (path, outcome) in [
        ("data/a.txt", Outcome::Fail),
        ("data/more.txt", Outcome::Pass),
    ] {
        for lost in [false, true] {
            let name = format!("{path} lost: {lost}");
            println!("{name}");
            let (t, mut e) = waits("known-change");
            if lost {
                lose_events(&t);
            }
            t.write(path, "new");
            goes_on(&t);
            let first = result(&mut e, now()).files[0].clone();
            assert_ne!(first.decision, Decision::Accepted, "{name}");
            until(|| {
                pump(&mut e, now());
                fs::read(t.0.join("ran")).unwrap().len() >= 2
            });
            assert_eq!(settles(&t, e, &name), outcome, "{name}");
        }
    }
}
