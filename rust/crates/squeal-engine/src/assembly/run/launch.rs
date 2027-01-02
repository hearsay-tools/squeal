use super::*;

impl WorktreeEngine {
    pub(in crate::assembly) fn launch(
        &mut self,
        tier: Tier,
        at: i64,
        sample: impl FnOnce() -> Option<f64>,
    ) -> io::Result<()> {
        let group_slots = std::mem::take(&mut self.slots.held);
        if let Some(remains) = self.remains.take() {
            let _ = remains.join();
        }
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or_else(|| io::Error::other("run sequence exhausted"))?;
        let seq = self.sequence;
        let run = format!("{}-{seq}", self.reg.incarnation);
        let part = self.inventory.part(tier.files[0]);
        let promoted = matches!(tier.kind, Kind::Batch | Kind::Edit);
        let route = if promoted {
            self.reg.promoted
        } else {
            self.reg.background
        };
        let routed = matches!(self.hosts[part], Host::Routed(_));
        if !routed
            && (matches!(tier.allocation, Allocation::Remote(_))
                || matches!(route, Placement::Remote(_)))
        {
            return Err(io::Error::other("remote tier requires a remote executor"));
        }
        let index = self.inventory.index.as_ref().unwrap();
        let remote = self.config.hosts[part].remote();
        let mut files = vec![];
        let allow_empty = self.config.hosts[part].allows_empty(&self.config.effective);
        let mut selected = vec![];
        let mut stale = vec![];
        for &id in &tier.files {
            let file = self.inventory.file(&self.ledger, id);
            let key = self.inventory.key(&self.ledger, &file);
            if self.inventory.part(id) != part
                || self
                    .scheduler
                    .selected(tier.id, id)
                    .is_none_or(|w| w.key != key)
            {
                stale.push((id, file));
                continue;
            }
            let mut selection = index
                .selection(&self.ledger, &file)
                .ok_or_else(|| io::Error::other("expired selection"))?
                .with_top(self.listing.top());
            selection.allow_empty = allow_empty;
            selected.push(match &remote {
                Some(name) => selection.on_remote(name),
                None => selection,
            });
            files.push(file);
        }
        // An entry was left at an old key. The runners have nothing to do with
        // that: queue those files at the published key, the others as they were.
        if !stale.is_empty() {
            self.last_loss = Some(format!("stale scheduler selection: {}", stale.len()));
            self.scheduler.finish(tier.id, Finish::NotStarted, []);
            for (id, file) in stale {
                let work = self.work(&self.inventory, id, &file);
                self.scheduler
                    .enqueue(self.now, work, squeal_scheduler::Origin::Backlog);
            }
            return Ok(());
        }
        // A grant can arrive after selection's last disk observation.
        if !self.check_project_nodes() {
            self.scheduler.finish(tier.id, Finish::NotStarted, []);
            return Ok(());
        }
        let Some((open, before)) = self.open_folders(&tier.files) else {
            self.scheduler.finish(tier.id, Finish::NotStarted, []);
            self.withdraw_producers();
            return Ok(());
        };
        let timeout = self.config.timeout;
        let workers = self.workers(&tier, part)?;
        // Only a Vitest lane holds two fast tiers: one beside another. A
        // resumed batch is the second, but uses the warm listing session.
        let beside = self.scheduler.is_beside(tier.id);
        let pair = self.flights.iter().position(|f| {
            f.part == part
                && !f.aside
                && f.tier.kind != Kind::Slow
                && tier.kind != Kind::Slow
                && self.config.hosts[part].at().separate_pass()
        });
        let paired_batch = !routed && pair.is_some();
        let lane = if beside {
            Some("beside:vitest".to_owned())
        } else if tier.kind == Kind::Slow {
            let group = &self.config.facts.groups()[self.inventory.owner(tier.files[0])];
            let runner = &self.inventory.index.as_ref().unwrap().projects[&files[0].project]
                .environment
                .descriptor
                .runner_name;
            Some(if group.name == "slow" {
                format!("slow:{runner}")
            } else {
                format!("group:{}:{runner}", group.name)
            })
        } else {
            None
        };
        // On a machine too, a batch runs on the session that lists: another
        // one costs a connection and a start for every edit (032-1032).
        let kept = self.take_kept(&tier, part);
        let news = kept.as_ref().map_or(self.news, |(_, since)| *since);
        let mut fresh = false;
        let owned = if let Some((host, _)) = kept {
            Some(host)
        } else if let Some(lane) = &lane
            && self.config.hosts[part].at().separate_pass()
        {
            Some(match &self.hosts[part] {
                Host::Routed(h) => h.instance(&self.remote, lane)?,
                Host::Js(_)
                    if beside
                        && paired_batch
                        && self
                            .parked_beside
                            .as_ref()
                            .is_some_and(|(lane, _)| *lane == tier.lane) =>
                {
                    self.parked_beside.take().unwrap().1
                }
                Host::Js(fast) => {
                    fresh = true;
                    self.config.vitest_instance(&self.reg, part, fast)?
                }
                _ => unreachable!(),
            })
        } else {
            None
        };
        if beside
            && paired_batch
            && owned.as_ref().is_none_or(|host| {
                !host.healthy() || host.omitted().is_none() || host.pid() == self.hosts[part].pid()
            })
        {
            return Err(io::Error::other("unproven beside Vitest instance"));
        }
        // 032-361: the dispatch's local entitlement, typed, for its exact run.
        if routed && let Host::Routed(host) = owned.as_ref().unwrap_or(&self.hosts[part]) {
            let works = tier
                .files
                .iter()
                .filter_map(|&id| self.scheduler.selected(tier.id, id))
                .collect::<Vec<_>>();
            host.stage(&run, &tier, &works);
        }
        let logs = logs::RunLogs::dispatch(
            self.reg.env.temp(),
            matches!(self.hosts[part], Host::Js(_) | Host::Routed(_)),
        )?;
        let mut options = object! {
            "runId" => run.clone(),
            "logDir" => text(logs.writer())?,
            "timeoutMs" => timeout.map_or(Value::Null, |ms| Value::from(ms as i64)),
            "beforeForce" => true
        };
        if let Value::Object(o) = &mut options {
            if let Some(workers) = workers {
                o.insert("workers", workers);
            }
            if routed {
                // Slow and group runs ask the remote as checkpoint work (0.1.812).
                o.insert(
                    "background",
                    matches!(tier.kind, Kind::Backlog | Kind::Turn),
                );
            }
            if let Some(lane) = lane
                && (routed || owned.is_some())
            {
                o.insert("lane", lane);
            }
        }
        let budget = Duration::from_millis(timeout.unwrap_or(3_600_000))
            .saturating_add(self.reg.cut_timeout());
        if routed
            && let Err(e) = self.remote.inputs.lock().unwrap().select(
                &run,
                &files,
                self.inventory.index.as_ref().unwrap(),
                &self.ledger,
            )
        {
            logs.cleanup()?;
            return Err(e);
        }
        if let Err(e) = self
            .outcomes
            .start(seq, run.clone(), &self.ledger, selected)
        {
            if routed {
                self.remote.inputs.lock().unwrap().release(&run);
            }
            logs.cleanup()?;
            return Err(e);
        }
        if let Some(kit) = &mut self.kit {
            kit.run = None;
        }
        if let Some(other) = pair {
            self.flights[other].paired_batch = paired_batch;
        }
        let place = self.flights.iter().position(|f| f.aside);
        let flight = Flight {
            group_slots,
            owned,
            news,
            fresh,
            detached: false,
            covered: false,
            proven: None,
            warmup: None,
            unsent: Some((options, budget)),
            coverage: vec![],
            draining: false,
            more: false,
            recheck: None,
            environment: None,
            observed_env: None,
            beside,
            paired_batch,
            run,
            tier,
            epoch: self.ledger.epoch(),
            withdrawals: self.withdrawals,
            selection: self.inventory.selection(&files[0].project).cloned(),
            ran: None,
            logs,
            files,
            started_at: Some(at),
            tier_load: sample(),
            sequence: seq,
            part,
            call: None,
            cut: None,
            timed_out: false,
            not_started: false,
            given_up: false,
            aside: false,
            waited: 0,
            yields_until: None,
            remote,
            routed,
            machines: HashMap::new(),
            others: Default::default(),
            report: None,
            loss: None,
            ended: squeal_wire::memory::ended(&self.reg.vmstat),
            learned: None,
            launch: None,
            barred: HashSet::new(),
            by_run: HashSet::new(),
            env: HashMap::new(),
            bar_all: false,
            overtaken: false,
            left_place: false,
            waits: false,
            keeps: 0,
            moved: Default::default(),
            open,
            before,
        };
        self.ran.insert(flight.tier.id);
        self.flights
            .insert(place.unwrap_or(self.flights.len()), flight);
        if !self.claim_before_send {
            self.send_prepared(seq, true)?;
        }
        Ok(())
    }
}

impl Config {
    pub(in crate::assembly) fn vitest_instance(
        &self,
        reg: &Registration,
        part: usize,
        fast: &Session,
    ) -> io::Result<Host> {
        let instance = self.start(reg, part, None)?;
        let Host::Js(pass) = &instance else {
            unreachable!()
        };
        if crate::keying::Identity::host(fast.started())?
            != crate::keying::Identity::host(pass.started())?
        {
            return Err(io::Error::other("Vitest pass identity changed"));
        }
        Ok(instance)
    }
}
