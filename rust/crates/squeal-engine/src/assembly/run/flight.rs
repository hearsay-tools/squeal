use super::*;
pub(in crate::assembly) struct Flight {
    pub started_at: Option<i64>,
    pub tier: Tier,
    pub selection: Option<std::sync::Arc<str>>,
    pub logs: logs::RunLogs,
    pub(super) sequence: u64,
    pub(in crate::assembly) part: usize,
    pub(in crate::assembly) call: Option<Run>,
    pub(super) cancel: Option<Pending<bool>>,
    pub(super) stop_at: Option<u64>,
    pub(super) timed_out: bool,
    pub(super) not_started: bool,
    pub remote: Option<String>,
    pub routed: bool,
    pub(super) machines: HashMap<TestFileRef, String>,
    pub others: crate::keying::Others,
    pub report: Option<Value>,
    pub learned: Option<Value>,
    pub barred: HashSet<FileId>,
    pub bar_all: bool,
}
impl Flight {
    pub fn active(&self) -> bool {
        self.call.is_some()
    }
    pub fn stop(&mut self, hosts: &mut [Host], timeout: bool, budget: Duration) -> io::Result<()> {
        let Some(call) = &self.call else {
            return Ok(());
        };
        if self.stop_at.is_none() {
            self.timed_out = timeout;
            self.cancel = call.stop(&mut hosts[self.part], budget)?;
        }
        Ok(())
    }
    pub fn cancel(
        &mut self,
        hosts: &mut [Host],
        now: u64,
        budget: Duration,
        timeout: bool,
    ) -> io::Result<()> {
        self.stop(hosts, timeout, budget)?;
        self.stop_at
            .get_or_insert(now.saturating_add(budget.as_millis() as u64));
        Ok(())
    }
    pub fn lost(&mut self) {
        self.bar_all = true;
        self.call = None;
        self.cancel = None;
        self.report = None;
    }
    pub fn without_report(&self) -> bool {
        !self.active() && self.report.is_none()
    }
    pub(super) fn completion(&self) -> Completion<'_> {
        if self.not_started {
            Completion::NotStarted
        } else if self.timed_out {
            Completion::TimedOut(self.report.as_ref())
        } else {
            match self.report.as_ref() {
                None => Completion::Lost,
                Some(report) if self.stop_at.is_some() => Completion::Cancelled(Some(report)),
                Some(report) => Completion::Report(report),
            }
        }
    }
}
