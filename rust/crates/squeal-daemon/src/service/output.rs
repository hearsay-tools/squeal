//! No error strings, environment, check names or diagnostic text on this path.
use crate::{
    registration::{Observation, Snapshot},
    socket::{Refusal, Reply},
    writer::Stats,
};
use squeal_engine::{
    assembly::FileStatus,
    outcomes::{Known, Outcome},
};
use squeal_json::{Value, object};
use squeal_scheduler::Phase;

pub(super) fn observation(o: Observation) -> Value {
    object! {
        "atMs"=>o.at_ms as i64,"revision"=>o.revision,"ready"=>o.ready,"quiet"=>o.quiet,
        "running"=>o.running,"executing"=>o.executing,"pending"=>o.pending,
        "conflict"=>o.conflict,"held"=>o.hold_until.is_some(),"fileCount"=>o.files as i64,
        "hosts"=>o.hosts as i64,"events"=>o.events as i64,"problem"=>o.problem,
        "lastLoss"=>o.last_loss,"idleDue"=>o.idle_due,"unsatisfiable"=>o.unsatisfiable.is_some(),
        "notifications"=>o.notifications as i64,"latest"=>o.latest,
    }
}
fn known(k: Known) -> Value {
    let (mut pass, mut fail, mut skip, mut unknown) = (0, 0, 0, 0);
    for s in k.states {
        match s.outcome {
            Outcome::Pass => pass += 1,
            Outcome::Fail => fail += 1,
            Outcome::Skip => skip += 1,
            Outcome::Unknown => unknown += 1,
        }
    }
    object! {"runId"=>k.run.run_id,"revision"=>k.run.revision,"recordedAt"=>k.recorded_at,
    "pass"=>pass,"fail"=>fail,"skip"=>skip,"unknown"=>unknown}
}
fn file(f: FileStatus) -> Value {
    let phase = f.phase.map(|p| match p {
        Phase::Queued => "queued",
        Phase::Running(_) => "running",
        Phase::Settled => "settled",
        Phase::Unknown => "unknown",
    });
    object! {"project"=>f.file.project,"path"=>f.file.path,"key"=>f.key,"current"=>f.current,"phase"=>phase,"known"=>f.known.map(known)}
}
pub(super) fn snapshot(id: &str, fresh: bool, s: Snapshot) -> Reply {
    let (files, pids) = if let Some(detail) = s.detail {
        // Bound the projection before allocating JSON. Transport additionally
        // enforces encoded size (including escapes) and container counts.
        if detail.files.len() > 2048 || detail.hosts.len() > 2048 {
            return Err(Refusal::TooLarge);
        }
        let mut budget: usize = 1024 * 1024;
        let mut files = Vec::with_capacity(detail.files.len());
        for f in detail.files {
            let bytes = f.file.project.len()
                + f.file.path.len()
                + f.key.len()
                + f.known.as_ref().map_or(0, |k| k.run.run_id.len());
            budget = budget.checked_sub(bytes).ok_or(Refusal::TooLarge)?;
            files.push(file(f));
        }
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
        "submitted"=>w.submitted as i64,"commits"=>w.commits as i64,
        "failures"=>w.failures as i64,"ambiguous"=>w.ambiguous as i64,"full"=>w.full as i64,
        "fences"=>w.fences as i64,"waitUs"=>w.wait.as_micros() as i64,
        "busyUs"=>w.busy.as_micros() as i64,"busyAttempts"=>w.busy_attempts as i64,
        "shrinks"=>w.shrinks as i64,"checkpointBusy"=>w.checkpoint_busy as i64,
        "maintenanceErrors"=>w.maintenance_errors as i64,"depth"=>w.depth as i64,
        "peakDepth"=>w.peak_depth as i64,"active"=>w.active,"idle"=>w.idle,"closed"=>w.closed,
    }
}
