//! 032-1397. An edit of a module that very many tests import. The results of the
//! tests behind the first ones wait for each other, as in a whole pass, and one
//! look at the files judges them all. What somebody can tell from them comes no
//! later: a failure, a named file, and the last one of the edit.
use super::gathered::{Kit::Node, *};
use super::lanes::{FAIL, PASS, Watched};
use super::*;
use squeal_scheduler::{Kind, Phase};
use squeal_store::repos::TestFileRef;
use std::os::unix::fs::PermissionsExt;

/// Much less than `LONG`, for which a run waits that nobody asks for.
const AT_ONCE: Duration = Duration::from_secs(5);

/// `count` tests import `shared.mjs`, and each has a result. From here each git
/// call is a line in `../calls`.
fn all_import(name: &str, slots: usize, count: usize) -> (Scratch, Watched) {
    let (t, e) = project(name, Node, slots, count);
    drop(e);
    t.write("shared.mjs", "export const n = 1;");
    for n in 0..count {
        let file = path(Node, n);
        let text = fs::read_to_string(t.0.join("repo").join(&file)).unwrap();
        t.write(&file, &format!("import './shared.mjs';\n{text}"));
    }
    let (git, calls) = (t.0.join("git"), t.0.join("calls"));
    let stub = format!(
        "#!/bin/sh\n[ \"$1\" = --git-dir=.git ] && what=$2 || what=$1\necho \"$what\" >> '{}'\nexec /usr/bin/git \"$@\"\n",
        calls.display()
    );
    fs::write(&git, stub).unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
    w.settled();
    w.batches.clear();
    w.e.gather_for(LONG, ROOM);
    fs::remove_file(t.0.join("ran")).unwrap();
    fs::remove_file(calls).unwrap();
    (t, w)
}
fn edits(t: &Scratch, n: usize) {
    t.write("shared.mjs", &format!("export const n = {n};"));
}
/// The first ones run as an edit's do. Then these slots have a file each, and
/// one of them has ended and waits. It is the last number.
fn one_waits(name: &str, count: usize) -> (Scratch, Watched, Vec<usize>, usize) {
    let (t, mut w) = all_import(name, 4, count);
    (0..count).for_each(|n| hold(&t, n));
    edits(&t, 2);
    w.until("the slots are full", |_| ran(&t).len() >= 4 + 4);
    // The first run has four files, and it is no run of a slot.
    let tiers = w.e.active_tiers();
    let first = tiers.filter(|tier| tier.kind == Kind::Edit).map(|t| t.id);
    let first: Vec<_> = first.collect();
    let files = w.e.status().files;
    let (own, slots): (Vec<_>, Vec<_>) = ran(&t).into_iter().partition(|&n| {
        let file = files.iter().find(|f| f.file.path == path(Node, n));
        matches!(file.unwrap().phase, Some(Phase::Running(id)) if first.contains(&id))
    });
    assert_eq!((own.len(), slots.len()), (4, 4));
    own.iter().for_each(|&n| release(&t, n));
    w.until("the first ones", |w| {
        own.iter().all(|&n| w.said(&path(Node, n)) == [PASS])
    });
    let waits = slots[0];
    release(&t, waits);
    keep_on(&mut w, 300);
    assert!(w.said(&path(Node, waits)).is_empty(), "{:?}", w.batches);
    assert!(!w.e.control().judging && w.e.control().running);
    (t, w, slots[1..].to_vec(), waits)
}

/// Twenty tests cost three looks, and not one for each run that ends: the one
/// after the first four, and the last two to end can be apart. This is the
/// guard: each look asks git for the whole tree.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_that_reaches_many_takes_few_looks_and_git_calls() {
    let (t, mut w) = all_import("gather-edit-looks", 4, 20);
    for n in 2..5 {
        let (judged, looks) = (w.e.judging_looks(), w.e.git_looks());
        edits(&t, n);
        w.until("all", |w| {
            w.batches.iter().map(|b| b.files.len()).sum::<usize>() == 20 && !w.e.control().running
        });
        w.settled();
        let calls = fs::read_to_string(t.0.join("calls")).unwrap();
        let count = |what: &str| calls.lines().filter(|l| *l == what).count();
        println!(
            "{} judged, {} looks, {} git calls, {} status: {calls:?}",
            w.e.judging_looks() - judged,
            w.e.git_looks() - looks,
            calls.lines().count(),
            count("status")
        );
        assert!(w.e.judging_looks() - judged <= 3, "{calls}");
        assert!(count("status") <= 5, "{calls}");
        w.batches.clear();
        fs::remove_file(t.0.join("calls")).unwrap();
    }
    w.e.shutdown().unwrap();
}

/// What ends the wait of a run of the edit at once.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_failure_and_a_named_file_of_the_edit_wait_for_none() {
    type Reason = fn(&Scratch, &mut WorktreeEngine, usize, usize);
    let reasons: [(&str, Reason); 4] = [
        ("a failure", |t, _, _, next| {
            fs::write(t.0.join(format!("fails-{next}")), "").unwrap();
            release(t, next);
        }),
        ("a wait asks for its file", |_, e, waits, _| {
            let file = TestFileRef::new("p", path(Node, waits));
            e.await_files(&[(file, String::new())])
        }),
        ("a hook asks", |_, e, _, _| e.set_asked(true)),
        ("another edit", |t, _, _, next| says(t, Node, next, 2)),
    ];
    for (why, reason) in reasons {
        let (t, mut w, run, waits) = one_waits("gather-edit-reason", 12);
        let began = Instant::now();
        reason(&t, &mut w.e, waits, run[0]);
        w.until(why, |w| w.said(&path(Node, waits)) == [PASS]);
        if why == "a failure" {
            w.until(why, |w| w.said(&path(Node, run[0])) == [FAIL]);
        }
        assert!(began.elapsed() < AT_ONCE, "{why}: {:?}", began.elapsed());
        w.e.shutdown().unwrap();
    }
}

/// It has ended and waits, and a file that it loaded changes: no pass is saved.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_moves_while_a_run_of_the_edit_waits_is_found() {
    let (t, mut w, run, waits) = one_waits("gather-edit-moved", 12);
    says(&t, Node, waits, 2);
    let of = path(Node, waits);
    w.until("its next run", |w| w.said(&of).contains(&FAIL));
    assert!(!w.said(&of).contains(&PASS), "{:?}", w.batches);
    says(&t, Node, waits, 1);
    // The same for all of them.
    edits(&t, 3);
    (0..12).for_each(|n| {
        let _ = fs::remove_file(t.0.join(format!("hold-{n}")));
    });
    w.settled();
    for n in [waits, run[0]] {
        assert_eq!(w.said(&path(Node, n)).last(), Some(&PASS));
    }
    w.e.shutdown().unwrap();
}
