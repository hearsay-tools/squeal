//! 032-1395. Each of many `status --wait` that name a file asks for a comparison of the
//! whole worktree as soon as its own result is stored. In a large tree one takes half a
//! second, and the engine does nothing else meanwhile. So they share it: a comparison
//! answers each wait that asked before it began, and no other.
use super::*;

impl Driver {
    /// Another wait has its comparison, or is about to, and the next is for all that wait.
    pub(super) fn shares(&self) -> bool {
        let last = |r: &Refresh| matches!(r.call.command, Command::Last);
        self.refresh.as_ref().is_some_and(last) && self.lasts.len() < ASKERS
    }

    /// Until when somebody waits for this comparison.
    pub(super) fn until(&self, refresh: &Refresh) -> Instant {
        let with = self.lasts.iter().filter(|call| covers(refresh, call));
        let with = with.map(|call| call.deadline);
        with.fold(refresh.call.deadline, Instant::max)
    }

    /// Whom this comparison answers too, and who waits for the next.
    fn covered(&mut self) -> (VecDeque<Call>, VecDeque<Call>) {
        let refresh = self.refresh.as_ref().unwrap();
        (self.lasts.drain(..)).partition(|call| covers(refresh, call))
    }

    /// The comparison of a `Last` found no change.
    pub(super) fn finish_last(
        &mut self,
        j: &mut Journal,
        pool: &Pool,
        mail: &Mailbox,
        analysis: &mut analysis::Analysis,
    ) -> io::Result<bool> {
        let (with, later) = self.covered();
        let refresh = self.refresh.as_ref().unwrap();
        let waits = std::iter::once(&refresh.call).chain(&with);
        let said: Vec<_> = waits
            .map(|call| {
                let mut said = self.snapshot(j.engine(), pool, call);
                if let Response::Projected(s) = &mut said {
                    s.detail = analysis.named(&j.engine().standing_view(None), &call.names);
                }
                said
            })
            .collect();
        #[cfg(test)]
        (pool.probe)(faults::Cut::Fresh, j);
        let moved = j.refresh_shared()?;
        let c = j.engine().control();
        let ready = (c.ready || c.standing == Standing::Yes)
            && !c.quiet
            && said
                .iter()
                .all(|said| matches!(said, Response::Projected(s) if s.observation.ready));
        if moved || !ready {
            self.lasts.extend(with.into_iter().chain(later));
            self.refuse_comparison(j);
            return Ok(moved);
        }
        self.lasts = later;
        // As for any other answer (`finish_refresh`).
        mail.publish(self.counters.observe(c, pool.now()));
        let first = self.refresh.take().unwrap().call;
        for (call, said) in std::iter::once(first).chain(with).zip(said) {
            if Instant::now() < call.deadline {
                let _ = call.reply.try_send(Ok(said));
            }
        }
        #[cfg(test)]
        (pool.probe)(faults::Cut::Replied, j);
        Ok(false)
    }
}

/// What came after the comparison began can have been missed by it.
fn covers(refresh: &Refresh, call: &Call) -> bool {
    refresh.began.get().is_none_or(|began| call.asked <= began)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A comparison that waits for a runner's process takes several turns, and others
    /// ask meanwhile.
    #[test]
    fn who_asks_while_it_compares_waits_for_the_next() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let call = |asked, deadline| Call {
            command: Command::Last,
            asked: at(asked),
            deadline: at(deadline),
            project: true,
            names: vec![],
            waits: true,
            reply: std::sync::mpsc::sync_channel(1).0,
        };
        let mut driver = Driver {
            refresh: Some(Refresh {
                call: call(0, 1000),
                since: None,
                flight_withdrawals: None,
                try_confirm: false,
                joined: false,
                failures_due: u64::MAX,
                own: false,
                began: Some(at(20)).into(),
            }),
            lasts: [call(10, 3000), call(30, 9000), call(20, 2000)].into(),
            ..Driver::default()
        };
        assert_eq!(driver.until(driver.refresh.as_ref().unwrap()), at(3000));
        let (with, later) = driver.covered();
        let asked = |calls: VecDeque<Call>| calls.iter().map(|c| c.asked).collect::<Vec<_>>();
        assert_eq!(asked(with), [at(10), at(20)]);
        assert_eq!(asked(later), [at(30)]);
    }
}
