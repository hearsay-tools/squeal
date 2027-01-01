//! 032-1065. Which cut container runs must still wait for their proof?
use super::bed::*;
use crate::assembly::{
    host::{
        Reply, Run,
        facts::{At, Place},
    },
    *,
};
use crate::outcomes::Decision;
use squeal_json::array;
use squeal_policy::Kind;
use squeal_scheduler::{Grant, Step};
use std::sync::mpsc;

const CONTAINER: At = At {
    runner: Some(Kind::NodeTest),
    place: Place::Container,
};

fn launch(e: &mut WorktreeEngine) {
    let Step::Start(tier) = e.scheduler.step(e.now, |ask| Some(Grant::local(ask.want))) else {
        panic!("expected a second look")
    };
    e.launch(tier, 1, || None).unwrap();
    assert!(!e.runs_first_looks());
}

/// Start just the repeat of p, even if a command is configured beside it.
fn repeat(beside: bool) -> Bed {
    let mut bed = Bed::beside(CONTAINER, "", beside);
    bed.publish();
    bed.hand_over();
    let e = &mut bed.e;
    *e.scheduler = e.config.scheduler().unwrap();
    let file = TestFileRef::new("p", "a.test.js");
    let id = e.inventory.id(&e.ledger, &file).unwrap();
    let mut work = e.work(&e.inventory, id, &file);
    (work.forced, work.second) = (true, true);
    e.scheduler.enqueue(e.now, work, Origin::Backlog);
    launch(e);
    bed
}

/// At the cut, before drive polls the answer. Control the reply ourselves so
/// a whole file can race the cut or cleanup can outlive the listing wait.
fn cut(e: &mut WorktreeEngine) -> mpsc::Sender<io::Result<Value>> {
    e.state = State::Dirty;
    let f = &mut e.flights[0];
    f.overtaken = true;
    f.barred.extend(&f.tier.files);
    f.cancel(&mut e.hosts, e.now, e.reg.cut_timeout(), false)
        .unwrap();
    let (tx, rx) = mpsc::channel();
    let reply = Reply::new(rx, Duration::from_secs(10));
    f.call = Some(Run::Native(reply, Default::default()));
    tx
}

/// A finished run, but no result for the writer on the reply turn. The
/// listing after this reply has to judge it first.
#[track_caller]
fn waits_for_proof(bed: &mut Bed, tx: mpsc::Sender<io::Result<Value>>) {
    let pass = object! {
        "remote"=>"container box",
        "end"=>"completed", "durationMs"=>1, "failure"=>Value::Null,
        "completedFiles"=>array![TestFileRef::new("p", "a.test.js").json()], "fileErrors"=>array![],
        "results"=>array![object! {
            "check"=>object! {"kind"=>"test", "project"=>"p", "testPath"=>"a.test.js", "fullName"=>"ok"},
            "outcome"=>"pass", "durationMs"=>1, "errors"=>array![], "location"=>Value::Null
        }]
    };
    tx.send(Ok(pass)).unwrap();
    bed.step(false);
    assert!(bed.flight().clean());
    assert!(bed.e.pending_run().is_none(), "retired before proof");
}

#[test]
fn an_unbarred_id_keeps_its_result_after_proof() {
    let mut bed = repeat(false);
    let tx = cut(&mut bed.e);
    // Overtaking is a scheduling decision, not a withdrawal of this ID.
    bed.e.flights[0].barred.clear();
    waits_for_proof(&mut bed, tx);
    bed.until(false, |b| b.e.pending_run().is_some());
    let batch = bed.e.pending_run().unwrap().batch;
    assert_eq!(batch.files[0].decision, Decision::Accepted);
    bed.end();
}

#[test]
fn a_barred_first_look_still_needs_proof() {
    let mut bed = Bed::new(CONTAINER, "");
    bed.run();
    assert!(bed.e.runs_first_looks());
    let tx = cut(&mut bed.e);
    waits_for_proof(&mut bed, tx);
    bed.end();
}

#[test]
fn a_cut_not_overtaken_by_an_edit_still_needs_proof() {
    let mut bed = repeat(false);
    let tx = cut(&mut bed.e);
    bed.e.flights[0].overtaken = false;
    waits_for_proof(&mut bed, tx);
    bed.end();
}

#[test]
fn a_second_configured_host_needs_the_listing_even_when_idle() {
    let mut bed = repeat(true);
    let tx = cut(&mut bed.e);
    waits_for_proof(&mut bed, tx);
    bed.end();
}

#[test]
fn a_repeat_waiting_aside_still_shares_the_listing() {
    let mut bed = repeat(false);
    let e = &mut bed.e;
    cut(e).send(Ok(report("completed", &[]))).unwrap();
    assert!(e.poll_run(&mut |_| {}).unwrap());
    // The earlier run stays open for judgment but releases its lane.
    e.flights[0].aside = true;
    e.scheduler.wait_aside(e.flights[0].tier.id);
    let queue = e.scheduler.set_aside(|_| true);
    launch(e);
    e.scheduler.take_back(queue);
    assert_eq!(e.flights.len(), 2);
    let tx = cut(e);
    waits_for_proof(&mut bed, tx);
    bed.end();
}

#[test]
fn cleanup_holds_the_listing_for_at_most_two_seconds() {
    let mut bed = repeat(false);
    let e = &mut bed.e;
    let tx = cut(e);
    let start = e.now;
    e.step(start + 1_999, 3_000).unwrap();
    assert!(e.state == State::Dirty);
    e.step(start + 2_000, 3_001).unwrap();
    assert!(e.flights[0].active());
    assert!(e.state == State::Discover, "listing still blocked");
    tx.send(Ok(report("completed", &[]))).unwrap();
    bed.end();
}
