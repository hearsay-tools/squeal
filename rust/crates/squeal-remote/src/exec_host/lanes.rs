//! One active command per tree from reach through close. Never hold the
//! reservation mutex over a provider operation or a runner-host request.
use super::*;
use crate::{
    connect::{Error, Logger},
    provider::RemotePlaces,
    settings::WhenLost,
};
use std::{
    collections::HashSet,
    sync::{Condvar, Mutex, MutexGuard},
};

pub struct Reached {
    pub machine_id: JsString,
    pub ssh: SshTarget,
    pub places: RemotePlaces,
    pub has_git_repository: bool,
}
/// Slice 9.5c supplies the machine lifecycle. Busy/idle and token snapshots
/// are bookkeeping only. `serial` shares the lane host startup gate.
pub trait MachineShare: Send + Sync {
    fn reach(&self) -> Result<Reached>;
    fn refresh_git(&self) -> Result<()>;
    fn serial(&self) -> Result<MutexGuard<'_, ()>>;
    fn exec_busy(&self, token: &JsString);
    fn exec_idle(&self, token: &JsString);
    fn exec_tokens(&self) -> Vec<JsString>;
}

enum Phase {
    Opening,
    Open(Box<ExecTree>),
    Closing,
}
struct Lane {
    token: JsString,
    generation: Arc<()>,
    phase: Phase,
}
type Open = dyn Fn(&Reached) -> Result<ExecTree> + Send + Sync;
pub struct ExecLanes {
    share: Arc<dyn MachineShare>,
    pool: Option<JsString>,
    when_lost: Box<dyn Fn() -> WhenLost + Send + Sync>,
    open: Box<Open>,
    log: Logger,
    active: Mutex<Option<Lane>>,
    opened: Condvar,
}

fn text(parts: &[&JsString]) -> JsString {
    let mut out = JsString::new();
    for part in parts {
        out.push_js(part)
    }
    out
}
fn message(error: Error) -> JsString {
    match error {
        Error::RemoteRefusal(s) | Error::Rejected(s) | Error::Lost { reason: s, .. } => s,
        Error::Other(s) => s.into(),
    }
}
fn named(token: &JsString, tail: &str) -> JsString {
    text(&[&"squeal exec ".into(), token, &tail.into()])
}

