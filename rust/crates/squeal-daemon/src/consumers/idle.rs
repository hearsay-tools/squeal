//! Pre-admission hint only. No owner, heartbeat, or receipt is consulted here.
use super::TurnStamp;
use crate::{hook_read, scratch::Scratch, settlement, socket::Refusal, test_news, writer};
use rusqlite::{Error, Transaction};
use squeal_hooks::{
    Action, Event, Harness, Hook,
    news::{self, CheckId, TempRoots},
    stop::{self, IdleAction, IdleWait},
};
use squeal_json::JsString;
use squeal_policy::LoadedPolicy;
use squeal_store::{
    StoreKind,
    layout::worktree_id_of_real_path,
    repos::{PendingPhase, test_file_id},
};
use std::{
    ops::ControlFlow::{self, Break, Continue},
    path::Path,
    sync::LazyLock,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

impl TurnStamp {
    /// One registered Claude Wait poll after the caller found no service.
    /// Keep the waiter lock, this original stamp, policy, Prepare and monotonic
    /// news cutoff (excluding the final 2 s). Re-select the owner every poll.
    /// Break(()) requests immediate guarded reobservation, **not** a decision:
    /// even a timeout needs real admission. Never replay a failed admission.
    pub fn select_history_idle(
        &self,
        scratch: &Scratch,
        root: &Path,
        policy: &LoadedPolicy,
        hook: &Hook,
        news_by: Instant,
    ) -> Result<ControlFlow<(), Duration>, Refusal> {
        let anchor = Instant::now();
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Refusal::Failed)?
            .as_millis();
        let at = u64::try_from(at).map_err(|_| Refusal::Failed)?;
        let Action::Prepare(p) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        let Event::Wait { timeout_ms } = p.event else {
            return Err(Refusal::Invalid);
        };
        hook.encode()?;
        let pin = self.consumer();
        let id = pin.key().identity();
        if hook.harness != Harness::ClaudeCode
            || hook.agent != "main"
            || hook.agent != id.agent_id.as_str()
            || hook.session != id.session_id.as_str()
            || p.generation.as_ref().is_some_and(|g| g != pin.generation())
            || worktree_id_of_real_path(root.to_str().ok_or(Refusal::Invalid)?) != id.worktree_id
        {
            return Err(Refusal::Conflict);
        }
        scratch.validate_root(root).map_err(|_| Refusal::Invalid)?;
        let started = u64::try_from(p.started_ms)
            .map_err(|_| Refusal::Invalid)?
            .min(at);
        let by = started + u64::from(timeout_ms);
        let news_by = news_by.min(anchor + Duration::from_millis(by.saturating_sub(at)));
        let expires = (news_by + Duration::from_secs(2))
            .min(anchor + Duration::from_millis((by + 2000).saturating_sub(at)));
        if Instant::now() >= expires {
            return Err(Refusal::Unavailable);
        }
        let scope = writer::snapshot(scratch, StoreKind::Main, |tx| {
            if !self.current(tx)? || pin.harness(tx)? != hook.harness {
                return Ok(Err(Refusal::Conflict));
            }
            // No inventory scan while in-turn, without debt, or after timeout.
            let idle = pin.turn(tx)?.idle;
            let Some(scope) = idle.filter(|i| !i.files.is_empty() || i.new_files) else {
                return Ok(Ok(None));
            };
            if Instant::now() >= news_by {
                return Ok(Ok(None));
            }
            let idle = settlement::idle(&scope).map_err(|_| Error::InvalidQuery)?;
            // As in 129, read the complete bounded history, not just checks
            // with keys. A first failure need not be listed yet.
            let read = test_news::read(tx, pin, at as i64, None)?;
            let pending = pending(tx, &id.worktree_id)?;
            Ok(Ok(Some((idle, read, pending))))
        })
        .map_err(|_| Refusal::Unavailable)??;
        let turn = self.stamp(None).turn;
        let mut machine = IdleWait::new(started, timeout_ms, Some(turn));
        let view = stop::View {
            turn,
            idle: scope.is_some(),
            ..Default::default()
        };
        let action = match scope {
            Some((idle, read, pending)) => scoped(&read, &pending, &mut machine, &view, &idle, at)?,
            None => machine.poll(
                at,
                Some(&view),
                &stop::Idle::default(),
                &stop::Files::new(),
                &[],
            ),
        };
        hook_read::check_policy(root, policy).map_err(|_| Refusal::Conflict)?;
        let now = Instant::now();
        if now >= expires {
            return Err(Refusal::Unavailable);
        }
        match action {
            IdleAction::Pending { wait, trim: None } if now < news_by => Ok(Continue(
                Duration::from_millis(wait.retry_ms.into()).min(news_by - now),
            )),
            IdleAction::Silent => Err(Refusal::Conflict),
            _ => Ok(Break(())),
        }
    }
}

