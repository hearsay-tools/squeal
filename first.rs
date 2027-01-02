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
    let book = engine(&s);
    let mut sleepers = Vec::new();
    for i in ["left", "right"] {
        let peer = Session::new(&f, &s.registration, i, Harness::ClaudeCode);
        let sleeper = peer.sleeper();
        sleepers.push(peer.leaves(&sleeper));
    }
    let measure = |new: bool| {
        let t = Instant::now();
        for _ in 0..20000 {
            let m = handle.last().ok().map(|o| o.moves(book.book.changed()));
            if new || m.is_some() {book.book.moved(m, kept);}
        }
        t.elapsed().as_nanos()/20000
    };
    for _ in 0..3 {
        println!("COST first={delay} ready={} old/new ns {} {} {} {}", handle.last().is_ok(),measure(false),measure(true),measure(true),measure(false));
    }
    assert!(handle.last().is_err());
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
    assert!(kept.elapsed() < Duration::from_millis(5300));
    assert!(sleepers.iter().all(Line::open));
    s.call(Action::Cancel(next)).unwrap();
    super::wait(|| handle.last().is_ok());
    for _ in 0..3 {
        println!("COST first={delay} ready={} old/new ns {} {} {} {}", handle.last().is_ok(),measure(false),measure(true),measure(true),measure(false));
    }
}
