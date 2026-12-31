//! 032-714: what the first registration of a worktree reads, read beside it.
use super::held::{HOOK, session_start, told_once};
use super::*;
use crate::lifecycle::Watch;
use crate::socket::native::Operation;
use std::sync::mpsc;

/// How many rows of each store were read; `None` if one could not be.
type Read = Option<Vec<i64>>;

/// The read of this service's next registration, held until told to begin.
fn watched(f: &Fixture) -> (mpsc::Sender<Scratch>, mpsc::Receiver<Read>) {
    let (begin, hold) = mpsc::channel();
    let (ended, end) = mpsc::channel();
    f.service.lifecycle.watch_beside(Watch { hold, ended });
    (begin, end)
}

#[test]
fn the_rows_are_read_while_the_registration_still_runs() {
    let f = Fixture::new();
    f.register();
    let (begin, ended) = watched(&f);
    let (answer, hold) = mpsc::channel();
    *f.service.lifecycle.hold.lock().unwrap() = Some(hold);
    thread::scope(|scope| {
        let first = scope.spawn(|| session_start(&f, end() - Instant::now()));
        begin.send(f.service.scratch.clone()).unwrap();
        assert!(ended.recv().unwrap().is_some());
        assert!(!first.is_finished());
        answer.send(true).unwrap();
        first.join().unwrap().unwrap();
    });
    // Only the first of a worktree: the next has the rows in memory.
    let (_begin, ended) = watched(&f);
    session_start(&f, HOOK).unwrap();
    assert_eq!(ended.try_recv(), Err(mpsc::TryRecvError::Empty));
}

#[test]
fn a_start_does_not_wait_for_a_read_that_takes_long() {
    let f = Fixture::new();
    let id = f.register();
    let (begin, ended) = watched(&f);
    session_start(&f, end() - Instant::now()).unwrap();
    told_once(&f, &id);
    assert_eq!(ended.try_recv(), Err(mpsc::TryRecvError::Empty));
    begin.send(f.service.scratch.clone()).unwrap();
    assert!(ended.recv().unwrap().is_some());
}

#[test]
fn a_start_is_told_as_ever_when_the_read_finds_no_store() {
    let f = Fixture::new();
    let id = f.register();
    let (begin, ended) = watched(&f);
    // The service keeps its own store: another write may need it meanwhile.
    let other = repo();
    let empty = Scratch::initialize(&other.path().join("repo").canonicalize().unwrap()).unwrap();
    begin.send(empty).unwrap();
    session_start(&f, end() - Instant::now()).unwrap();
    assert_eq!(ended.recv().unwrap(), None);
    told_once(&f, &id);
}

/// Rows of this worktree and of another one, which the registration leaves out.
fn rows(f: &Fixture, checks: i64, files: i64) {
    let root = f.settings.root.to_str().unwrap();
    let mine = squeal_store::layout::worktree_id_of_real_path(root);
    let count = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<?)";
    let insert = |side: usize, sqls: Vec<String>, rows: i64| {
        let job = Job::new("rows", Priority::Edit, move |tx| {
            for sql in &sqls {
                tx.execute(sql, [rows])?;
            }
            Ok(())
        });
        let mut ticket = f.service.writers[side].submit(job).unwrap();
        wait(|| match ticket.poll() {
            None => false,
            Some(crate::writer::Completion::Committed(())) => true,
            Some(other) => panic!("{other:?}"),
        });
    };
    let state = |worktree: &str| {
        format!(
            "{count} INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
             SELECT '{worktree}',900000+i,'pass','stale' FROM n"
        )
    };
    let check = format!(
        "{count} INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
         SELECT 900000+i,'test','p','old/'||i||'.test.mjs','t',0,1 FROM n"
    );
    insert(0, vec![check, state(&mine), state("other")], checks);
    let file = |worktree: &str| {
        format!(
            "{count} INSERT INTO files(worktree_id,path,blob,language,counter_version,size,revision)
             SELECT '{worktree}','old/'||i||'.ts','b'||i,'old',1,1,1 FROM n"
        )
    };
    let counted = format!("{count} INSERT INTO counts SELECT 'b'||i,'old',1,'[]','[]',1 FROM n");
    insert(1, vec![counted, file(&mine), file("other")], files);
}

#[test]
fn the_first_question_of_a_hook_begins_the_read_of_every_row() {
    let f = Fixture::new();
    f.register();
    // More than one reader's part, and an end that is no full part.
    rows(&f, 1300, 700);
    let (begin, ended) = watched(&f);
    let hook = event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::Prompt { interactive: true },
    );
    let ask = || {
        let request = Request::Native {
            settings: f.settings.clone(),
            op: Operation::Preflight,
            hook: hook.clone(),
        };
        // What it answers is not the matter here.
        let _ = f.service.dispatch(request, end());
    };
    ask();
    begin.send(f.service.scratch.clone()).unwrap();
    assert_eq!(ended.recv().unwrap(), Some(vec![1300, 700]));
    let (_begin, ended) = watched(&f);
    ask();
    session_start(&f, HOOK).unwrap();
    assert_eq!(ended.try_recv(), Err(mpsc::TryRecvError::Empty));
}
