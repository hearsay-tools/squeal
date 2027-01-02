#[test]
fn review_end_while_no_observation() {
    let delay = std::env::var("REVIEW_HOLD").unwrap();
    let f = Fixture::new();
    let began = Instant::now();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let handle = engine(&s).handle.clone();
    let id = s.polled(pending(admit(&s).unwrap()));
    let line = s.leaves(&id);
    let kept = Instant::now();
    println!("REVIEW first={delay} kept_at={:?} first_ready={} open={}",began.elapsed(),handle.last().is_ok(),line.open());
    thread::sleep(Duration::from_millis(170));
    let store = f.service.scratch.database(StoreKind::Main).unwrap();
    let ended = rusqlite::Connection::open(store).unwrap().execute(
        r#"UPDATE meta SET value=replace(value,'"in-turn"','"idle"') WHERE value LIKE '%"in-turn"%'"#,
        [],
    );
    assert_eq!(ended.unwrap(), 1);
    let written = Instant::now();
    let mut at_five = false;
    while line.open() {
        f.service.tick(Instant::now());
        if kept.elapsed() > Duration::from_secs(5) && !at_five {
            at_five = true;
            println!("REVIEW first={delay} tick five first_ready={} open={}",handle.last().is_ok(),line.open());
        }
        assert!(kept.elapsed() < Duration::from_secs(15));
        thread::sleep(Duration::from_millis(10));
    }
    let next = s.polled(id);
    let line = s.leaves(&next);
    f.service.tick(Instant::now() + Duration::from_secs(50));
    println!("REVIEW first={delay} ready={} kept={:?} foreign_end_to_repoll={:?} now_idle={}",handle.last().is_ok(),kept.elapsed(),written.elapsed(),line.open());
    assert!(line.open());
    s.call(Action::Cancel(next)).unwrap();
}