impl ExecLanes {
    pub fn new(
        share: Arc<dyn MachineShare>,
        pool: Option<JsString>,
        when_lost: impl Fn() -> WhenLost + Send + Sync + 'static,
        open: impl Fn(&Reached) -> Result<ExecTree> + Send + Sync + 'static,
        log: Logger,
    ) -> Self {
        Self {
            share,
            pool,
            when_lost: Box::new(when_lost),
            open: Box::new(open),
            log,
            active: Mutex::new(None),
            opened: Condvar::new(),
        }
    }
    fn line(&self, token: &JsString, body: &JsString) {
        (self.log)(&text(&[&named(token, ": "), body]))
    }
    fn place(&self, generation: &Arc<()>) -> Result<(Placement, ExecTree)> {
        let reached = self.share.reach()?;
        if reached.has_git_repository {
            self.share.refresh_git()?;
        }
        let ssh = wire_target(&reached.ssh)?;
        let _guard = self.share.serial()?;
        // A dropped request may have been queued behind the next owner.
        if !self
            .active
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|l| Arc::ptr_eq(&l.generation, generation))
        {
            return Err("hold ended".into());
        }
        let tree = (self.open)(&reached)?;
        let placement = Placement {
            machine_id: reached.machine_id,
            pool: self.pool.clone(),
            ssh,
            tree_root: tree.tree_root.clone(),
            env_path: tree.env_path.clone(),
            node_version: tree.node_version.clone(),
            platform: tree.platform.clone(),
        };
        Ok((placement, tree))
    }
    pub fn begin(&self, token: impl Into<JsString>) -> Result<ExecBeginOutcome> {
        let token = token.into();
        let generation = Arc::new(());
        {
            let mut active = self.active.lock().unwrap();
            if let Some(lane) = &*active {
                if token == lane.token {
                    return Err(Error::Rejected(named(&token, " has begun already")));
                }
                let why = text(&[
                    &"another squeal exec (".into(),
                    &lane.token,
                    &") is already running on the remote tree".into(),
                ]);
                drop(active);
                self.line(&token, &text(&[&"refused (".into(), &why, &")".into()]));
                return Ok(ExecBeginOutcome::Refused(why));
            }
            self.share.exec_busy(&token);
            *active = Some(Lane {
                token: token.clone(),
                generation: generation.clone(),
                phase: Phase::Opening,
            });
        }
        let placed = self.place(&generation);
        let mut active = self.active.lock().unwrap();
        let current = active
            .as_mut()
            .filter(|l| Arc::ptr_eq(&l.generation, &generation));
        let why = match (current, placed) {
            (Some(lane), Ok((p, tree))) => {
                lane.phase = Phase::Open(Box::new(tree));
                self.opened.notify_all();
                drop(active);
                self.line(
                    &token,
                    &text(&[&"on remote machine ".into(), &p.machine_id]),
                );
                return Ok(ExecBeginOutcome::Remote(Box::new(p)));
            }
            (Some(_), Err(e)) => {
                self.share.exec_idle(&token);
                active.take();
                self.opened.notify_all();
                drop(active);
                message(e)
            }
            (None, result) => {
                drop(active);
                if let Ok((_, tree)) = result {
                    let _ = tree.close();
                }
                text(&[
                    &"the hold of ".into(),
                    &named(&token, " ended while its tree was prepared"),
                ])
            }
        };
        let reason = text(&[
            &"remote ".into(),
            self.pool.as_ref().unwrap_or(&"lane".into()),
            &" cannot take the command: ".into(),
            &why,
        ]);
        self.line(&token, &reason);
        Ok(match (self.when_lost)() {
            WhenLost::Local => ExecBeginOutcome::Local(reason),
            WhenLost::NotRun => ExecBeginOutcome::Refused(reason),
        })
    }
    pub fn end(&self, token: impl Into<JsString>) -> ExecEndOutcome {
        let token = token.into();
        let mut active = self.active.lock().unwrap();
        let Some(lane) = active.as_ref().filter(|l| l.token == token) else {
            self.share.exec_idle(&token);
            return ExecEndOutcome::None(text(&[
                &"no ".into(),
                &named(&token, " is on the remote machine"),
            ]));
        };
        let generation = lane.generation.clone();
        let same = |l: &Lane| Arc::ptr_eq(&l.generation, &generation);
        while active
            .as_ref()
            .is_some_and(|l| same(l) && matches!(l.phase, Phase::Opening))
        {
            active = self.opened.wait(active).unwrap();
        }
        let Some(Phase::Open(tree)) = active
            .as_mut()
            .filter(|l| same(l))
            .map(|l| std::mem::replace(&mut l.phase, Phase::Closing))
        else {
            return ExecEndOutcome::None(named(&token, " never reached its tree"));
        };
        drop(active);
        let result = match tree.sweep() {
            Ok(deleted) => ExecEndOutcome::Swept(deleted),
            Err(e) => {
                let why = message(e);
                self.line(
                    &token,
                    &text(&[&"the tree was not swept, left dirty: ".into(), &why]),
                );
                ExecEndOutcome::SweepFailed(why)
            }
        };
        let _ = tree.close();
        let mut active = self.active.lock().unwrap();
        active.take();
        self.share.exec_idle(&token);
        result
    }
    pub fn reconcile(&self, live: &HashSet<JsString>) {
        let mut active = self.active.lock().unwrap();
        let mut gone = self.share.exec_tokens();
        if let Some(l) = &*active
            && !gone.contains(&l.token)
        {
            gone.push(l.token.clone());
        }
        gone.retain(|t| {
            !live.contains(t)
                && !active
                    .as_ref()
                    .is_some_and(|l| l.token == *t && matches!(l.phase, Phase::Closing))
        });
        let mut closing = None;
        for token in &gone {
            if active.as_ref().is_some_and(|l| l.token == *token) {
                closing = active.take();
                self.opened.notify_all();
            }
            self.share.exec_idle(token);
        }
        drop(active);
        for token in gone {
            self.line(
                &token,
                &"its hold ended; its tree is left dirty for the next attach".into(),
            );
        }
        if let Some(Lane {
            phase: Phase::Open(tree),
            ..
        }) = closing
        {
            let _ = tree.close();
        }
    }
}

// A detached lane may outlive its consumer, but the machine must not stay
// pinned. As for a vanished hold, leave dirty recovery to the next attach.
impl Drop for ExecLanes {
    fn drop(&mut self) {
        if let Ok(active) = self.active.get_mut()
            && let Some(lane) = active.take()
        {
            drop(lane.phase);
            self.share.exec_idle(&lane.token);
        }
    }
}
