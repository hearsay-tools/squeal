use super::*;
pub(in crate::assembly) struct Flight {
    pub started_at: Option<i64>,
    pub tier: Tier,
    pub selection: Option<std::sync::Arc<str>>,
    pub logs: logs::RunLogs,
    pub(super) sequence: u64,
    pub(in crate::assembly) part: usize,
    pub(in crate::assembly) call: Option<Run>,
    pub(super) cut: Option<Cut>,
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
pub(super) struct Cut {
    cause: CancelCause,
    deadline: u64,
    delivery: Option<CancelDelivery>,
    delivered: bool,
}

impl Cut {
    fn interrupted(&self, report: &Value, selected: usize) -> bool {
        // A crash must stay a crash. Likewise a cancel can race the last
        // whole file, particularly during step-down's grace.
        self.delivered
            && report["end"] == "completed"
            && report["completedFiles"]
                .as_array()
                .is_some_and(|files| files.len() < selected)
    }
}

impl WorktreeEngine {
    pub fn cancel(&mut self) -> io::Result<()> {
        self.cancel_with(CancelCause::Stop).map(|_| ())
    }

    /// True means a first request was submitted, not that it interrupted the
    /// adapter. Keep stepping to obtain the terminal ResultBatch.
    pub fn cancel_with(&mut self, cause: CancelCause) -> io::Result<bool> {
        let Some(f) = &mut self.flight else {
            return Ok(false);
        };
        f.request(&mut self.hosts, self.now, self.reg.close_timeout, cause)
    }
}

impl Flight {
    pub fn delivered(&self) -> Option<CancelCause> {
        self.cut
            .as_ref()
            .filter(|cut| cut.delivered)
            .map(|cut| cut.cause)
    }
    pub fn active(&self) -> bool {
        self.call.is_some()
    }
    fn request(
        &mut self,
        hosts: &mut [Host],
        now: u64,
        budget: Duration,
        cause: CancelCause,
    ) -> io::Result<bool> {
        let Some(call) = &self.call else {
            return Ok(false);
        };
        if self.cut.is_some() {
            return Ok(false);
        }
        let delivery = call.cancel(&mut hosts[self.part], cause, budget)?;
        self.cut = Some(Cut {
            cause,
            deadline: now.saturating_add(budget.as_millis() as u64),
            delivered: delivery.is_none(), // Native flag was set synchronously.
            delivery,
        });
        Ok(true)
    }
    pub fn cancel(
        &mut self,
        hosts: &mut [Host],
        now: u64,
        budget: Duration,
        timeout: bool,
    ) -> io::Result<()> {
        if self.request(hosts, now, budget, CancelCause::Stop)? {
            self.timed_out = timeout;
        }
        Ok(())
    }

    /// Acks and terminal frames may arrive in either order. The run call
    /// holds its reply until both acks are drained. Always poll before using
    /// the grace deadline, including after a delayed owner-loop wake.
    pub(super) fn poll(&mut self, now: u64) -> io::Result<Option<Value>> {
        if let Some(cut) = &mut self.cut
            && let Some(delivery) = &mut cut.delivery
        {
            if let Some(answer) = delivery.try_take() {
                cut.delivered = answer.map_err(io::Error::other)?;
                cut.delivery = None;
            } else if now < cut.deadline {
                return Ok(None);
            }
            // Even when a receipt is missing at the bound, take an already
            // queued terminal reply. It cannot certify a cut (delivered=false).
        }
        if let Some(reply) = self.call.as_mut().and_then(Run::try_take) {
            self.call = None;
            return reply.map(Some).map_err(|e| {
                self.timed_out |= matches!(
                    e,
                    ClientError::Lost {
                        timed_out: true,
                        ..
                    }
                );
                io::Error::other(e)
            });
        }
        if self.cut.as_ref().is_some_and(|cut| now >= cut.deadline) {
            return Err(io::Error::other(
                "run did not stop within cancellation grace",
            ));
        }
        Ok(None)
    }
    pub fn lost(&mut self) {
        self.bar_all = true;
        self.call = None;
        self.cut = None;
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
                Some(report)
                    if self
                        .cut
                        .as_ref()
                        .is_some_and(|cut| cut.interrupted(report, self.tier.files.len())) =>
                {
                    Completion::Cancelled(Some(report))
                }
                Some(report) => Completion::Report(report),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_json::array;

    #[test]
    fn only_a_delivered_cut_and_incomplete_clean_report_count() {
        let mut cut = Cut {
            cause: CancelCause::Stop,
            deadline: 0,
            delivery: None,
            delivered: false,
        };
        let partial = object! {"end"=>"completed", "completedFiles"=>array!["first"]};
        assert!(!cut.interrupted(&partial, 2));
        cut.delivered = true;
        assert!(cut.interrupted(&partial, 2));
        assert!(!cut.interrupted(&partial, 1));
        for end in ["crashed", "timed-out"] {
            assert!(!cut.interrupted(&object! {"end"=>end, "completedFiles"=>array![]}, 1));
        }
    }
}
