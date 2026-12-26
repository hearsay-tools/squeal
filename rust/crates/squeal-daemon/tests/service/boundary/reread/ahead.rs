//! 032-871: other threads read the states ahead of a hook with news, where the
//! system has dropped them from memory.
use super::quiet::again;
use super::*;
use crate::lifecycle::WatchAgain;

type Ended = mpsc::Receiver<std::io::Result<Option<i64>>>;

/// The read of the next hook with news, held until told where to read. With no
/// limit every sample counts as slow.
fn watched(p: &Pair, limit: Duration) -> (mpsc::Sender<Scratch>, Ended) {
    let (begin, hold) = mpsc::channel();
    let (ended, end) = mpsc::channel();
    p.f.service
        .lifecycle
        .watch_again(WatchAgain { limit, hold, ended });
    (begin, end)
}

fn states(p: &Pair) -> i64 {
    let root = p.f.settings.root.to_str().unwrap();
    let id = squeal_store::layout::worktree_id_of_real_path(root);
    writer::snapshot(&p.f.service.scratch, StoreKind::Main, |tx| {
        let sql = "SELECT count(*) FROM known_states WHERE worktree_id=?";
        tx.query_row(sql, [id], |r| r.get(0))
    })
    .unwrap()
}

fn fixed_told(p: &Pair) {
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_with_news_reads_ahead_what_is_not_in_memory() {
    let p = Pair::new();
    let all = states(&p);
    assert!(all > 0);
    fixed(&p);
    let (begin, ended) = watched(&p, Duration::ZERO);
    fixed_told(&p);
    begin.send(p.f.service.scratch.clone()).unwrap();
    assert_eq!(ended.recv().unwrap().unwrap(), Some(all));

    // A hook without news asks for nothing.
    let (begin, ended) = watched(&p, Duration::MAX);
    assert!(news(p.batch()).is_none());
    assert_eq!(ended.try_recv().unwrap_err(), mpsc::TryRecvError::Empty);

    run(&p.f, &p.id, &again());
    assert!(news(p.batch()).unwrap().contains("PASS -> FAIL"));
    begin.send(p.f.service.scratch.clone()).unwrap();
    assert_eq!(ended.recv().unwrap().unwrap(), None, "in memory");
}

/// As on a disk that hangs: the held read has not even begun.
#[test]
#[ignore = "requires paired Node executables"]
fn no_hook_waits_for_a_read_ahead_and_there_is_one_at_a_time() {
    let p = Pair::new();
    fixed(&p);
    let (begin, ended) = watched(&p, Duration::ZERO);
    fixed_told(&p);
    // The next hook with news does not begin another.
    let (_begin, second) = watched(&p, Duration::ZERO);
    run(&p.f, &p.id, &again());
    assert!(news(p.batch()).unwrap().contains("PASS -> FAIL"));
    assert_eq!(second.try_recv().unwrap_err(), mpsc::TryRecvError::Empty);
    assert_eq!(ended.try_recv().unwrap_err(), mpsc::TryRecvError::Empty);
    // A stop ends it before its next piece.
    p.f.service.lifecycle.read_no_more();
    begin.send(p.f.service.scratch.clone()).unwrap();
    assert_eq!(ended.recv().unwrap().unwrap(), Some(0));
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_read_ahead_that_finds_no_store_or_another_one_changes_no_answer() {
    let p = Pair::new();
    let other = repo();
    let other = other.path().join("repo").canonicalize().unwrap();
    let other = Scratch::initialize(&other).unwrap();
    fixed(&p);
    // No file at all, then one that is no store.
    let (begin, ended) = watched(&p, Duration::ZERO);
    begin.send(other.clone()).unwrap();
    fixed_told(&p);
    assert!(ended.recv().unwrap().is_err());

    fs::write(other.database(StoreKind::Main).unwrap(), "no store").unwrap();
    let (begin, ended) = watched(&p, Duration::ZERO);
    begin.send(other).unwrap();
    run(&p.f, &p.id, &again());
    assert!(news(p.batch()).unwrap().contains("PASS -> FAIL"));
    assert!(ended.recv().unwrap().is_err());
    p.silent();
}
