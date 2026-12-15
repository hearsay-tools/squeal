//! Version-one wire projections. Insert in TS property order, omit absent optional fields.
use super::*;

pub(super) fn subject(id: &LintCheckId, always: bool) -> Object {
    let mut o = Object::new();
    o.insert("path", &id.path);
    if always || id.tool != LintTool::Eslint {
        o.insert("tool", id.tool.as_str());
    }
    o
}
pub(super) fn version() -> Object {
    let mut o = Object::new();
    o.insert("v", 1_i64);
    o
}
pub(super) fn findings(fs: &[LintFinding]) -> Value {
    Value::Array(fs.iter().map(Value::from).collect())
}
pub(super) fn scope(s: Option<Since>) -> Option<&'static str> {
    s.map(|s| match s {
        Since::Session => "session",
        Since::Oldest => "oldest",
    })
}
impl LintReasons {
    pub(super) fn append(&self, o: &mut Object) {
        if let Some(s) = &self.off {
            o.insert("off", s);
        }
        if !self.tools_off.is_empty() {
            o.insert("toolsOff", &self.tools_off);
        }
        if let Some(s) = &self.failed {
            o.insert("failed", s);
        }
        if let Some(s) = &self.unreadable {
            o.insert("unreadable", s);
        }
    }
}
impl LintCpuWait {
    pub(super) fn json(&self) -> Value {
        let cause = match self.cause {
            LintWaitCause::Share => "share",
            LintWaitCause::Queue => "queue",
            LintWaitCause::Ceiling => "ceiling",
        };
        object! {"since"=>self.since,"busy"=>self.busy,"limit"=>self.limit,"cause"=>cause}
    }
}
impl LintProgress {
    pub(super) fn append(&self, out: &mut Object) {
        let mut o = Object::new();
        o.insert("done", self.done as i64);
        o.insert("total", self.total as i64);
        if let Some(wait) = &self.cpu_wait {
            o.insert("cpuWait", wait.json());
        }
        out.insert("linting", o);
    }
}
impl LintRegistration {
    pub fn json(&self) -> Value {
        let mut o = version();
        o.insert("failing", self.failing as i64);
        o.insert("stale", self.stale as i64);
        if let Some(p) = &self.linting {
            p.append(&mut o);
        }
        self.reasons.append(&mut o);
        o.into()
    }
}
impl LintStatus {
    pub fn json(&self) -> Value {
        let mut o = version();
        let c = &self.counts;
        o.insert("files", c.files as i64);
        o.insert("failing", c.failing as i64);
        o.insert("pending", c.pending as i64);
        o.insert("stale", c.stale as i64);
        o.insert("unknown", c.unknown as i64);
        let reasons: Vec<_> = c
            .reasons
            .iter()
            .map(|(s, n)| object! {"reason"=>s,"files"=>*n as i64})
            .collect();
        o.insert("reasons", reasons);
        if self.awaiting_pause != 0 {
            o.insert("awaitingPause", self.awaiting_pause as i64);
        }
        if !self.awaiting_run.is_empty() {
            let runs: Vec<_> = self
                .awaiting_run
                .iter()
                .map(|(s, n)| object! {"group"=>s,"checks"=>*n as i64})
                .collect();
            o.insert("awaitingRun", runs);
        }
        o.insert("sinceRegistration", self.since_registration as i64);
        o.insert("since", scope(self.since));
        if let Some(p) = &self.linting {
            p.append(&mut o);
        }
        self.reasons.append(&mut o);
        o.into()
    }
}
impl LintNewsEntry {
    pub fn json(&self) -> Value {
        let mut o = subject(&self.check, false);
        o.insert("kind", self.change.kind.as_str());
        o.insert("findings", self.findings.map(|n| n as i64));
        o.insert("added", findings(&self.change.added));
        o.insert("removed", findings(&self.change.removed));
        o.insert("revision", self.revision);
        if self.stale {
            o.insert("stale", true);
        }
        o.into()
    }
}
impl LintNews {
    pub fn json(&self) -> Value {
        let mut o = version();
        o.insert(
            "entries",
            self.entries
                .iter()
                .map(LintNewsEntry::json)
                .collect::<Vec<_>>(),
        );
        o.insert("more", self.more as i64);
        if let Some(s) = &self.summary {
            let reason = match s.reason {
                SummaryReason::First => "first",
                SummaryReason::Config => "config",
            };
            let summary = object! {
                "reason" => reason,
                "revision" => s.revision,
                "failing" => s.failing as i64,
                "stale" => s.stale as i64
            };
            o.insert("summary", summary);
        }
        if let Some(s) = &self.failed {
            o.insert("failed", s);
        }
        if let Some(s) = &self.off {
            o.insert("off", s);
        }
        o.into()
    }
}
