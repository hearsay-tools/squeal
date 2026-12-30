//! 032-1219: what a session elsewhere writes does not make the next edit here
//! withdraw every test.
use super::*;
use squeal_daemon::{
    consumers::{self, Facts, Key},
    receipts::{Authority, Route},
    settlement::{Action, Bundle, Held},
    writer::{Completion, Job, Priority},
};
use squeal_hooks::{Harness, Hook, Origin, stop::Idle};
use squeal_store::layout::worktree_id_of_real_path;

fn end() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_beside_a_session_withdraws_its_readers_alone() {
    let repo = repo();
    let peer = repo.linked();
    let mut own = Tree {
        repo: &repo,
        root: &repo.root,
        j: repo.start("own"),
    };
    let route = Route {
        server: "a".repeat(32),
        registration: "b".repeat(32),
        root: peer.to_str().unwrap().into(),
    };
    let book = Authority::<Held, ()>::new(route, &repo.writers);
    let key = Key::new(
        &worktree_id_of_real_path(peer.to_str().unwrap()),
        "one",
        "main",
    )
    .unwrap();
    let register = Job::new(
        key.identity().worktree_id.clone(),
        Priority::Edit,
        move |tx| {
            let origin = Origin::Start {
                source: Some("resume".into()),
            };
            Ok(consumers::open(tx, &key, &origin, &Facts::new(1, Harness::ClaudeCode))?.consumer)
        },
    );
    let ticket = repo.writer.submit(register).unwrap();
    let Completion::Committed(c) = ticket.wait_until(end()) else {
        panic!("no session")
    };
    let mut pin = book
        .enroll(Hook {
            harness: Harness::ClaudeCode,
            session: "one".into(),
            agent: "main".into(),
            action: c.generation().clone(),
        })
        .unwrap();
    own.current();
    let mut n = 1;
    let mut edit = |own: &mut Tree<'_>, beside: &str| {
        n += 1;
        let before = repo.writer.stats().committed_changes;
        let named = own.edit("m0.cjs", &format!("module.exports = {n};"));
        let rows = repo.writer.stats().committed_changes - before;
        assert_eq!(named, ["x.test.mjs"], "{beside}: {rows} rows");
        own.current();
        own.proven();
    };
    edit(&mut own, "nothing");
    let stop = || Action::End {
        idle: Idle::default(),
        at_revision: None,
    };
    for (name, action) in [("prompt", Action::Prompt), ("stop", stop())] {
        pin = book
            .immediate(&pin, &c, action, end(), |_| Ok(true))
            .unwrap();
        edit(&mut own, name);
    }
    let report = repo.read(|tx| Bundle::new(&c).heard(tx, true));
    let lease = book.reserve(&pin, end()).unwrap();
    let vote = book.offer(lease, report).unwrap();
    book.verdict(&pin, &vote, true, 5, end()).unwrap().unwrap();
    edit(&mut own, "a new turn");
    // Of another process: nobody can say what it wrote.
    let db = repo.fault_db();
    db.execute("INSERT INTO meta VALUES('elsewhere','1')", [])
        .unwrap();
    assert_eq!(own.edit("m0.cjs", "module.exports = 0;").len(), FILES);
    own.j.retire().unwrap();
}
