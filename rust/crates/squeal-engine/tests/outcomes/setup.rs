//! The report names projects, but only the selected inputs can certify them.
use super::fixture::*;
use squeal_engine::outcomes::*;
use squeal_json::{Value, array, object};
use squeal_store::repos::TestFileRef;

fn start(t: &mut Tree, seq: u64) {
    let b = Selection::new(TestFileRef::new("b", "test.js"), "key", t.inputs());
    t.out
        .start(seq, "run", &t.ledger, vec![t.select(), b])
        .unwrap();
    t.out.words(
        seq,
        Words {
            runner: "vitest".into(),
            ..Default::default()
        },
    );
}

fn startup(projects: Value) -> Value {
    let error = object! {"name"=>"Error", "message"=>"offline", "phase"=>"setup",
    "location"=>object!{"path"=>"setup.js", "line"=>3, "column"=>9}};
    let failure = object! {"setupFile"=>"setup.js", "projects"=>projects,"error"=>error,
    "testFiles"=>array![file().json(), TestFileRef::new("b", "test.js").json()]};
    object! {"end"=>"crashed", "durationMs"=>1, "failure"=>"offline", "startupFailure"=>failure,
    "completedFiles"=>array![], "results"=>array![], "fileErrors"=>array![]}
}

#[test]
fn a_shared_setup_fails_its_owners_once_not_the_files_or_absent_projects() {
    let mut t = Tree::new("setup-owners");
    for (i, (names, expected)) in [
        (array!["b", "b", "absent"], vec!["b"]),
        (array!["", "b"], vec!["", "b"]),
        (array!["absent"], vec!["", "b"]),
    ]
    .into_iter()
    .enumerate()
    {
        start(&mut t, i as u64);
        let b = t.finish(i as u64, Completion::Report(&startup(names)));
        assert_eq!(b.end, End::NotStarted);
        assert_eq!(
            b.files[0].decision,
            if i == 0 {
                Decision::Cancelled
            } else {
                Decision::NotStarted
            }
        );
        assert_eq!(b.files[1].decision, Decision::NotStarted);
        assert!(
            b.files
                .iter()
                .all(|f| f.states.is_empty() && f.transitions.is_empty())
        );
        let mut projects = vec![];
        for (f, s) in &b.setups.failed {
            projects.push(f.project.as_str());
            assert_eq!(f.path, "setup.js");
            assert_eq!(s.check, Check::Setup);
            assert_eq!(s.location.as_ref().unwrap().line, 3);
            assert_eq!(
                s.summary.as_ref().unwrap().as_str(),
                Some("setup failed: offline")
            );
        }
        assert_eq!(projects, expected);
        assert!(b.setups.started.is_empty());
    }
}

#[test]
fn a_cut_moved_or_stale_selection_neither_breaks_nor_heals_a_setup() {
    let mut t = Tree::new("setup-stale");
    let failed = startup(array!["b"]);
    let timed = with(
        with(pass(), "startedProjects", array!["b", "absent"]),
        "end",
        "timed-out",
    );
    start(&mut t, 0);
    let b = t.finish(0, Completion::TimedOut(Some(&timed)));
    assert_eq!(b.setups.started, ["".to_owned(), "b".to_owned()].into());
    for (i, report) in [&failed, &timed].into_iter().enumerate() {
        let seq = 1 + i as u64 * 3;
        start(&mut t, seq);
        let cut = t.finish(seq, Completion::Cancelled(Some(report)));
        start(&mut t, seq + 1);
        let stale = t.settle(seq + 1, Completion::Report(report), |_| None);
        start(&mut t, seq + 2);
        t.replace("helper", if i == 0 { "changed" } else { "changed again" });
        let moved = t.finish(seq + 2, Completion::Report(report));
        // But whoever plans the next run hears that it failed, and no test ran.
        let heard: Vec<_> = moved.setups.moved.iter().map(|(f, _)| &f.project).collect();
        assert_eq!(heard == ["b"], i == 0, "{moved:?}");
        assert!(cut.setups.moved.is_empty());
        for b in [cut, stale, moved] {
            assert!(
                b.setups.failed.is_empty() && b.setups.started.is_empty(),
                "{b:?}"
            );
        }
        t.sync("helper");
    }
}

/// Of a run with two projects one setup fails, and it has changed what its own
/// file reads. The other project was only interrupted, and its file runs again.
#[test]
fn the_other_project_goes_on_when_the_broken_one_has_moved() {
    for moves in [false, true] {
        let mut t = Tree::new("setup-sibling");
        let helper = t.ledger.paths().lookup(b"helper").unwrap();
        let inputs: Vec<_> = t.inputs().into_iter().filter(|p| *p != helper).collect();
        let right = Selection::new(file(), "key", inputs);
        let left = Selection::new(TestFileRef::new("b", "test.js"), "key", t.inputs());
        t.out.start(0, "run", &t.ledger, vec![right, left]).unwrap();
        let words = Words {
            runner: "vitest".into(),
            ..Default::default()
        };
        t.out.words(0, words);
        if moves {
            t.replace("helper", "changed");
        }
        let b = t.finish(0, Completion::Report(&startup(array!["b"])));
        let decisions = [b.files[0].decision, b.files[1].decision];
        assert_eq!(decisions, [Decision::Cancelled, Decision::NotStarted]);
        assert_eq!(b.setups.moved.len(), usize::from(moves));
    }
}

#[test]
fn neither_a_foreign_file_nor_another_runner_can_supply_a_setup() {
    let mut t = Tree::new("setup-foreign");
    let v = startup(array!["b"]);
    // Only the root file selected. The report names a second, foreign file.
    t.start(0);
    t.out.words(
        0,
        Words {
            runner: "vitest".into(),
            ..Default::default()
        },
    );
    assert!(t.finish(0, Completion::Report(&v)).setups.failed.is_empty());
    start(&mut t, 1);
    t.out.words(
        1,
        Words {
            runner: "jest".into(),
            ..Default::default()
        },
    );
    assert!(t.finish(1, Completion::Report(&v)).setups.failed.is_empty());
}
