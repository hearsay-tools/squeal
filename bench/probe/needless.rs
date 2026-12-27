
/// TEMPORARY (032-1051): how often a start with nothing changed queues or runs a test.
#[test]
#[ignore = "a measurement"]
fn needless_queue() {
    let repo = project();
    let ask = ["status", "--wait", "20000", "a.test.mjs"];
    assert_eq!(say(&mut repo.cli(), &["start"]).0, Some(0));
    assert_eq!(say(&mut repo.cli(), &ask).0, Some(0));
    let runs = || {
        let db = rusqlite::Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
        db.query_row("SELECT count(*) FROM runs", [], |r| r.get::<_, i64>(0)).unwrap()
    };
    for round in 0..45 {
        let end_by = ["stop", "kill", "kill later"][round % 3];
        let before = runs();
        if end_by == "stop" {
            assert_eq!(say(&mut repo.cli(), &["stop"]).0, Some(0));
        } else {
            if end_by == "kill later" {
                std::thread::sleep(std::time::Duration::from_secs(3));
            }
            let (layout, owner) = repo.ready();
            let pid = call(&layout, &owner, Request::Stats)["pid"].as_i64().unwrap();
            Command::new("kill").args(["-9", &pid.to_string()]).status().unwrap();
            while std::path::Path::new(&format!("/proc/{pid}/exe")).exists() {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        let (_, text) = say(&mut repo.cli(), &["start"]);
        let mut queued = usize::from(text.contains("queued)"));
        let first = queued;
        for _ in 0..15 {
            queued += usize::from(say(&mut repo.cli(), &["status"]).1.contains("queued)"));
        }
        assert_eq!(say(&mut repo.cli(), &ask).0, Some(0));
        println!("NEED {round} {end_by}: start says queued {first}, seen queued {queued}, new runs {}", runs() - before);
    }
}
