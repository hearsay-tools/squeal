#[test]
#[ignore]
fn review_write_after_poll_before_hold() {
    let l = Live::new();
    let s = l.session("independent", Harness::ClaudeCode);
    l.edit("import test from 'node:test';test('independent',()=>{});");
    l.settled();
    owed(&s);
    let (wait, line) = sleeps(&s, pending(admit(&s).unwrap()));
    assert!(line.open());
    drop(line);
    let wait = s.polled(wait);
    let id = squeal_store::layout::worktree_id_of_real_path(l.f.settings.root.to_str().unwrap());
    let name = squeal_store::failed_runners::key(&id);
    let row = squeal_store::failed_runners::FailedRunners {
        runners: vec![squeal_store::failed_runners::FailedRunner::every("probe failed".into())],
        ..Default::default()
    }.encode();
    let job = Job::new(id, Priority::Edit, move |tx: &rusqlite::Transaction<'_>| tx.execute("INSERT OR REPLACE INTO main.meta VALUES(?, ?)", [&name, &row]));
    let mut ticket = l.f.service.writers[0].submit(job).unwrap();
    super::wait(|| ticket.poll().is_some());
    assert!(!s.leaves(&wait).open(), "a committed failure before hold");
    assert!(matches!(s.call(Action::Poll(wait)), Ok(Reply::Answer { answer: Answer::Wake(_), .. })), "committed failure did not wake");
}
