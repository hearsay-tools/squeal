//! 032-398: a live engine withdraws every key at its start before Inventory
//! proves them again. A Poll in that window must not drop the owed file, wake
//! for it, or hold back another file's news. The engine stays busy on the
//! gated FILE throughout; the durable rows are moved by hand.
use super::*;

const U: &str = "app\0u.test.mjs";
const V: &str = "app\0v.test.mjs";
const NULL: &str = "UPDATE main.test_file_keys SET key=NULL,pending='queued' WHERE worktree_id='@wt' AND path='x.test.mjs'";

fn sql(l: &Live, text: &str) {
    write(l, text, false)
}

pub(super) fn write(l: &Live, text: &str, prove: bool) {
    let root = l.f.settings.root.to_str().unwrap();
    let id = squeal_store::layout::worktree_id_of_real_path(root);
    let text = text.replace("@wt", &id);
    let job = Job::new("withdrawn", Priority::Edit, move |tx| {
        tx.execute_batch(&text)?;
        if prove {
            crate::prove::prove(tx, &id)?;
        }
        Ok(())
    });
    let mut ticket = l.f.service.writers[0].submit(job).unwrap();
    let mut done = None;
    wait(|| {
        done = ticket.poll();
        done.is_some()
    });
    assert!(matches!(done, Some(writer::Completion::Committed(_))));
}

/// A stored and proven failure of `path`, whatever its file's key says now.
fn fail(l: &Live, path: &str) {
    write(
        l,
        &format!(
            "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
               VALUES(9001,'test','app','{path}','first error',0,2);
             INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,observed_at,fingerprint,summary)
               VALUES('@wt',9001,'fail','stale',2,'F','broken')"
        ),
        true,
    );
}

fn row(l: &Live, path: &str, key: &str) {
    sql(
        l,
        &format!("INSERT INTO main.test_file_keys VALUES('@wt','app','{path}',{key},1,NULL)"),
    );
}

fn at(key: &str) -> Saved {
    Saved::Key(Some(key.into()))
}

/// FILE runs behind its gate; the session is idle and owes it at its key.
fn owed(l: &Live) -> (Session<'_>, Idle) {
    let s = l.session("s", Harness::ClaudeCode);
    l.blocked();
    let mut key = None;
    wait(|| {
        key = s.read(|tx, _| {
            tx.query_row(
                "SELECT key FROM test_file_keys WHERE path='x.test.mjs'",
                [],
                |r| r.get::<_, Option<String>>(0),
            )
            .or(Ok(None))
        });
        key.is_some()
    });
    let idle = Idle {
        revision: Some(1),
        owed: [(FILE.into(), at(&key.unwrap()))].into(),
        ..Default::default()
    };
    s.apply(Write::End {
        at_revision: None,
        idle: idle.clone(),
    });
    (s, idle)
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_withdrawn_key_keeps_the_owed_file_and_its_result_still_wakes() {
    let l = Live::new();
    let (s, idle) = owed(&l);
    let Saved::Key(Some(key)) = &idle.owed[&FILE.into()] else {
        panic!()
    };
    let w = s.park();
    sql(&l, NULL);
    let w = pending(s.call(Action::Poll(w)).unwrap());
    let w = pending(s.call(Action::Poll(w)).unwrap());
    assert_eq!(s.idle(), Some(idle.clone()));
    let key = key.as_str().unwrap();
    // No claims in this scratch: the mark of a run is `queued` up to its save.
    sql(
        &l,
        &format!(
            "UPDATE main.test_file_keys SET key='{key}',pending='queued' WHERE worktree_id='@wt' AND path='x.test.mjs'"
        ),
    );
    l.release();
    let id = s.wake(Action::Poll(w));
    s.vote(id, true);
    assert!(s.idle().is_none());
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_old_failure_wakes_neither_at_null_nor_at_the_next_key() {
    let l = Live::new();
    let (s, mut idle) = owed(&l);
    idle.owed = [(V.into(), at("K"))].into();
    s.seed(Idle {
        revision: None,
        ..idle.clone()
    });
    row(&l, "v.test.mjs", "'K'");
    // Control: the same stored failure does wake while the key is still K.
    fail(&l, "v.test.mjs");
    let lost = s.wake(s.wait());
    s.vote(lost, false);
    let before = s.idle().unwrap();
    let key = |k: &str| {
        sql(
            &l,
            &format!(
                "UPDATE main.test_file_keys SET key={k} WHERE worktree_id='@wt' AND path='v.test.mjs'"
            ),
        )
    };
    key("NULL");
    let w = pending(s.call(s.wait()).unwrap());
    assert_eq!(s.idle(), Some(before));
    key("'K2'");
    let w = pending(s.call(Action::Poll(w)).unwrap());
    assert!(s.idle().unwrap().owed.is_empty());
    // K2 settled it. Even the old key's return cannot revive the debt.
    key("'K'");
    let w = pending(s.call(Action::Poll(w)).unwrap());
    s.call(Action::Cancel(w)).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_file_that_never_gets_a_key_does_not_delay_another_files_failure() {
    let l = Live::new();
    let (s, mut idle) = owed(&l);
    row(&l, "u.test.mjs", "NULL");
    row(&l, "v.test.mjs", "'V'");
    idle.owed = [(U.into(), at("K")), (V.into(), at("V"))].into();
    s.seed(Idle {
        revision: None,
        ..idle
    });
    sql(
        &l,
        "UPDATE main.test_file_keys SET pending='queued' WHERE worktree_id='@wt' AND path='v.test.mjs'",
    );
    let w = s.park();
    let w = pending(s.call(Action::Poll(w)).unwrap());
    assert_eq!(s.idle().unwrap().owed.len(), 2);
    sql(
        &l,
        "UPDATE main.test_file_keys SET pending=NULL WHERE worktree_id='@wt' AND path='v.test.mjs'",
    );
    fail(&l, "v.test.mjs");
    // The very next Poll, not one after u is keyed.
    let (id, text) = s.report(Action::Poll(w));
    assert!(text.contains("v.test.mjs"), "{text}");
    s.vote(id, true);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_wait_left_with_only_an_unkeyed_file_ends_at_its_deadline() {
    let l = Live::new();
    let (s, mut idle) = owed(&l);
    row(&l, "u.test.mjs", "NULL");
    idle.owed = [(U.into(), at("K"))].into();
    s.seed(Idle {
        revision: None,
        ..idle
    });
    let contact = s.contact();
    let mut reply = s
        .call(s.action(Event::Wait { timeout_ms: 11_000 }, 10_000))
        .unwrap();
    let by = Instant::now() + Duration::from_secs(1);
    let mut polls = 0;
    while let Reply::Pending { wait, retry_ms } = reply {
        assert!(Instant::now() < by + Duration::from_secs(1));
        thread::sleep(Duration::from_millis(retry_ms.into()));
        reply = s.call(Action::Poll(wait)).unwrap();
        polls += 1;
    }
    assert!(matches!(
        reply,
        Reply::Answer {
            report: None,
            answer: Answer::Silent,
            ..
        }
    ));
    assert!(polls > 1 && Instant::now() >= by - Duration::from_millis(50));
    assert!(s.contact().0 > contact.0);
}
