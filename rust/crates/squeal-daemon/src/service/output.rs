//! No error strings, environment, check names or diagnostic text on this path.
use crate::{
    registration::{
        Observation,
        projection::{Counts, File, Projected},
    },
    socket::Reply,
    writer::Stats,
};
use squeal_json::{Value, object};
use squeal_scheduler::Phase;

pub(super) fn observation(o: Observation) -> Value {
    let mut row = object! {
        "atMs"=>o.at_ms as i64,"revision"=>o.revision,"ready"=>o.ready,"quiet"=>o.quiet,
        "running"=>o.running,"executing"=>o.executing,"pending"=>o.pending,
        "conflict"=>o.conflict,"held"=>o.hold_until.is_some(),"fileCount"=>o.files as i64,
        "hosts"=>o.hosts as i64,"events"=>o.events as i64,"problem"=>o.problem,
        "lastLoss"=>o.last_loss,"idleDue"=>o.idle_due,"unsatisfiable"=>o.unsatisfiable.is_some(),
        "notifications"=>o.notifications as i64,"latest"=>o.latest,
        "coverage"=>object!{"helpers"=>o.coverage.helpers as i64,"pending"=>o.coverage.pending,"commits"=>o.coverage.commits as i64,"drops"=>o.coverage.drops as i64},
        "code"=>o.analysis[0].projection(),"lint"=>o.analysis[1].projection(),
    };
    if o.awaiting_install
        && let Value::Object(r) = &mut row
    {
        r.insert("awaitingInstall", true);
    }
    if o.withdrawals > 0
        && let Value::Object(r) = &mut row
    {
        r.insert("withdrawals", o.withdrawals as i64);
    }
    if o.edit_seq > 0
        && let Value::Object(r) = &mut row
    {
        r.insert("editSeq", o.edit_seq);
    }
    // Only when set (003-52): prior clients and frame sizes stay as they were.
    if o.failed_runners > 0
        && let Value::Object(row) = &mut row
    {
        row.insert("failedRunners", o.failed_runners as i64);
        row.insert("failedRetrying", o.retrying);
    }
    // 032-1267: nobody has compared the files since, or not for a second.
    // 032-1344: CI's results can still come from the first take.
    let rare = [
        ("lookFailed", o.look_failed),
        ("stuck", o.stuck),
        ("taking", o.taking),
    ];
    for (key, set) in rare {
        if set && let Value::Object(row) = &mut row {
            row.insert(key, true);
        }
    }
    // Until it is 0, a result can be one of other imports (032-1425).
    if o.unconfirmed > 0
        && let Value::Object(row) = &mut row
    {
        row.insert("unconfirmed", o.unconfirmed as i64);
        row.insert("walksTaken", o.walks_taken as i64);
    }
    // As rare (032-1085).
    if o.missed
        && let Value::Object(row) = &mut row
    {
        row.insert("missed", true);
    }
    if let (Some(rest), Value::Object(row)) = (o.rest, &mut row) {
        row.insert("rest", rest);
    }
    row
}
fn known(k: Counts) -> Value {
    let mut row = object! {"runId"=>k.run_id,"revision"=>k.revision,"recordedAt"=>k.recorded_at,
    "pass"=>k.pass,"fail"=>k.fail,"skip"=>k.skip,"unknown"=>k.unknown};
    if k.unsaved
        && let Value::Object(o) = &mut row
    {
        o.insert("unsaved", true);
        if k.stands {
            o.insert("stands", true);
        }
    }
    row
}
fn file(f: File) -> Value {
    let phase = f.phase.map(|p| match p {
        Phase::Queued => "queued",
        Phase::Running(_) => "running",
        Phase::Settled => "settled",
        Phase::Unknown => "unknown",
    });
    let folder = f.awaits_folder;
    let (awaits, rests, again) = (f.awaits_moment, f.rests, f.looks_again);
    let unconfirmed = f.unconfirmed;
    let mut row = object! {"project"=>f.project,"path"=>f.path,"key"=>f.key,"current"=>f.current,"phase"=>phase,"known"=>f.known.map(known)};
    // Only when set: prior clients and frame sizes stay as they were.
    if let Some((edit, lane, request)) = f.edit
        && let Value::Object(o) = &mut row
    {
        let mut moves = squeal_json::array![edit.first, edit.last, edit.closed, lane, request];
        if let Some(prior) = edit.prior
            && let Value::Array(values) = &mut moves
        {
            values.push(prior.dropped_through.into());
            values.extend(prior.spans.iter().map(|span| Value::from(span.as_slice())));
        }
        o.insert("edit", moves);
    }
    if awaits && let Value::Object(o) = &mut row {
        o.insert("awaitsMoment", true);
        if f.moment_pending {
            o.insert("momentPending", true);
        }
    }
    if rests && let Value::Object(o) = &mut row {
        o.insert("rests", true);
    }
    if again && let Value::Object(o) = &mut row {
        o.insert("looksAgain", true);
    }
    if let (Some(folder), Value::Object(o)) = (folder, &mut row) {
        o.insert("awaitsFolder", folder);
    }
    if unconfirmed && let Value::Object(o) = &mut row {
        o.insert("unconfirmed", true);
    }
    row
}
pub(super) fn snapshot(id: &str, fresh: bool, s: Projected) -> Reply {
    let (files, pids) = if let Some(detail) = s.detail.transpose()? {
        let files = detail.files.into_iter().map(file).collect::<Vec<_>>();
        (Some(files), Some(detail.hosts))
    } else {
        (None, None)
    };
    Ok(
        object! {"registration"=>id,"fresh"=>fresh,"observation"=>observation(s.observation),"hostPids"=>pids,"files"=>files},
    )
}

