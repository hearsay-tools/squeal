use super::*;
use squeal_hooks::{Action, Event, MAX_WAIT_MS};
use std::{thread, time::SystemTime};

/// A wait says at least this often that it is still there.
const HELD: Duration = Duration::from_secs(60);
/// Between two looks at the caller's own cancellation.
const LOOK: Duration = Duration::from_secs(1);
/// Left for the last poll before the caller itself ends.
const LAST: Duration = Duration::from_secs(3);
/// The longest wait ends before the hour that a harness gives its waiter.
const _: () = assert!(MAX_WAIT_MS as u128 + LAST.as_millis() < 3_600_000);

/// Also right for a wait that is admitted again: it keeps its first start.
pub(super) fn news_by(hook: &Hook) -> Option<Instant> {
    let (Action::Prepare(p) | Action::PrepareKept(p)) = &hook.action else {
        return None;
    };
    let Event::Wait { timeout_ms } = p.event else {
        return None;
    };
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let waited = now.ok()?.as_millis() as i64 - p.started_ms;
    let left = (i64::from(timeout_ms) - waited).clamp(0, timeout_ms.into());
    Some(Instant::now() + Duration::from_millis(left as u64))
}

impl Exchange {
    /// Inspect before deciding whether to poll, hand off output or finish.
    /// Miss is not silence. The report, if any, is not yet a receipt.
    pub fn reply(&self) -> &H {
        &self.reply
    }

    pub fn route(&self) -> &Route {
        &self.route
    }

    pub(super) fn received(self, cancelled: &AtomicBool) -> Result<Self> {
        if let Err(e) = active(cancelled, self.client.deadline) {
            if matches!(self.reply, H::Pending { .. }) {
                let _ = self.cancel();
            } else {
                self.finish()?;
            }
            return Err(e);
        }
        Ok(self)
    }

    /// Sleep outside the socket lane. On cancellation or loss try only to
    /// cancel the last known ID. An unseen successor can only expire.
    pub fn poll(mut self, cancelled: &AtomicBool) -> Result<Self> {
        let H::Pending { ref wait, retry_ms } = self.reply else {
            return Err(Error::Invalid);
        };
        let by = self.client.deadline;
        let due = Instant::now() + Duration::from_millis(retry_ms.into());
        let next = loop {
            if let Err(e) = active(cancelled, by) {
                break Err(e);
            }
            if due >= by {
                break Err(Error::Expired);
            }
            let remaining = due.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                // Still open: until it closes there is no news to ask for.
                // The poll at the end of the wait is the one that records it.
                let end = by.checked_sub(LAST).unwrap_or(due);
                let until = (due + HELD).min(self.news_by.map_or(end, |at| at.min(end)));
                let now = Instant::now();
                if let Some(line) = &self.line
                    && now < until
                    && !line.closed(until.min(now + LOOK))
                {
                    continue;
                }
                break self.control(Action::Poll(wait.clone()), STEP);
            }
            thread::sleep(remaining.min(Duration::from_millis(25)));
        };
        let response = match next {
            Ok(Reply::Hook { reply: H::Miss, .. } | Reply::Prelude { .. }) => {
                let _ = self.cancel();
                return Err(Error::Invalid);
            }
            Err(e) => {
                let _ = self.cancel();
                return Err(e);
            }
            Ok(reply) => reply,
        };
        (self.route, self.reply) = response
            .into_poll(&self.op, &self.original, &self.route)
            .map_err(|_| Error::Invalid)?;
        self.received(cancelled)
    }

    /// Only an exact echo confirms cancellation, never EOF.
    pub fn cancel(mut self) -> Result<()> {
        let H::Pending { ref wait, .. } = self.reply else {
            return Err(Error::Invalid);
        };
        self.ack(Action::Cancel(wait.clone()), Duration::from_millis(100))
    }

    /// Call after handoff. Cancellation downgrades a positive vote. Returns
    /// the confirmed vote, not just success writing the request.
    pub fn verdict(self, accepted: bool, cancelled: &AtomicBool) -> Result<bool> {
        let accepted = accepted && !cancelled.load(Ordering::Acquire);
        self.vote(accepted, STEP)?;
        Ok(accepted)
    }

    /// Only before any output, and as short as a cancel: the caller may hold a
    /// lock that others wait for. Unconfirmed, the offer expires by itself.
    pub fn refuse(self) -> Result<()> {
        self.vote(false, Duration::from_millis(100))
    }

    fn vote(mut self, accepted: bool, limit: Duration) -> Result<()> {
        let H::Answer {
            report: Some(ref report),
            ..
        } = self.reply
        else {
            return Err(Error::Invalid);
        };
        self.ack(
            Action::Verdict {
                report: report.clone(),
                accepted,
            },
            limit,
        )
    }

    /// Abandon a terminal offer without a vote. Require EOF and successful
    /// exit for a retained child. Immediate results already did this at start.
    pub fn finish(self) -> Result<()> {
        if matches!(self.reply, H::Pending { .. }) {
            return Err(Error::Invalid);
        }
        if let Some(private) = self.private {
            private.pair.finish()?;
        }
        Ok(())
    }

    fn ack(&mut self, action: Action, limit: Duration) -> Result<()> {
        let Reply::Hook { route, reply } = self.control(action.clone(), limit)? else {
            return Err(Error::Invalid);
        };
        if route != self.route {
            return Err(Error::Invalid);
        }
        reply
            .matches_control(&action)
            .then_some(())
            .ok_or(Error::Invalid)
    }

    fn control(&mut self, action: Action, limit: Duration) -> Result<Reply> {
        let c = &self.client;
        let end = c.deadline.min(Instant::now() + limit);
        timely(end)?;
        c.scratch.validate_root(&c.settings.root)?;
        let hook = Hook {
            harness: self.original.harness,
            session: self.original.session.clone(),
            agent: self.original.agent.clone(),
            action,
        };
        match (&c.target, &self.route) {
            (Target::Ready(owner), Route::Unbound) => {
                c.live(owner, &Operation::Observe, &hook, end)
            }
            (Target::Ready(owner), Route::Engine(registration)) => {
                let request = Request::Hook {
                    root: c.settings.root.clone(),
                    registration: registration.clone(),
                    hook,
                };
                let (value, line) = socket::call_on_line(&c.scratch, owner, &request, end)?;
                let value = value.map_err(Error::Refused)?;
                self.line = line;
                let reply = H::decode(&value).map_err(|_| Error::Invalid)?;
                timely(end)?;
                Ok(Reply::Hook {
                    route: self.route.clone(),
                    reply,
                })
            }
            (Target::Ready(owner), Route::History(epoch)) => c.live(
                owner,
                &Operation::Control {
                    epoch: epoch.clone(),
                },
                &hook,
                end,
            ),
            (Target::Absent, Route::Private) => {
                let private = self.private.take().ok_or(Error::Invalid)?;
                let req = c.request(&Operation::PrivateVerdict, &hook);
                let packet = native::encode_request(&c.scratch, &private.nonce, &req, private.end)?;
                let body = private.pair.verdict(&packet)?;
                let reply =
                    native::decode_reply(&private.nonce, &req, &body)?.map_err(Error::Refused)?;
                timely(private.end)?;
                Ok(reply)
            }
            _ => Err(Error::Invalid),
        }
    }
}
