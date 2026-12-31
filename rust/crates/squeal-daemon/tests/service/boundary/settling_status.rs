//! 032-1264: a named status beside a run that has ended. It said `unsynced` of
//! every file until the listing for that run was there, so a gate that looked at
//! that moment was blocked by a run that had nothing to do with its files.
use super::*;
use crate::socket::{Checkpoint, Explicit};

pub const A: &str = "a.test.mjs";
pub const B: &str = "b.test.mjs";

/// The question that compares with the disk, with the budget of a plain look.
pub fn refresh(f: &Fixture, t: &Tree) -> Result<Value, Refusal> {
    let request = Request::Refresh {
        root: t.root.clone(),
        registration: t.id.clone(),
        files: false,
        rest: false,
    };
    f.service
        .dispatch(request, Instant::now() + Duration::from_millis(750))
}
pub fn count(f: &Fixture, t: &Tree, query: Checkpoint) -> Value {
    let request = Request::Checkpoint {
        root: t.root.clone(),
        registration: t.id.clone(),
        query,
    };
    f.service.dispatch(request, end()).unwrap()
}
pub fn named(name: &str) -> Checkpoint {
    Checkpoint {
        files: [name.to_owned()].into(),
        selection: true,
        ..Default::default()
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_status_proves_its_files_beside_a_run_that_has_ended() {
    let (f, t) = start(peer_config());
    t.request(&f, B);
    t.settled(&f, B, "pass");
    let before = count(&f, &t, Checkpoint::default());
    assert_eq!(before["passed"], 2, "{before:?}");
    // The run of `b` ends, and the lane does not say its list.
    t.hold("testFiles");
    let held = t.held("testFiles");
    t.force(&f, B);
    wait(|| t.held("testFiles") > held);
    let told = refresh(&f, &t).unwrap();
    let told = &told["observation"];
    assert_eq!(told["ready"].as_bool(), Some(true), "{told:?}");
    let revision = told["revision"].as_i64().unwrap();
    let all = count(&f, &t, Checkpoint::default());
    assert_eq!(
        (&all["revision"], &all["total"]),
        (&before["revision"], &before["total"])
    );
    // `b` has no result until its own is judged, not even the one of before.
    assert_eq!((&all["passed"], &all["unknown"]), (&1.into(), &3.into()));
    assert_eq!(count(&f, &t, named(A))["result"], "pass");
    let b = count(&f, &t, named(B));
    assert_eq!((&b["result"], &b["total"]), (&"unknown".into(), &1.into()));
    assert_eq!(b["pending"].as_bool(), Some(true));
    let page = Request::Explicit {
        root: t.root.clone(),
        registration: t.id.clone(),
        action: Explicit::Page {
            revision,
            offset: 0,
            rest: None,
        },
    };
    f.service.dispatch(page, end()).unwrap();
    t.release("testFiles");
    t.settled(&f, B, "pass");
    assert_eq!(count(&f, &t, Checkpoint::default())["passed"], 2);
}

/// The disk is compared before the answer, whoever changed it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_status_proves_nothing_after_a_change_beside_that_run() {
    type Move = fn(&Path);
    let moves: [(&str, Move); 3] = [
        ("edited", |root| {
            fs::write(root.join(A), format!("{PASS}// again")).unwrap()
        }),
        ("deleted", |root| fs::remove_file(root.join(A)).unwrap()),
        ("a new test file", |root| {
            fs::write(root.join("new.test.mjs"), PASS).unwrap()
        }),
    ];
    thread::scope(|scope| {
        for (what, change) in moves {
            scope.spawn(move || {
                let (f, t) = start(peer_config());
                t.window(&f, B);
                change(&t.root);
                for _ in 0..2 {
                    assert!(refresh(&f, &t).is_err(), "{what}");
                    let all = count(&f, &t, Checkpoint::default());
                    assert_eq!(all["passed"], 0, "{what}: {all:?}");
                }
            });
        }
    });
}
