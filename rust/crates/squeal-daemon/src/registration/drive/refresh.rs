use super::*;
impl Driver {
    // Copy explicit file detail *before* the final forced snapshot, never
    // between checking the peer stamp and handing back the observation.
    pub(super) fn finish_refresh(
        &mut self,
        j: &mut Journal,
        pool: &Pool,
        mail: &Mailbox,
        analysis: &mut analysis::Analysis,
    ) -> io::Result<bool> {
        let Some(refresh) = &self.refresh else {
            return Ok(false);
        };
        // Even a comparison that finishes on its first turn is activity.
        self.settled = None;
        let call = &refresh.call;
        let until = self.until(refresh);
        if Instant::now() >= until {
            // Abandonment can withdraw a queued producer refusal. Drive its
            // reconciliation immediately, without extending the caller budget.
            j.engine_mut().abandon_confirmation();
            let _ = call.reply.try_send(Err(io::ErrorKind::TimedOut.into()));
            self.refresh = None;
            return Ok(!j.engine().control().ready);
        }
        if j.engine().missing_install().is_some() {
            if j.engine().pending().is_some() {
                return Ok(false);
            }
            self.end_unlisted(j, pool, analysis);
            return Ok(true);
        }
        if let Some(turn) = self.answer_by_name(j, pool, mail)? {
            return Ok(turn);
        }
        let refresh = self.refresh.as_ref().unwrap();
        let call = &refresh.call;
        let status = matches!(call.command, Command::Refresh(false));
        // What stands beside an ended run is compared with the disk, as beside
        // one that goes on. A new listing would prove no more (032-1264).
        if status && refresh.since.is_some() && j.engine().control().standing == Standing::Yes {
            let refresh = self.refresh.as_mut().unwrap();
            (refresh.since, refresh.try_confirm) = (None, true);
            return Ok(true);
        }
        if let Some(since) = refresh.since {
            let e = j.engine();
            if !e.answers_in_turn() {
                self.refresh.as_mut().unwrap().since = None;
                j.engine_mut().reconcile();
                return Ok(true);
            }
            if e.control().ready && !e.listed_since(since) {
                let turn = e.offered();
                if turn {
                    j.engine_mut().reconcile();
                }
                return Ok(turn);
            }
        }
        let view = j.engine().status_view();
        let c = view.control();
        // Until the listing is published there is no verdict to withdraw. The
        // comparison starts from the publication, never from an earlier cut.
        if refresh.joined {
            if !c.ready && c.problem.is_none() && j.engine().can_join_discovery() {
                return Ok(false);
            }
            let withdrawals = view.withdrawals();
            let refresh = self.refresh.as_mut().unwrap();
            refresh.joined = false;
            refresh.flight_withdrawals = Some(withdrawals);
            return Ok(true);
        }
        if refresh
            .flight_withdrawals
            .is_some_and(|w| w != view.withdrawals() || c.problem.is_some() || c.conflict)
        {
            self.refuse_comparison(j);
            return Ok(false);
        }
        // A terminal report goes through discovery and inventory ack before
        // result ack. Even a ready inventory here is intermediate. A hook
        // still has the publication from before that report to compare.
        let named = matches!(call.command, Command::Named(_));
        let standing = |c: &squeal_engine::assembly::Control<'_>| match named {
            true => c.named(),
            false => c.standing,
        };
        let mut stands = false;
        match standing(&c) {
            Standing::Yes if call.command.hook() || (status && refresh.try_confirm) => {
                stands = true;
            }
            Standing::Soon if call.command.hook() => return Ok(false),
            _ if c.settling && refresh.flight_withdrawals.is_some() => {
                return Ok(false);
            }
            // The save of a run that ended takes milliseconds, and beside
            // many short runs one is nearly always under way (032-602).
            _ if (named || matches!(call.command, Command::Confirm { .. } | Command::Last))
                && matches!(j.engine().pending(), Some((_, Write::Results(_)))) =>
            {
                return Ok(false);
            }
            _ => (),
        }
        let asleep = |e: &WorktreeEngine| call.command.hook() && e.can_compare_asleep();
        if !(c.ready || stands) || (c.quiet && !asleep(j.engine())) {
            if self.listing_failed(j, refresh.failures_due)
                || (matches!(call.command, Command::Refresh(_)) && j.engine().merge_observed())
            {
                self.end_unlisted(j, pool, analysis);
                return Ok(true);
            }
            self.refuse_comparison(j);
            return Ok(false);
        }
        // A routed status request can arrive mid-discovery. Only compare
        // after publication, and only if the host still qualifies. If the
        // route changed, require a new pass rather than trusting that scan.
        if refresh.try_confirm
            && !stands
            && !j.engine().can_ask_producers()
            && !(matches!(call.command, Command::Refresh(false))
                && j.engine().can_compare_routed_status())
        {
            self.refresh.as_mut().unwrap().try_confirm = false;
            j.engine_mut().reconcile();
            return Ok(true);
        }
        // The start of a second look moves nothing that a hook tells (032-904).
        let running = j.engine().runs_first_looks();
        let pin_idle = refresh.flight_withdrawals.is_some()
            || matches!(call.command, Command::Confirm { pin_idle: true, .. });
        // The caller confirms after its read. Anything but a settled
        // publication takes the full way.
        let as_published = matches!(
            call.command,
            Command::Fresh { compare: false, .. } | Command::Confirm { compare: false, .. }
        ) && (c.ready || c.standing == Standing::Yes)
            && (!c.quiet || asleep(j.engine()));
        if self.gathers && refresh.began.get().is_none() && matches!(call.command, Command::Last) {
            return Ok(true);
        }
        if (refresh.compares() || refresh.try_confirm) && !as_published {
            let began = Instant::now();
            refresh.began.set(refresh.began.get().or(Some(began)));
            let (e, at) = (j.engine_mut(), epoch()?);
            let result = if named {
                e.poll_confirm_named(at, call.deadline)
            } else {
                e.poll_confirm_inputs(at, until)
            };
            match &result {
                Ok(None) => (),
                Ok(Some(_)) => mail.compared(began.elapsed(), true),
                Err(_) => mail.compared(began.elapsed(), false),
            }
            match result {
                Ok(None) => return Ok(false),
                Ok(Some(true)) => (),
                Ok(Some(false)) => {
                    if refresh.try_confirm {
                        self.refresh.as_mut().unwrap().try_confirm = false;
                    } else {
                        self.refuse_comparison(j);
                    }
                    return Ok(true); // drive the exact changed pass through the journal
                }
                Err(error) => {
                    let retry = error.kind() != io::ErrorKind::TimedOut;
                    if retry {
                        j.engine_mut().reconcile();
                    }
                    let _ = call.reply.try_send(Err(error));
                    self.refresh = None;
                    return Ok(retry || !j.engine().control().ready);
                }
            }
        }
        // A watch may already have published this HEAD. A successful explicit
        // comparison is a non-watch pass too, even without another journal job.
        if matches!(
            call.command,
            Command::Refresh(_) | Command::Fresh { report: true, .. }
        ) {
            analysis.report(pool, j.engine_mut(), true)?;
        }
        if let Command::Checkpoint(q) = &call.command {
            if j.refresh_shared()? {
                return Ok(true);
            }
            let result =
                analysis.checkpoint(pool, j.engine_mut(), q, &self.counters, call.deadline);
            if j.refresh_shared()? {
                return Ok(true);
            }
            mail.publish(self.counters.observe(j.engine().control(), pool.now()));
            let _ = call.reply.try_send(result.map(Response::Checkpoint));
            self.refresh = None;
            return Ok(true);
        }
        if let Command::Groups(groups) = &call.command {
            // The result ack ended this flight. Never treat a joined file as
            // proof that the other names are settled. Submit the full set once.
            if j.refresh_shared()? {
                self.refuse_comparison(j);
                return Ok(true);
            }
            let result = groups.queue(j.engine_mut(), pool, mail, call.deadline, analysis);
            let reply = self.refresh.take().unwrap().call.reply;
            if result.is_ok() {
                self.active(j.engine_mut());
                mail.publish(self.counters.observe(j.engine().control(), pool.now()));
            }
            let _ = reply.try_send(result.map(Response::Queued));
            return Ok(true);
        }
        if matches!(call.command, Command::Last) {
            return self.finish_last(j, pool, mail, analysis);
        }
        let mut snapshot = self.snapshot(j.engine(), pool, call);
        if let (Command::Rest, Response::Projected(s)) = (&call.command, &mut snapshot) {
            s.observation.rest = j.engine_mut().rest_compared();
            if s.observation.rest.is_none() {
                self.refuse_comparison(j);
                return Ok(true);
            }
        }
        // An answer by name is no mark of the store: its caller compares the rows.
        if let Response::Evidence(Ok(proof)) = &mut snapshot
            && !named
        {
            // Never stamp *after* refresh_shared: that could certify a peer write
            // we have not processed. The final forced check covers this sample.
            let worktree = j.engine().worktree();
            crate::writer::snapshot(&pool.scratch, squeal_store::StoreKind::Main, |tx| {
                proof.stamp(tx, worktree, running, pin_idle)
            })?;
        }
        #[cfg(test)]
        (pool.probe)(faults::Cut::Fresh, j);
        if j.refresh_shared()? {
            self.refuse_comparison(j);
            return Ok(true);
        }
        let c = j.engine().control();
        let ready = match &snapshot {
            Response::Full(s) => s.observation.ready && s.detail.as_ref().is_none_or(|d| d.ready),
            // Counts and observation use one status view, including its readiness.
            Response::Projected(s) => s.observation.ready,
            Response::Evidence(Ok(s)) => s.fresh,
            Response::Evidence(Err(_)) => true,
            Response::Checkpoint(_) | Response::Remote(_) | Response::Queued(_) => {
                unreachable!("not a refresh")
            }
        };
        if (c.ready || standing(&c) == Standing::Yes) && (!c.quiet || asleep(j.engine())) && ready {
            // A caller can read last() as soon as the reply arrives. Publish
            // the fenced control now; idle may still change it later this turn.
            mail.publish(self.counters.observe(c, pool.now()));
            if Instant::now() < call.deadline {
                let _ = call.reply.try_send(Ok(snapshot));
                #[cfg(test)]
                (pool.probe)(faults::Cut::Replied, j);
            }
            self.refresh = None;
        } else {
            self.refuse_comparison(j);
        }
        Ok(false)
    }

    pub(super) fn refuse_comparison(&mut self, j: &mut Journal) {
        if let Some(refresh) = self.refresh.take_if(|r| r.compares()) {
            j.engine_mut().abandon_confirmation();
            let _ = refresh
                .call
                .reply
                .try_send(Err(io::ErrorKind::WouldBlock.into()));
        }
    }
}