pub(super) fn writer(w: Stats) -> Value {
    object! {
        "committedChanges"=>w.committed_changes as i64,"maxHoldUs"=>w.max_hold.as_micros() as i64,
        "holdsOver250ms"=>w.holds_over_250ms as i64,
        "writeMaxHoldUs"=>w.write_max_hold.as_micros() as i64,
        "writeHoldsOver250ms"=>w.write_holds_over_250ms as i64,
        "recentHolds"=>w.recent_holds.iter().map(|h| object!{
            "kind"=>h.kind,"root"=>h.root.as_ref(),"mode"=>h.mode,"holdUs"=>h.duration.as_micros() as i64,
            "changes"=>h.changes as i64,"rollback"=>h.rollback
        }).collect::<Vec<_>>(),
        "submitted"=>w.submitted as i64,"commits"=>w.commits as i64,
        "failures"=>w.failures as i64,"ambiguous"=>w.ambiguous as i64,"full"=>w.full as i64,
        "fences"=>w.fences as i64,"waitUs"=>w.wait.as_micros() as i64,
        "busyUs"=>w.busy.as_micros() as i64,"busyAttempts"=>w.busy_attempts as i64,
        "shrinks"=>w.shrinks as i64,"checkpointBusy"=>w.checkpoint_busy as i64,
        "maintenanceErrors"=>w.maintenance_errors as i64,"depth"=>w.depth as i64,
        "peakDepth"=>w.peak_depth as i64,"active"=>w.active,"idle"=>w.idle,"closed"=>w.closed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{registration::projection::project, socket::Refusal};
    use squeal_engine::{
        assembly::FileView,
        outcomes::{Check, Known, Outcome, Provenance, State},
    };

    #[test]
    fn write_holds_count_immediate_noops_but_not_deferred_reads() {
        use crate::{
            scratch::Scratch,
            writer::{Completion, Job, Priority, Writers},
        };
        use std::time::{Duration, Instant};
        let tmp = super::super::faults::repo::repo();
        let root = tmp.path().join("repo").canonicalize().unwrap();
        let scratch = Scratch::initialize(&root).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let main = writers.writer(squeal_store::StoreKind::Main);
        let job = || {
            Job::new("root", Priority::Ledger, |tx| {
                tx.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))?;
                std::thread::sleep(Duration::from_millis(270));
                Ok(())
            })
        };
        let hold = |job| {
            let end = Instant::now() + Duration::from_secs(5);
            assert!(matches!(
                main.submit(job).unwrap().wait_until(end),
                Completion::Committed(())
            ));
            writer(main.stats())
        };
        let read = hold(job().deferred());
        assert_eq!(read["holdsOver250ms"], 1);
        assert!(read["maxHoldUs"].as_i64().unwrap() > 250_000);
        assert_eq!(read["writeHoldsOver250ms"], 0);
        assert_eq!(read["writeMaxHoldUs"], 0);
        let write = hold(job());
        assert_eq!(write["committedChanges"], 0);
        assert_eq!(write["holdsOver250ms"], 2);
        assert_eq!(write["writeHoldsOver250ms"], 1);
        assert!(write["writeMaxHoldUs"].as_i64().unwrap() > 250_000);
        assert_eq!(
            write["writeMaxHoldUs"],
            write["recentHolds"].as_array().unwrap()[1]["holdUs"]
        );
    }

    #[test]
    fn mixed_history_bytes() {
        let history = Known {
            key: None,
            run: Provenance {
                worktree: "wt".into(),
                run_id: "run".into(),
                revision: 3,
                commit: None,
                dirty: true,
            },
            recorded_at: 4,
            seen_at: Some("new".into()),
            remote: None,
            states: [
                Outcome::Fail,
                Outcome::Pass,
                Outcome::Fail,
                Outcome::Skip,
                Outcome::Unknown,
            ]
            .into_iter()
            .enumerate()
            .map(|(i, outcome)| State {
                check: if i == 0 {
                    Check::File
                } else {
                    Check::Test(i.to_string().into())
                },
                outcome,
                duration_ms: None,
                location: None,
                summary: Some("not for service".into()),
                fingerprint: None,
            })
            .collect(),
        };
        let row = FileView {
            edit: None,
            project: "app",
            path: "é\".mjs",
            key: "new",
            current: false,
            phase: Some(Phase::Unknown),
            queued: false,
            known: Some(&history),
            awaits_moment: false,
            moment_pending: false,
            rests: true,
            looks_again: false,
            awaits_folder: None,
            unconfirmed: false,
        };
        let mut detail = project(1, 0, || std::iter::once(row), std::iter::empty).unwrap();
        assert_eq!(
            squeal_json::to_string(&file(detail.files.remove(0))),
            r#"{"project":"app","path":"é\".mjs","key":"new","current":false,"phase":"unknown","known":{"runId":"run","revision":3,"recordedAt":4,"pass":1,"fail":2,"skip":1,"unknown":1,"unsaved":true,"stands":true},"rests":true}"#
        );
        let waiting = File {
            edit: None,
            project: "app".into(),
            path: "m.mjs".into(),
            key: "k".into(),
            current: false,
            phase: Some(Phase::Queued),
            awaits_moment: true,
            moment_pending: false,
            rests: false,
            looks_again: true,
            awaits_folder: Some("dist".into()),
            unconfirmed: true,
            known: None,
        };
        assert_eq!(
            squeal_json::to_string(&file(waiting)),
            r#"{"project":"app","path":"m.mjs","key":"k","current":false,"phase":"queued","known":null,"awaitsMoment":true,"looksAgain":true,"awaitsFolder":"dist","unconfirmed":true}"#
        );
    }

    #[test]
    fn compact_quiet_and_refusal_are_distinct() {
        let observation = Observation {
            edit_seq: 0,
            withdrawals: 0,
            awaiting_install: false,
            at_ms: 10,
            revision: 5,
            ready: true,
            first: false,
            stands: false,
            quiet: true,
            missed: false,
            rest: None,
            running: false,
            executing: false,
            pending: false,
            conflict: false,
            hold_until: None,
            files: 2049,
            hosts: 0,
            events: 0,
            problem: false,
            last_loss: false,
            idle_due: false,
            failed_runners: 0,
            look_failed: false,
            stuck: false,
            retrying: false,
            taking: false,
            unconfirmed: 0,
            walks_taken: 0,
            unsatisfiable: None,
            analysis: Default::default(),
            coverage: Default::default(),
            notifications: 1,
            latest: Some((1, 4)),
        };
        let render = |detail| {
            snapshot(
                "id",
                false,
                Projected {
                    observation,
                    detail,
                },
            )
        };
        assert_eq!(
            squeal_json::to_string(&render(None).unwrap()),
            r#"{"registration":"id","fresh":false,"observation":{"atMs":10,"revision":5,"ready":true,"quiet":true,"running":false,"executing":false,"pending":false,"conflict":false,"held":false,"fileCount":2049,"hosts":0,"events":0,"problem":false,"lastLoss":false,"idleDue":false,"unsatisfiable":false,"notifications":1,"latest":[1,4],"coverage":{"helpers":0,"pending":false,"commits":0,"drops":0},"code":{"revision":null,"pending":false,"problem":false,"fail":0,"unknown":0,"wakeAt":null},"lint":{"revision":null,"pending":false,"problem":false,"fail":0,"unknown":0,"wakeAt":null}},"hostPids":null,"files":null}"#
        );
        assert_eq!(render(Some(Err(Refusal::TooLarge))), Err(Refusal::TooLarge));
    }
}
