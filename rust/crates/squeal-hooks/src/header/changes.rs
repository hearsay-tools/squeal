use super::{Display, Header, J, Value};
use squeal_text::{
    daemon::{Daemon, StartMark},
    decode::Decoded,
    js,
};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Rest {
    #[default]
    None,
    Quiet,
    Overdue,
}

/// Consumer slots are independent. None keeps the prior slot, Some(null) clears it.
#[derive(Default)]
pub struct Changes {
    pub forget_rest: bool,
    pub liveness: Option<Value>,
    pub holds: Option<Value>,
    pub live_title: Option<J>,
    pub hold_lines: Vec<J>,
}

pub struct Boundary<'a> {
    pub stop: bool,
    pub transitions: bool,
    pub rest: Rest,
    pub prior_live: &'a Value,
    pub prior_holds: &'a Value,
    pub hold_ids: &'a [J],
    /// The message proves its own files only: the engine gave no answer.
    pub alone: bool,
    pub queued: usize,
    pub running: usize,
}

/// Whether the liveness slot already says this.
pub fn already_told(prior: &Value, now: &Value) -> bool {
    if matches!(
        prior["state"].as_str(),
        Some(
            "validating"
                | "stopping"
                | "starting"
                | "stopped by request"
                | "resting"
                | "heartbeat late"
                | "gone"
        )
    ) {
        return prior["state"] == now["state"]
            && now["notes"].as_array().into_iter().flatten().all(|note| {
                prior["notes"]
                    .as_array()
                    .is_some_and(|notes| notes.contains(note))
            })
            && (now.get("short").is_none() || prior["short"] == now["short"]);
    }
    if now["state"] != "validating" {
        return *prior == "down";
    }
    if now.get("short").is_none() {
        return *prior != "down";
    }
    prior["short"] == now["short"]
}

impl Header {
    /// Apply to the projected header before rendering. News reads told starts before lock facts.
    /// `serving`: when this worktree's serving engine last committed its registration (032-393,
    /// decision 22294). Like 0.1.812's first heartbeat at registration, one at or after the told
    /// start ends the grace. It is not a heartbeat and changes nothing else.
    pub fn with_told_start(&mut self, prior: &Value, at: i64, serving: Option<i64>) {
        let Some(Daemon::Down(d)) = &mut self.daemon else {
            return;
        };
        let Some(start) = prior["startingSince"].as_i64() else {
            return;
        };
        if d.start_mark == Some(StartMark::Start)
            || d.since.is_some_and(|t| t >= start as f64)
            || serving.is_some_and(|t| t >= start)
            || at - start > 10_000
        {
            return;
        }
        d.stopped = false;
        d.until_start = false;
        d.heartbeat_late = None;
        d.starting_since = Some(start as f64);
    }

    pub fn registration_mark(&self, spawned: Option<&Value>) -> Value {
        if matches!(&self.daemon,Some(Daemon::Down(d)) if d.starting_since.is_some() && !d.start_slow && !d.start_stopped)
        {
            spawned.cloned().unwrap_or(Value::Null)
        } else {
            self.told(true)
        }
    }

    fn live_change(&self, prior: &Value, rest: Rest) -> (Option<Value>, bool) {
        let mut forget = false;
        if let Some(Daemon::Down(d)) = &self.daemon {
            if !d.stopped {
                if !d.start_stopped
                    && (rest == Rest::Quiet || (d.starting_since.is_some() && !d.start_slow))
                {
                    return (None, false);
                }
                forget = rest == Rest::Overdue;
            }
            if d.heartbeat_late.is_some_and(|age| age < 60_000.) {
                return (None, forget);
            }
        }
        let mark = self.told(false);
        (
            (mark != Value::Null && !already_told(prior, &mark)).then_some(mark),
            forget,
        )
    }

    fn acts_at_stop(&self) -> bool {
        let Some(live) = &self.daemon else {
            return false;
        };
        if let Some(s) = live.stopping() {
            return s.overdue || s.to.is_none();
        }
        matches!(live, Daemon::Down(_)) || self.short_id.is_some()
    }

    /// Joint gate: a single action admits both changes. A held report advances neither slot.
    pub fn changes(&self, d: &Display, b: Boundary) -> Decoded<Changes> {
        let (live, forget_rest) = self.live_change(b.prior_live, b.rest);
        let mut result = Changes {
            forget_rest,
            ..Default::default()
        };
        let act = self.hold_changes(d, &b, &mut result)?;
        if b.stop && !b.transitions && !act && !(live.is_some() && self.acts_at_stop()) {
            return Ok(Changes {
                forget_rest,
                ..Default::default()
            });
        }
        if live.is_some() {
            result.live_title = self.live_title(d.command)
        }
        result.liveness = live;
        Ok(result)
    }

    fn live_title(&self, c: &J) -> Option<J> {
        let live = self.daemon.as_ref()?;
        let rev = self.revision();
        let what = if let Some(s) = live.stopping() {
            js![
                "the daemon is ",
                if s.to.is_none() {
                    "stopping"
                } else {
                    "handing over"
                },
                " at revision ",
                rev
            ]
        } else {
            match live {
                Daemon::Alive(a) => match &a.short {
                    Some(s) => js![
                        "a ",
                        s.version,
                        " daemon is validating at revision ",
                        rev,
                        ", not ",
                        s.claimed
                    ],
                    None => js![
                        "a daemon is validating again at revision ",
                        rev,
                        ": its heartbeat is current"
                    ],
                },
                Daemon::Down(d) if d.start_stopped => {
                    js!["a starting daemon may be stopped at revision ", rev]
                }
                Daemon::Down(d) if d.start_slow => {
                    js!["a daemon is still starting at revision ", rev]
                }
                Daemon::Down(d) if d.stopped && d.until_start => js![
                    "the daemon is stopped until `",
                    c,
                    " start` at revision ",
                    rev
                ],
                Daemon::Down(d) if d.stopped => {
                    js!["the daemon is stopped by request at revision ", rev]
                }
                Daemon::Down(d) if d.heartbeat_late.is_some() => {
                    js!["the daemon's heartbeat is late at revision ", rev]
                }
                _ => js!["no daemon is validating at revision ", rev],
            }
        };
        Some(js!["SQUEAL · ", what])
    }
}
