//! 032-1120. A newly learned input is not an edit.
use super::*;
use squeal_ci::codec::{gzip, read_bundle};
use squeal_json::to_string;

#[test]
fn importing_new_observations_in_another_environment_is_not_an_edit() {
    let (from, file) = donor("");
    let bundle = read_bundle(&fs::read(&file).unwrap()).unwrap();
    let env = bundle["environments"][0]["hash"].as_str().unwrap();
    let text = to_string(&bundle)
        .replace(env, "different")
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
