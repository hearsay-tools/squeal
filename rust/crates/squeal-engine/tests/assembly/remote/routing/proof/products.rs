use super::*;

/// Four tests which each leave a picture in the ignored folder `shots`, and one
/// first and one last that read the picture of `b` as an input.
fn run(readers: bool, same: bool) -> (Scratch, WorktreeEngine, Vec<String>) {
    let t = Scratch::new(&format!("products{readers}{same}"));
    fs::create_dir(t.0.join("repo/shots")).unwrap();
    let mut files = vec!["b", "c", "d", "e"];
    if readers {
        files.insert(0, "a");
        files.push("f");
    }
    let mut reads = squeal_json::Object::new();
    let mut guest = squeal_json::Object::new();
    for name in &files {
        let own = !["a", "f"].contains(name);
        let shot = format!("shots/{}.png", if own { name } else { "b" });
        let wrote = if own { "shots" } else { "other" };
        if same {
            t.write(&shot, "picture");
        }
        guest.insert(&*shot, same);
        let row = object! {"paths"=>array![&*shot],"written"=>array![wrote]};
        reads.insert(format!("{name}.test.mjs"), row);
        t.write(&format!("{name}.test.mjs"), "");
    }
    let steer = |name: &str, v: Value| fs::write(t.0.join(name), to_string(&v)).unwrap();
    steer("reads", reads.into());
    steer("guest", guest.into());
    t.write(".gitignore", "shots/\n");
    // All in one run.
    t.write(
        "squeal.config.json",
        r#"{"runner":{"tierSize":8,"backlogTierSize":8},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    let git = t.0.join("git");
    script(
        &git,
        "echo \"$*\" >>\"$HOME/git.log\"\nexec /usr/bin/git \"$@\"",
    );
    let files: Vec<_> = files.iter().map(|f| format!("{f}.test.mjs")).collect();
    let peer = object! {"files"=>files.clone()};
    let e = configured(&t, lane("box", "not-run"), peer, None, t.reg_with(git));
    e.wake_remote(true).unwrap();
    (t, e, files)
}

/// 032-1288: Git here was asked once for each test file, with a list of the
/// whole tree if it had more than 100 names.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn git_is_asked_once_for_all_that_the_tests_of_a_run_wrote() {
    let (t, mut e, files) = run(false, false);
    let batch = result(&mut e, 0);
    assert_eq!(batch.files.len(), files.len(), "{batch:?}");
    for f in &batch.files {
        assert_eq!(f.decision, Decision::Accepted, "{f:?}");
    }
    let log = fs::read_to_string(t.0.join("git.log")).unwrap();
    let asked = log.lines().filter(|l| l.contains(":(literal)shots/"));
    // For the comparison with this tree, and for the report.
    assert_eq!(asked.count(), 2, "{log}");
    e.shutdown().unwrap();
}

/// The picture of `b` is no input of `b`, but one of those that did not write
/// it: no key has it yet, whether the machine had it as it is here or not.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_one_test_wrote_stays_an_input_of_another() {
    for same in [false, true] {
        let (_t, mut e, files) = run(true, same);
        let batch = result(&mut e, 0);
        assert_eq!(batch.files.len(), files.len(), "{batch:?}");
        for f in batch.files {
            let reader = ["a.test.mjs", "f.test.mjs"].contains(&&*f.file.path);
            let accepted = f.decision == Decision::Accepted;
            assert_eq!(accepted, !reader, "same {same}: {f:?}");
        }
        e.shutdown().unwrap();
    }
}
