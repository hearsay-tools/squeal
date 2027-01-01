//! What the engine asks of a host for one run, from its start to its end.
use super::bed::*;
use crate::assembly::{
    host::{Reply, Run, facts::*},
    *,
};
use squeal_policy::Kind;
use std::sync::mpsc;

#[test]
fn evidence_and_host_logs() {
    each(|at| {
        let mut bed = Bed::new(at, "");
        bed.run();
        let (f, facts) = (bed.flight(), at.place.facts());
        assert_eq!(f.routed, facts.evidence == Evidence::PerFile, "{at:?}");
        let own = f.logs.writer() != f.logs.path;
        assert_eq!(own, facts.host_logs, "{at:?}");
        bed.end();
    });
}

#[test]
fn startup_reads() {
    each(|at| {
        for (observe, there) in [(false, false), (true, false), (true, true)] {
            let more = format!(r#""observe":{{"runtimeInputs":{observe}}},"#);
            let mut bed = Bed::new(at, &more);
            bed.e.require_claims();
            bed.run();
            // A guest has its own copy of the worktree, so of its run no `.git`
            // and no folder is noted here (032-1073). Ask it as for a run here.
            let f = &mut bed.e.flights[0];
            f.routed = there;
            let sequence = f.sequence;
            bed.e.send_prepared(sequence, true).unwrap();
            let answer = match (at.runner, at.place) {
                (_, Place::Container) | (Some(Kind::Pytest), _) => StartupReads::Always,
                (Some(Kind::Vitest | Kind::Jest), _) => StartupReads::Observed,
                (Some(Kind::NodeTest) | None, _) => StartupReads::Never,
            };
            // The line asks the project, which is never on a machine.
            assert_eq!(at.startup_reads(), answer, "{at:?}");
            let expected =
                answer == StartupReads::Always || answer == StartupReads::Observed && observe;
            let f = bed.flight();
            assert!(f.call.is_some(), "{at:?}");
            assert_eq!(f.launch.is_some(), expected, "{at:?}, {observe}");
            let elsewhere = f.launch.as_ref().map(|launch| launch.elsewhere());
            assert_eq!(elsewhere, expected.then_some(there), "{at:?}, {observe}");
            bed.e.flights[0].routed = routed(at);
            bed.end();
        }
    });
}

/// A pass of slow tests has a session of its own.
#[test]
fn separate_pass() {
    each(|at| {
        let mut bed = Bed::new(at, r#""slow":{"include":["a.test.js"]},"#);
        bed.run();
        let own = bed.flight().owned.is_some();
        // Here and on a machine.
        let vitest = at.runner == Some(Kind::Vitest);
        assert_eq!(own, vitest, "{at:?}");
        if let Some(kind) = at.runner {
            assert_eq!(runner(kind).separate_pass, vitest, "{at:?}");
        }
        bed.end();
    });
}

/// Only a Vitest session here holds a second fast run, and each of the two
/// knows of the other.
#[test]
fn two_fast_runs_of_a_part() {
    each(|at| {
        let mut bed = Bed::new(at, "");
        // Neither is sent before its claim, so neither can end meanwhile.
        bed.e.require_claims();
        bed.run();
        let e = &mut bed.e;
        // Only Vitest's lane would get the second one from the scheduler that
        // knows of the first.
        *e.scheduler = e.config.scheduler().unwrap();
        let (id, file) = e.inventory.files(&e.ledger).next().unwrap();
        let work = e.work(&e.inventory, id, &file);
        let origin = squeal_scheduler::Origin::Backlog;
        e.scheduler.enqueue(e.now, work, origin);
        let grant = |ask: squeal_scheduler::Ask| Some(squeal_scheduler::Grant::local(ask.want));
        let squeal_scheduler::Step::Start(tier) = e.scheduler.step(e.now, grant) else {
            panic!("{at:?}")
        };
        e.launch(tier, 1, || None).unwrap();
        let seen: Vec<_> = e.flights.iter().map(|f| f.paired_batch).collect();
        let pair = at.runner == Some(Kind::Vitest) && at.place == Place::JsHere;
        assert_eq!(seen, [pair, pair], "{at:?}");
        bed.end();
    });
}

#[test]
fn cancel() {
    each(|at| {
        let mut bed = Bed::new(at, "");
        bed.run();
        let any = bed.e.cancel_with(CancelCause::Yield).is_ok();
        // One cut for each run, so the refused one leaves it as it was.
        let seen = if any {
            assert_eq!(bed.flight().delivered(), None);
            bed.until(true, |b| b.flight().delivered().is_some());
            assert_eq!(bed.flight().delivered(), Some(CancelCause::Yield));
            Cancel::AnyCause
        } else {
            assert!(bed.e.cancel_with(CancelCause::Stop).unwrap(), "{at:?}");
            match bed.flight().delivered() {
                Some(CancelCause::Stop) => Cancel::Stop,
                _ => Cancel::StopHandedOff,
            }
        };
        assert_eq!(seen, at.place.facts().cancel, "{at:?}");
        let jest = at.runner == Some(Kind::Jest) && at.place == Place::JsHere;
        assert_eq!(at.cut_ends_worker(), jest, "{at:?}");
        bed.end();
    });
}

/// The run's answer, as if its host had just given it.
fn answer(bed: &mut Bed, report: Value) {
    let (tx, rx) = mpsc::channel();
    tx.send(Ok(report)).unwrap();
    let f = bed.e.flights.iter_mut().find(|f| f.part == 0).unwrap();
    let reply = Reply::new(rx, Duration::from_secs(5));
    f.call = Some(Run::Native(reply, Default::default()));
}

#[test]
fn records_empty_crash() {
    each(|at| {
        let mut bed = Bed::new(at, "");
        bed.run();
        answer(&mut bed, report("crashed", &[]));
        assert!(bed.e.poll_run(&mut |_| {}).unwrap(), "{at:?}");
        let records = bed.e.can_record_empty_crash();
        assert_eq!(records, at.place.facts().records_empty_crash, "{at:?}");
        bed.end();
    });
}

#[test]
fn producer_proof() {
    each(|at| {
        let mut bed = Bed::new(at, "");
        bed.run();
        answer(&mut bed, report("completed", &["a.test.js"]));
        bed.e.poll_run(&mut |_| {}).unwrap();
        let f = bed.flight();
        assert!(f.call.is_none() && f.clean(), "{at:?}");
        let seen = if f.active() {
            ProducerProof::Session // It is asked before the run counts as ended.
        } else if !bed.e.producer_ready().unwrap() {
            ProducerProof::PerRun
        } else if bed.flight().routed {
            ProducerProof::Lane
        } else {
            ProducerProof::None
        };
        assert_eq!(seen, at.place.facts().producer_proof, "{at:?}");
        bed.end();
    });
}
