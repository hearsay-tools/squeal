//! 032-1120. A newly learned input is not an edit.
use super::*;
use squeal_ci::codec::{gzip, read_bundle};
use squeal_json::to_string;

fn different(on_start: &str) -> (Repo, PathBuf) {
    let (from, file) = donor_of("node:test", on_start, "");
    let bundle = read_bundle(&fs::read(&file).unwrap()).unwrap();
    let env = bundle["environments"][0]["hash"].as_str().unwrap();
    let text = to_string(&bundle)
        .replace(env, "different")
        .replace(bundle["testFiles"][0]["key"].as_str().unwrap(), "foreign")
        .replace(
            &format!(
                "\"observedStartup\":{}",
                to_string(&bundle["observedStartup"])
            ),
            r#""observedStartup":[{"project":"app","paths":["new.txt"]}]"#,
        )
        .replace("\"platform\":\"", "\"platform\":\"other-")
        .replace(
            &format!(
                "\"observed\":{}",
                to_string(&bundle["testFiles"][0]["observed"])
            ),
            r#""observed":{"observed":["new.txt"]}"#,
        );
    fs::write(&file, gzip(text.as_bytes())).unwrap();

    let r = clone(&from.root);
    fs::write(r.root.join("new.txt"), "not the CI input").unwrap();
    r.git(&["add", "new.txt"]);
    r.git(&["commit", "-qm", "different"]);
    let copy = r.home.join("other.gz");
    fs::copy(file, &copy).unwrap();
    (r, copy)
}

#[test]
fn importing_new_observations_in_another_environment_is_not_an_edit() {
    let (r, file) = different("lookup-only");
    let mut child = r.start();
    r.has_none("before");
    let key = || {
        r.store()
            .query_row("SELECT key FROM test_file_keys", [], |row| {
                row.get::<_, String>(0)
            })
            .unwrap()
    };
    let before = key();
    let args = ["import", file.to_str().unwrap()];
    r.run(&args, 0);
    let end = Instant::now() + Duration::from_secs(8);
    while key() == before {
        r.status(&["x.test.mjs"], 3);
        assert!(Instant::now() < end, "unchanged key");
        std::thread::sleep(Duration::from_millis(40));
    }
    r.has_none("after import");
    // A real edit still queues the file, including edits to the new input.
    fs::write(r.root.join("new.txt"), "an edit").unwrap();
    assert_eq!(r.state().0, "current");
    assert_eq!(r.count(RUNS), 1);
    r.stop();
    assert!(child.wait().unwrap().success());
}

fn keep(red: bool, peer: bool) {
    let (r, file) = different("lookup-only");
    if red {
        fs::write(r.home.join("red"), "").unwrap();
    }
    let mut child = r.start();
    r.has_none("before");
    let code = i32::from(red);
    r.run(&["run", "--all", "--force", "--wait"], code);
    let counts = || {
        let s = r.status(&[], 0);
        (
            r.count(RUNS),
            s["testFileCounts"]["current"].clone(),
            s["testFileCounts"]["unknown"].clone(),
            s["knownFailureCounts"]["current"].clone(),
            r.store()
                .query_row(
                    "SELECT key FROM test_file_keys ORDER BY rowid LIMIT 1",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .unwrap(),
        )
    };
    let before = counts();
    assert_eq!(before.1, 1);
    assert_eq!(before.3, code as i64);
    let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    if peer {
        r.git(&["worktree", "add", "-q", "--detach", "../other"]);
        cmd.current_dir(r.home.join("other"));
    }
    let out = cmd
        .args(["import", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let _ = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["status", "x.test.mjs"])
        .output()
        .unwrap();
    assert_eq!(counts(), before);
    r.stop();
    assert!(child.wait().unwrap().success());
}
#[test]
fn import_keeps_a_current_pass() {
    keep(false, false)
}
#[test]
fn import_keeps_a_current_failure() {
    keep(true, false)
}
#[test]
fn import_keeps_a_peers_current_failure() {
    keep(true, true)
}
#[test]
fn import_leaves_a_baseline_miss_to_the_baseline() {
    let (r, file) = different("lookup-then-run-missing");
    r.run(&["import", file.to_str().unwrap()], 0);
    let mut child = r.start();
    let end = Instant::now() + Duration::from_secs(8);
    while r.status(&[], 0)["testFileCounts"]["current"] != 1 {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(r.count(RUNS), 1);
    r.stop();
    assert!(child.wait().unwrap().success());
}
