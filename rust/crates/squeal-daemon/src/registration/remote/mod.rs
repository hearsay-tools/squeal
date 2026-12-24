//! Per-registration remembered actions. Provider waits never occupy the owner loop.
mod startup;
mod store;
use super::*;
use handle::{Command, Response};
use squeal_engine::assembly::WorktreeEngine;
use squeal_json::{JsString, Value, object};
use squeal_remote::{
    daemon_lane::DaemonRemote,
    exec_host::{ExecBeginOutcome, ExecEndOutcome},
    machine_share::SleepOutcome,
    pool_router::WalkCut,
};
pub(super) use startup::Prune;
use std::collections::VecDeque;
use store::Store;

impl Handle {
    pub fn remote(&self, payload: Value, deadline: Instant) -> io::Result<Value> {
        if !crate::socket::remote::valid(&payload) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let Response::Remote(reply) = self.send(Command::Remote(payload), deadline, false)? else {
            unreachable!()
        };
        Ok(reply)
    }
}

const NONE: &str = "this worktree's daemon has no remote lane";
type Answer = Result<Value, String>;
struct Action {
    name: String,
    id: String,
    job: Option<thread::JoinHandle<Answer>>,
    answer: Option<Answer>,
}
impl Action {
    fn poll(&mut self) {
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            self.answer = Some(
                self.job
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or_else(|_| Err("remote action failed".into())),
            );
        }
    }
    fn reply(&self) -> Value {
        let (outcome, error) = match &self.answer {
            None => (Value::Null, Value::Null),
            Some(Ok(v)) => (v.clone(), Value::Null),
            Some(Err(e)) => (Value::Null, Value::from(e)),
        };
        object! {"schemaVersion"=>1,"ok"=>true,"type"=>&self.name,"requestId"=>&self.id,"settled"=>self.answer.is_some(),"outcome"=>outcome,"error"=>error}
    }
}
#[derive(Default)]
pub(super) struct Desk {
    pub(super) exiting: Option<Arc<DaemonRemote>>,
    actions: VecDeque<Action>,
    checked_holds: bool,
    next_check: Option<Instant>,
    reconcile: Option<thread::JoinHandle<()>>,
    listing: Option<(i64, String)>,
    draining: Vec<std::sync::mpsc::Sender<()>>,
}
impl Desk {
    pub fn dispatch(
        &mut self,
        owner: &Owner,
        e: &mut WorktreeEngine,
        payload: &Value,
    ) -> io::Result<Value> {
        let name = payload["type"].as_str().unwrap();
        for a in &mut self.actions {
            a.poll()
        }
        if let Some(action) = name.strip_suffix("-status") {
            return self
                .actions
                .iter()
                .find(|a| a.name == action && payload["requestId"] == a.id.as_str())
                .map(Action::reply)
                .ok_or(io::ErrorKind::InvalidInput.into());
        }
        if self.actions.iter().filter(|a| a.job.is_some()).count() >= 8 {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        if self.actions.len() >= 128 {
            let i = self
                .actions
                .iter()
                .position(|a| a.answer.is_some())
                .unwrap();
            self.actions.remove(i);
        }
        let store = Store::new(owner);
        let mut drain = None;
        // Reconcile is also the local wrapper's hold/resume notification. Do not
        // place a remote command merely to refresh admission or drain a tier.
        if matches!(name, "exec-begin" | "exec-reconcile") {
            self.refresh(owner, e, &store, name == "exec-begin")?;
            if e.control().hold_until.is_some() && e.control().executing {
                e.cancel()?;
                let (tx, rx) = std::sync::mpsc::channel();
                self.draining.push(tx);
                drain = Some(rx);
            }
        }
        let allowed = e
            .status_view()
            .policy()
            .policy
            .get("remote")
            .is_some_and(|p| p["allowed"].as_bool() == Some(true));
        let remote = e.remote().cloned();
        let id = crate::primitives::random_hex()?;
        let p = payload.clone();
        let job = thread::Builder::new().name(name.into()).spawn(move || {
            if let Some(rx) = drain {
                rx.recv().map_err(|_| "registration stopped".to_owned())?;
            }
            run(&store, remote.as_deref(), allowed, &p)
        })?;
        let a = Action {
            name: name.into(),
            id,
            job: Some(job),
            answer: None,
        };
        let reply = a.reply();
        self.actions.push_back(a);
        Ok(reply)
    }
    /// Only a request can give it work.
    pub fn still(&self) -> bool {
        self.draining.is_empty() && self.checked_holds && self.next_check.is_none()
    }
    /// As after the first `tick` of a worktree that no command holds.
    #[cfg(test)]
    pub fn checked(&mut self) {
        self.checked_holds = true;
    }
    pub fn tick(&mut self, owner: &Owner, e: &mut WorktreeEngine) -> io::Result<()> {
        if !self.draining.is_empty() && !e.control().executing {
            for tx in self.draining.drain(..) {
                let _ = tx.send(());
            }
        }
        if !self.checked_holds || self.next_check.is_some_and(|t| t <= Instant::now()) {
            self.refresh(owner, e, &Store::new(owner), true)?;
        }
        if let Some((text, reason)) = e.listing_failure() {
            let revision = e.control().revision;
            if self.listing.as_ref() != Some(&(revision, text.clone())) {
                Store::new(owner).note(
                    &format!("runner testFiles failed: {text}"),
                    "remote-listing",
                    Some(revision),
                    reason,
                )?;
                self.listing = Some((revision, text));
            }
        }
        Ok(())
    }
    fn refresh(
        &mut self,
        owner: &Owner,
        e: &mut WorktreeEngine,
        store: &Store,
        background: bool,
    ) -> io::Result<()> {
        let holds = store.holds()?;
        let now = epoch()?;
        let until = holds.values().max().map(|t| {
            owner
                .pool
                .now()
                .saturating_add(t.saturating_sub(now).max(0) as u64)
        });
        let should_reconcile = background && (until.is_some() || self.checked_holds);
        self.checked_holds = true;
        e.hold_until(until);
        self.next_check = until.map(|_| Instant::now() + Duration::from_secs(1));
        if should_reconcile && let Some(remote) = e.remote().cloned() {
            if self.reconcile.as_ref().is_some_and(|t| !t.is_finished()) {
                self.next_check = Some(Instant::now() + Duration::from_secs(1));
                return Ok(());
            }
            if let Some(job) = self.reconcile.take() {
                job.join()
                    .map_err(|_| io::Error::other("exec reconcile failed"))?;
            }
            // Re-read inside the job: an intervening begin must not lose its lane to an old snapshot.
            let store = store.clone();
            self.reconcile = Some(thread::Builder::new().spawn(move || {
                if let Err(e) = reconcile(&store, &remote) {
                    eprintln!("exec reconcile: {e}")
                }
            })?);
        }
        Ok(())
    }
}
impl Drop for Desk {
    fn drop(&mut self) {
        self.draining.clear();
        if let Some(remote) = &self.exiting {
            remote.begin_exit();
        }
        for a in &mut self.actions {
            if let Some(job) = a.job.take() {
                let _ = job.join();
            }
        }
        if let Some(t) = self.reconcile.take() {
            let _ = t.join();
        }
    }
}
fn reconcile(store: &Store, remote: &DaemonRemote) -> io::Result<()> {
    let live = store.holds()?.into_keys().collect();
    remote.exec_reconcile(&live);
    Ok(())
}
fn run(store: &Store, remote: Option<&DaemonRemote>, allowed: bool, p: &Value) -> Answer {
    let token = || p["token"].as_js_str().unwrap().clone();
    match p["type"].as_str().unwrap() {
        "exec-begin" => begin(store, remote, allowed, token()),
        "exec-end" => match remote.map_or_else(
            || ExecEndOutcome::None(NONE.into()),
            |r| r.exec_end(token()),
        ) {
            // The provider reports a JS number, but the desk validates the
            // integer wire shape before JSON serialization can normalize it.
            ExecEndOutcome::Swept(n)
                if n >= 0.0 && n.fract() == 0.0 && n <= squeal_json::MAX_SAFE_INTEGER as f64 =>
            {
                Ok(object! {"kind"=>"swept","deleted"=>n as i64})
            }
            ExecEndOutcome::Swept(_) => Err("invalid remote sweep count".into()),
            other => Ok(other.json()),
        },
        "remote-sleep" => Ok(sleep(match remote {
            Some(r) => r.sleep_remote().map_err(|e| e.to_string())?,
            None => SleepOutcome::None(NONE.into()),
        })),
        action => {
            if let Some(r) = remote {
                if action == "exec-reconcile" {
                    reconcile(store, r).map_err(|e| e.to_string())?;
                } else {
                    reach(r)?
                }
            }
            Ok(object! {"kind"=>"done"})
        }
    }
}
/// This job thread, never the owner, waits out a `whenFull: "wait"` walk
/// (032-431); exit ends the wait. A walk that ended with no pool answers why,
/// as the owner's wake did before it stopped waiting. Never starts a walk.
fn reach(r: &DaemonRemote) -> Result<(), String> {
    if r.waits_for_lease() {
        match r.settled_cut() {
            Some(WalkCut::Unbound(why)) => return Err(format!("remote {why}")),
            Some(WalkCut::Ended) => return Err("remote stopped".into()),
            _ => (),
        }
    }
    r.reach_now();
    Ok(())
}
fn begin(store: &Store, remote: Option<&DaemonRemote>, allowed: bool, token: JsString) -> Answer {
    if !store
        .holds()
        .map_err(|e| e.to_string())?
        .contains_key(&token)
    {
        return Err(format!(
            "no squeal hold of token {token} holds this worktree"
        ));
    }
    if !allowed {
        return Ok(ExecBeginOutcome::Local(
            "remote lanes are forbidden here (remote.allowed: false)".into(),
        )
        .json());
    }
    let Some(remote) = remote else {
        return Ok(ExecBeginOutcome::Local(NONE.into()).json());
    };
    let answer = remote
        .exec_begin(token.clone())
        .map_err(|e| e.to_string())?;
    if let ExecBeginOutcome::Remote(placement) = &answer {
        match store.place(token.clone(), placement.machine_id.clone()) {
            Ok(true) => (),
            Ok(false) => {
                remote.exec_end(token.clone());
                reconcile(store, remote).map_err(|e| e.to_string())?;
                return Err(format!(
                    "the hold of token {token} ended while its command was placed"
                ));
            }
            Err(e) => {
                remote.exec_end(token);
                return Ok(ExecBeginOutcome::Refused(
                    format!("could not record remote placement on the hold: {e}").into(),
                )
                .json());
            }
        }
    }
    Ok(answer.json())
}
fn sleep(answer: SleepOutcome) -> Value {
    match answer {
        SleepOutcome::None(reason) => object! {"kind"=>"none","reason"=>reason},
        SleepOutcome::AlwaysOn { provider, machine } => {
            object! {"kind"=>"always-on","provider"=>provider,"machine"=>machine}
        }
        SleepOutcome::Busy {
            provider,
            machine,
            reason,
        } => object! {"kind"=>"busy","provider"=>provider,"machine"=>machine,"reason"=>reason},
        SleepOutcome::Slept { provider, machine } => {
            object! {"kind"=>"slept","provider"=>provider,"machine"=>machine}
        }
    }
}
