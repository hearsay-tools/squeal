//! 032-715: a hook that names its files asks the engine whether their results
//! are current. While the rest is listed, a first part can answer that for its
//! own files, after the same comparison with the disk, and for no other reader.
use super::*;

/// The files whose results are current, by the answer that a hook gets.
/// None: the engine does not say so.
fn named(e: &mut WorktreeEngine) -> Option<Vec<String>> {
    let end = Instant::now() + Duration::from_secs(5);
    let mut answer = None;
    until(|| {
        answer = e.poll_confirm_named(1_000, end).unwrap();
        answer.is_some()
    });
    let view = e.named_view();
    let current = view.files().filter(|f| f.current);
    let mut current: Vec<_> = current.map(|f| f.path.to_owned()).collect();
    current.sort();
    assert!(!e.control().ready && e.control().standing == Standing::No);
    assert!(e.status_view().files().all(|f| !f.current));
    answer.unwrap().then_some(current)
}

/// The first part of these edits has run, and the rest is being listed.
fn listing(
    name: &str,
    prepare: impl FnOnce(&Scratch),
    edits: &[&str],
) -> (Scratch, WorktreeEngine) {
    let (t, seed) = stopped(name, 0);
    prepare(&t);
    let mut e = restart(&t, seed);
    begun(&mut e);
    for file in edits {
        let text = fs::read_to_string(t.0.join("repo").join(file)).unwrap();
        t.write(file, &format!("{text}\n// edited"));
    }
    e.reconcile();
    let mut log = Log::default();
    log.until(&mut e, |log, _| {
        log.runs.iter().flatten().count() == edits.len()
    });
    // Its result is written, and the listing of the rest is not begun.
    assert_eq!(e.control().first, Standing::Yes);
    let first = e.discovered_closures();
    log.until(&mut e, |_, e| e.discovered_closures() > first);
    assert!(e.partial_inventory());
    (t, e)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_first_part_answers_for_its_own_files_while_the_rest_is_listed() {
    let (_t, mut e) = listing("named", |_| (), &["t05.mjs", "t06.mjs"]);
    assert_eq!(named(&mut e), Some(vec![test(5), test(6)]));
    // Asking costs the listing nothing, and the whole one answers as before.
    let mut log = Log::default();
    log.rest(&mut e);
    assert_eq!(log.runs, Vec::<Vec<String>>::new());
    assert_eq!(e.control().first, Standing::No);
    assert_eq!(e.status().files.len(), 14);
    e.shutdown().unwrap();
}

/// None of these is seen before the hook asks.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn no_first_part_answers_after_a_change() {
    const LOCK: &str = "node_modules/.package-lock.json";
    type Case = (&'static str, &'static str, fn(&Scratch));
    let own = "t05.mjs";
    let cases: [Case; 8] = [
        ("source", own, |t| t.write("t05.mjs", "export default 5;")),
        ("elsewhere", own, |t| {
            t.write("t09.mjs", "export default 5;")
        }),
        ("settings", own, |t| {
            let text = fs::read_to_string(t.0.join("repo/squeal.config.json")).unwrap();
            let text = text.replace("\"tierSize\":2", "\"tierSize\":3");
            t.write("squeal.config.json", &text);
        }),
        ("packages", own, |t| {
            t.write(
                LOCK,
                r#"{"lockfileVersion":3,"packages":{"node_modules/x":{"version":"1.0.0"}}}"#,
            );
        }),
        // Its test declares this file as an input.
        ("input", "t13.test.mjs", |t| t.write("data.txt", "2")),
        ("added", own, |t| {
            t.write("new.test.mjs", "import 'node:test';")
        }),
        ("removed", own, |t| {
            fs::remove_file(t.0.join("repo").join(test(5))).unwrap();
        }),
        ("other-removed", own, |t| {
            fs::remove_file(t.0.join("repo").join(test(9))).unwrap();
        }),
    ];
    for (name, edited, change) in cases {
        let packages = |t: &Scratch| {
            t.write(".gitignore", "node_modules/\n");
            fs::create_dir(t.0.join("repo/node_modules")).unwrap();
            t.write(LOCK, r#"{"lockfileVersion":3,"packages":{}}"#);
        };
        let (t, mut e) = listing(&format!("named-{name}"), packages, &[edited]);
        assert_eq!(named(&mut e).map(|f| f.len()), Some(1), "{name}");
        change(&t);
        assert_eq!(named(&mut e), None, "{name}");
        // Nor when the engine has taken the change in.
        let mut log = Log::default();
        for _ in 0..3 {
            log.step(&mut e);
            assert!(
                !e.partial_inventory() || e.control().first != Standing::Yes,
                "{name}"
            );
        }
        log.rest(&mut e);
        e.shutdown().unwrap();
    }
}

/// The runner that lists the rest is gone, so nothing watches its answers.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_first_part_does_not_answer_after_its_lane_is_lost() {
    let (_t, mut e) = listing("named-lost", |_| (), &["t05.mjs"]);
    for pid in e.status().hosts {
        let kill = Command::new("/bin/kill")
            .args(["-KILL", &pid.to_string()])
            .status();
        assert!(kill.unwrap().success());
    }
    until(|| {
        pump(&mut e, 0);
        e.control().first == Standing::No
    });
    assert!(e.partial_inventory());
    assert_eq!(named(&mut e), None);
    // It reports the loss only while the engine has not dealt with it.
    let _ = e.shutdown();
}
