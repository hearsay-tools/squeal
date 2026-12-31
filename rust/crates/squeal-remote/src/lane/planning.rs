use super::*;
use squeal_zone::iso::iso_string;
#[derive(Debug)]
pub struct PlanError {
    pub error: Error,
    pub reason: Option<Value>,
}
impl From<Error> for PlanError {
    fn from(error: Error) -> Self {
        Self {
            error,
            reason: None,
        }
    }
}
impl std::fmt::Display for PlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(f)
    }
}
impl std::error::Error for PlanError {}
fn weight(path: &Value) -> i32 {
    if path["named"].as_bool() == Some(true) {
        return -1;
    }
    match path["kind"].as_str() {
        Some("touch") => 0,
        Some("change") => 1,
        _ => 2,
    }
}
fn queue(pending: &mut Vec<Value>, paths: &[Value]) {
    for after in paths {
        if let Some(before) = pending.iter_mut().find(|p| p["path"] == after["path"]) {
            if weight(after) >= weight(before) {
                before.clone_from(after)
            }
        } else {
            pending.push(after.clone())
        }
    }
}
fn nothing() -> Value {
    object! {"recreatedProjects"=>array![]}
}
fn unchanged(reply: Value) -> bool {
    squeal_wire::runner::invalidation(reply)
        .is_ok_and(|v| v.recreated_projects.is_empty() && v.relist != Some(true))
}
pub fn listing_line(files: &[Value]) -> String {
    let mut counts: Vec<(&str, usize)> = vec![];
    for f in files {
        let name = f["project"].as_str().unwrap_or_default();
        if let Some((_, n)) = counts.iter_mut().find(|(k, _)| *k == name) {
            *n += 1
        } else {
            counts.push((name, 1))
        }
    }
    let mut line = format!(
        "listed {} test file{}",
        files.len(),
        if files.len() == 1 { "" } else { "s" }
    );
    if !counts.is_empty() {
        let by = counts
            .iter()
            .map(|(name, n)| format!("{} {n}", if name.is_empty() { "(root)" } else { name }))
            .collect::<Vec<_>>()
            .join(", ");
        line.push_str(&format!(" ({by})"));
    }
    line
}
impl Lane {
    pub(super) fn resend(&self, items: &[JsString]) {
        let changed = items
            .iter()
            .map(|p| object! {"path"=>p,"kind"=>"change"})
            .collect::<Vec<_>>();
        self.evict(items);
        queue(&mut self.state.lock().unwrap().pending, &changed)
    }
    fn evict(&self, names: &[JsString]) {
        let names = names
            .iter()
            .filter_map(JsString::as_str)
            .collect::<Vec<_>>();
        self.blobs.lock().unwrap().evict(&names);
        self.installed.lock().unwrap().on_invalidate(&names);
    }
    pub(super) fn flush(&self, host: &Session) -> Result<Value> {
        let _serial = self.send.lock().unwrap();
        let queued = std::mem::take(&mut self.state.lock().unwrap().pending);
        let answer = host.call(|h| {
            if let Some(read) = &self.o.host_policy {
                h.publish_policy(read())?
            }
            if queued.is_empty() {
                Ok(nothing())
            } else {
                h.invalidate(&queued)
            }
        });
        if answer.is_err() {
            let mut s = self.state.lock().unwrap();
            let newer = std::mem::replace(&mut s.pending, queued);
            queue(&mut s.pending, &newer)
        }
        answer
    }
    pub fn invalidate(&self, items: &[Value]) -> Result<Value> {
        let _activity = self.begin(false);
        if self.ending() {
            return Ok(nothing());
        }
        self.evict(
            &items
                .iter()
                .filter_map(|p| p["path"].as_js_str().cloned())
                .collect::<Vec<_>>(),
        );
        let (host, opened) = {
            let mut s = self.state.lock().unwrap();
            if s.session.is_some() || s.connecting {
                queue(&mut s.pending, items)
            }
            (s.session.clone(), s.opened)
        };
        let ours = || {
            if opened {
                self.o.here.call(Method::Invalidate, vec![items.into()])
            } else {
                Ok(nothing())
            }
        };
        if self.o.config.planning == Planning::Local {
            return ours();
        }
        let Some(host) = host else { return ours() };
        let there = match self.flush(&host) {
            Ok(r) => r,
            Err(e @ Error::Lost { .. }) => {
                self.down(Some(&host), e, None);
                return ours();
            }
            Err(e) => return Err(e),
        };
        let mine = ours()?;
        let mut projects = paths(&there["recreatedProjects"]);
        projects.extend(paths(&mine["recreatedProjects"]));
        projects.sort();
        projects.dedup();
        let mut result = object! {"recreatedProjects"=>projects};
        if self.state.lock().unwrap().unlisted
            || [there, mine]
                .iter()
                .any(|r| r["relist"].as_bool() == Some(true))
        {
            set(&mut result, "relist", true)
        }
        Ok(result)
    }
    fn not_planned(&self) -> PlanError {
        let target = self.target();
        if self.ending() {
            return PlanError {
                error: format!("remote {target}: its lane closed; not planned here").into(),
                reason: Some(object! {"kind"=>"lane-closed","remote"=>target}),
            };
        }
        let mut s = self.state.lock().unwrap();
        s.outage = true;
        let why = s.report.reason.as_deref().unwrap_or("not connected yet");
        let state = s.report.state;
        let mut reason =
            object! {"kind"=>"not-planned","remote"=>target,"state"=>state.as_str(),"why"=>why};
        let detail = match state {
            LaneState::Unreachable => {
                let since = iso_string(s.since as f64).unwrap_or_default();
                set(&mut reason, "since", &since);
                format!("unreachable since {since} ({why})")
            }
            LaneState::Refused => format!("refused: {why}"),
            _ => format!("not connected ({why})"),
        };
        PlanError {
            error: format!("remote {target} {detail}; not planned here (whenLost \"not-run\")")
                .into(),
            reason: Some(reason),
        }
    }
    /// Identify the peer that answered discovery, without keeping it alive
    /// when the idle worktree retires its hosts.
    pub fn listed_machine(&self) -> Option<(std::sync::Weak<SharedMachine>, u64)> {
        let state = self.state.lock().unwrap();
        if self.ending() || state.unlisted || self.o.config.planning != Planning::Remote {
            return None;
        }
        state.session.as_ref()?;
        let share = self.o.share.as_ref()?;
        let machine = share.current().filter(|m| m.awake)?;
        Some((Arc::downgrade(share), machine.incarnation))
    }
    /// A live runner may have changed pools since listing.
    pub fn asleep_on(&self, peer: &std::sync::Weak<SharedMachine>) -> bool {
        let state = self.state.lock().unwrap();
        !self.ending()
            && !state.unlisted
            && state.report.state == LaneState::Asleep
            && self
                .o
                .share
                .as_ref()
                .is_some_and(|s| peer.ptr_eq(&Arc::downgrade(s)))
    }
    /// Confirm the live inventory only. Ordinary planning can reconnect or
    /// substitute a local adapter, neither of which proves this selection.
    pub fn recheck_environment(&self) -> Result<Option<Value>> {
        self.recheck_environment_with(None)
    }
    /// A watch probe holds the listing permit. Like any planning call it
    /// is busy until its reply, but it does not extend the idle deadline.
    pub fn recheck_environment_with(
        &self,
        retry: Option<&crate::machine_share::ListingRetry>,
    ) -> Result<Option<Value>> {
        let asked = self.ask_live(Method::Recheck, retry)?;
        Ok(asked.and_then(|(recheck, now)| unchanged(recheck).then_some(now)))
    }
    /// The files and the environment as the live session names them now, for a
    /// run that has ended. None where its listing cannot stand.
    pub fn list_again(&self) -> Result<Option<(Value, Value)>> {
        self.ask_live(Method::TestFiles, None)
    }
    fn ask_live(
        &self,
        first: Method,
        retry: Option<&crate::machine_share::ListingRetry>,
    ) -> Result<Option<(Value, Value)>> {
        let _activity = self.activity(false, retry);
        let session = {
            let state = self.state.lock().unwrap();
            if self.ending() || self.o.config.planning != Planning::Remote || state.unlisted {
                return Ok(None);
            }
            state.session.clone()
        };
        let Some(session) = session else {
            return Ok(None);
        };
        let result = session.call(|host| {
            if !unchanged(self.flush(&session)?) {
                return Ok(None);
            }
            let asks = vec![(first, vec![]), (Method::Environment, vec![])];
            host.call_together(asks).map(Some)
        });
        if let Err(e @ Error::Lost { .. }) = &result {
            self.down(Some(&session), e.clone(), None);
        }
        let Some(mut answers) = result? else {
            return Ok(None);
        };
        let environment = answers.pop().unwrap();
        let answer = answers.pop().unwrap();
        if first == Method::TestFiles {
            (self.o.listed)(&session.host.values());
        }
        let live = self.state.lock().unwrap().session.clone();
        if self.ending() || !live.is_some_and(|s| Arc::ptr_eq(&s, &session)) {
            return Ok(None);
        }
        let environment = self.attach(Method::Environment, environment, Some(&session));
        Ok(Some((answer, environment)))
    }
    pub fn plan(
        self: &Arc<Self>,
        method: Method,
        args: Vec<Value>,
    ) -> std::result::Result<Value, PlanError> {
        let _activity = self.begin(false);
        if self.ending() {
            return Err(self.not_planned());
        }
        if self.o.config.planning == Planning::Remote && method != Method::Recheck {
            if let Some(h) = self.ready(true, None) {
                let result = self.flush(&h).and_then(|_| {
                    h.call(|host| {
                        let v = host.call(method, args.clone())?;
                        Ok((v, host.values()))
                    })
                });
                match result {
                    Ok((v, values)) => {
                        if method == Method::TestFiles {
                            (self.o.listed)(&values);
                            self.state.lock().unwrap().unlisted = false;
                            (self.o.log)(&format!(
                                "remote {}: {}",
                                self.target(),
                                listing_line(list(&v))
                            ))
                        }
                        return Ok(self.attach(method, v, Some(&h)));
                    }
                    Err(e @ Error::Lost { .. }) => self.down(Some(&h), e, None),
                    Err(e) => return Err(e.into()),
                }
            }
            if self.ending() || self.when_lost() == WhenLost::NotRun {
                return Err(self.not_planned());
            }
        } else if self.keyed() && method == Method::Environment {
            self.wait_while(None, |s| s.connecting)
        }
        if self.ending() {
            return Err(self.not_planned());
        }
        self.state.lock().unwrap().opened = true;
        let mut v = self.o.local.call(method, args)?;
        if method != Method::Environment {
            return Ok(v);
        }
        let s = self.state.lock().unwrap();
        let (session, asleep) = (s.session.clone(), s.sleeping_core.clone());
        drop(s);
        if self.keyed() && session.is_none() && asleep.is_some() {
            v = remote_key::attach_remote_core(list(&v), asleep.as_ref()).into();
        }
        Ok(self.attach(method, v, session.as_deref()))
    }
    fn attach(&self, m: Method, mut v: Value, host: Option<&Session>) -> Value {
        if m != Method::Environment {
            return v;
        }
        if self.keyed()
            && let Some(host) = host
        {
            let core = host.core.lock().unwrap();
            v = remote_key::attach_remote_core(list(&v), core.as_ref()).into();
        }
        let places = self.places(host).json();
        let mut environments = list(&v).to_vec();
        for e in &mut environments {
            set(e, "places", places.clone());
        }
        environments.into()
    }
}