// Same trim inputs as 115. A demoted presentation validity is not a
// pending check. Only project identities already bounded by test_news.
fn pending(tx: &Transaction<'_>, wt: &str) -> rusqlite::Result<Vec<(JsString, bool)>> {
    let mut q = tx.prepare(
        "SELECT project,path,pending FROM test_file_keys
         WHERE worktree_id=?1 AND pending IS NOT NULL
         UNION ALL SELECT c.project,c.test_path,NULL FROM known_states s
         JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=?1 AND s.validity='pending'",
    )?;
    q.query_map([wt], |r| {
        let id = test_file_id(r.get_ref(0)?.as_str()?, r.get_ref(1)?.as_str()?);
        let queued = match r.get::<_, Option<String>>(2)?.as_deref() {
            Some(phase) if PendingPhase::of(phase).is_some() => true,
            None => false,
            _ => return Err(Error::InvalidQuery),
        };
        Ok((JsString::from(id), queued))
    })?
    .collect()
}

// Release Main before planning. No guard, selected indices or patch leave this poll.
fn scoped(
    read: &test_news::Read,
    pending: &[(JsString, bool)],
    machine: &mut IdleWait,
    view: &stop::View<'_>,
    idle: &stop::Idle,
    at: u64,
) -> Result<IdleAction, Refusal> {
    let keys: Vec<_> = read
        .history_keys()
        .iter()
        .map(|(f, k)| (JsString::from(f.id()), k.as_deref().map(JsString::from)))
        .collect();
    let mut files: stop::Files<'_> = keys
        .iter()
        .map(|(id, key)| {
            (
                id,
                stop::File {
                    key: Some(key.as_ref()),
                    ..Default::default()
                },
            )
        })
        .collect();
    for (id, queued) in pending {
        let file = files.entry(id).or_default();
        file.queued |= queued;
        file.pending_check |= !queued;
    }
    // No pre-engine temp directory exists. The guarded call supplies its
    // own new childless temp root and replans before it can offer a wake.
    static ROOTS: LazyLock<TempRoots> = LazyLock::new(|| TempRoots::new::<&str>(&[]));
    let plan = news::plan(&read.snapshot(&ROOTS), None);
    let ids: Vec<_> = plan
        .entries
        .iter()
        .map(|e| match e.check {
            CheckId::Test {
                project, test_path, ..
            }
            | CheckId::File { project, test_path }
            | CheckId::Setup { project, test_path } => squeal_text::js![project, "\0", test_path],
        })
        .collect();
    let entries = plan
        .entries
        .iter()
        .zip(&ids)
        .map(|(e, file)| {
            Ok(stop::Delta {
                file,
                first: e.from.is_none(),
                retired: e.kind == news::Kind::FailRetired,
                observed_at: e.observed_at.try_into().map_err(|_| Refusal::Unavailable)?,
            })
        })
        .collect::<Result<Vec<_>, Refusal>>()?;
    Ok(machine.poll(at, Some(view), idle, &files, &entries))
}
