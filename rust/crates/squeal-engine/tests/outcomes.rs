#[path = "outcomes/bundle.rs"]
mod bundle;
#[path = "outcomes/fixture.rs"]
mod fixture;
#[path = "outcomes/reports.rs"]
mod reports;
#[path = "outcomes/setup.rs"]
mod setup;
#[path = "outcomes/states.rs"]
mod states;

use fixture::*;
use squeal_engine::{
    outcomes::*,
    revision::{FileStat, Source},
};
use std::{fs, io};

#[test]
fn equal_key_after_a_revert_is_not_stability_evidence() {
    let mut t = Tree::new("revert");
    t.start(1);
    t.change("helper", "two");
    t.change("helper", "one");
    let reply = pass();
    let batch = t.finish(1, Completion::Report(&reply));
    assert_eq!(batch.files[0].decision, Decision::Unstable);
    assert!(batch.files[0].states.is_empty());
}

#[test]
fn a_late_watcher_cannot_hide_a_write_or_an_equal_byte_touch() {
    let mut t = Tree::new("late");
    t.start(1);
    t.replace("helper", "one"); // a different inode, even on a coarse clock
    let reply = pass();
    assert_eq!(
        t.finish(1, Completion::Report(&reply)).files[0].decision,
        Decision::Unstable
    );
    let before = t.ledger.number();
    t.sync("helper");
    assert_eq!(before, t.ledger.number());
    t.start(2);
    t.replace("helper", "one");
    t.sync("helper");
    assert_eq!(before, t.ledger.number());
    assert_eq!(
        t.finish(2, Completion::Report(&reply)).files[0].decision,
        Decision::Unstable
    );
    t.start(3);
    fs::remove_file(t.root.join("helper")).unwrap();
    assert_eq!(
        t.finish(3, Completion::Report(&reply)).files[0].decision,
        Decision::Unstable
    );
    assert_eq!(before, t.ledger.number());
}

#[test]
fn unrelated_edit_advances_the_transition_revision_not_the_producer() {
    let mut t = Tree::new("other");
    let selected = t.ledger.number();
    t.start(1);
    t.change("elsewhere", "new");
    let batch = t.finish(1, Completion::Report(&fail("oops")));
    assert_eq!(batch.run.revision, selected);
    assert_eq!(batch.run.commit.as_deref(), Some("base"));
    assert!(batch.run.dirty);
    assert_eq!(batch.run.worktree, "tree");
    assert_eq!(batch.run.run_id, "run1");
    assert_eq!(batch.revision, selected + 1);
    assert_eq!(batch.at, 20);
    assert_eq!(batch.files[0].decision, Decision::Accepted);
    assert_eq!(batch.files[0].transitions[0].kind, Kind::FirstSeenFail);
}

#[test]
fn incomplete_selection_changed_key_and_duplicate_terminal_reply() {
    let mut t = Tree::new("key");
    let unobserved = t.ledger.intern(b"never").unwrap();
    let mut inputs = t.inputs();
    inputs.push(unobserved);
    for list in [inputs, vec![]] {
        assert!(
            t.out
                .start(
                    1,
                    "bad",
                    &t.ledger,
                    vec![Selection::new(file(), "key", list)]
                )
                .is_err()
        );
    }
    let reply = pass();
    t.start(1);
    let batch = t.settle(1, Completion::Report(&reply), |_| {
        Some(Current::local("new key"))
    });
    assert_eq!(batch.files[0].decision, Decision::Stale);
    t.start(2);
    assert!(
        t.out
            .finish(
                1,
                Completion::Report(&reply),
                &t.ledger,
                &mut disk(&t.root),
                30,
                local
            )
            .is_err()
    );
    t.start(3);
    t.finish(3, Completion::Report(&fail("new")));
    assert_eq!(
        t.finish(2, Completion::Report(&reply)).files[0].decision,
        Decision::Stale
    );
    assert_eq!(t.known().states[0].outcome, Outcome::Fail);
    t.start(4);
    t.out.forget(&t.ledger, &file()).unwrap();
    assert_eq!(
        t.finish(4, Completion::Report(&reply)).files[0].decision,
        Decision::Stale
    );
    assert!(t.out.known(&t.ledger, &file()).is_none());
}

#[test]
fn one_stat_per_shared_input_and_no_advance_on_read_or_write_failure() {
    struct Count<S>(S, usize);
    impl<S: Source> Source for Count<S> {
        fn stat(&mut self, p: &[u8]) -> io::Result<Option<FileStat>> {
            self.1 += 1;
            if self.1 == 1 {
                return Err(io::Error::other("read failed"));
            }
            self.0.stat(p)
        }
        fn hash(&mut self, p: &[u8]) -> io::Result<Option<String>> {
            self.0.hash(p)
        }
        fn now(&mut self) -> i64 {
            self.0.now()
        }
    }
    let mut t = Tree::new("read");
    let other = squeal_store::repos::TestFileRef::new("other", "test.js");
    t.out
        .start(
            1,
            "tier",
            &t.ledger,
            vec![t.select(), Selection::new(other, "other", t.inputs())],
        )
        .unwrap();
    let mut count = Count(disk(&t.root), 0);
    let reply = pass();
    let completion = Completion::Report(&reply);
    assert!(
        t.out
            .finish(1, completion, &t.ledger, &mut count, 10, local)
            .is_err()
    );
    assert!(t.out.pending().is_none());
    let batch = t
        .out
        .finish(1, completion, &t.ledger, &mut count, 20, local)
        .unwrap();
    assert_eq!(batch.files[0].decision, Decision::Accepted);
    assert_eq!(count.1, 1 + t.inputs().len());
    assert!(t.out.known(&t.ledger, &file()).is_none());
    assert!(t.out.ack(2).is_err());
    assert_eq!(t.out.pending().unwrap().seq, 1);
    t.out.ack(1).unwrap();
    assert_eq!(t.known().key.as_deref(), Some("key"));
    assert!(t.out.ack(1).is_err());
}

#[test]
fn an_absent_input_that_appears_only_bars_its_reader() {
    use squeal_json::{array, object};
    let mut t = Tree::new("absent");
    t.sync("optional");
    let mut inputs = t.inputs();
    inputs.push(t.ledger.paths().lookup(b"optional").unwrap());
    let other = squeal_store::repos::TestFileRef::new("other", "test.js");
    t.out
        .start(
            1,
            "tier",
            &t.ledger,
            vec![
                Selection::new(file(), "key", inputs),
                Selection::new(other.clone(), "key", t.inputs()),
            ],
        )
        .unwrap();
    t.replace("optional", "appeared");
    let result = pass()["results"][0].clone();
    let check =
        object! {"project"=>"other","testPath"=>"test.js","fullName"=>"works","kind"=>"test"};
    let report = with(
        with(
            pass(),
            "completedFiles",
            array![file().json(), other.json()],
        ),
        "results",
        array![result.clone(), with(result, "check", check)],
    );
    let batch = t.finish(1, Completion::Report(&report));
    assert_eq!(batch.files[0].decision, Decision::Unstable);
    assert_eq!(batch.files[1].decision, Decision::Accepted);
}
