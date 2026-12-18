use super::*;

impl WorktreeEngine {
    pub(in crate::assembly) fn launch(
        &mut self,
        tier: Tier,
        at: i64,
        sample: impl FnOnce() -> Option<f64>,
    ) -> io::Result<()> {
        // Policy reload replaces the planner. Its local ids can repeat, outcome ids cannot.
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
        let mut selected = vec![];
        for &id in &tier.files {
            let file = self.inventory.file(&self.ledger, id);
            let key = self.inventory.key(&self.ledger, &file);
            if self.inventory.part(id) != part
                || self
                    .scheduler
                    .selected(tier.id, id)
                    .is_none_or(|w| w.key != key)
            {
                return Err(io::Error::other("stale scheduler selection"));
            }
            let selection = index
                .selection(&self.ledger, &file)
                .ok_or_else(|| io::Error::other("expired selection"))?;
            selected.push(match &remote {
                Some(name) => selection.on_remote(name),
                None => selection,
            });
            files.push(file);
        }
        // A grant can arrive after selection's last disk observation.
        if !self.check_project_nodes() {
            self.scheduler.finish(tier.id, Finish::NotStarted, []);
            return Ok(());
        }
        let timeout = self.config.timeout;
        let workers = match tier.allocation {
            Allocation::Local(n) | Allocation::Remote(Some(n)) => n,
            _ => files.len(),
        };
        let workers = i64::try_from(workers).map_err(io::Error::other)?;
        // Slot order follows pending writes, not adapter ownership. A resumed
        // batch occupies the second slot but uses the warm listing session.
        let beside = self.flight.as_ref().is_some_and(|f| !f.beside);
        let paired_batch = !routed
            && self
                .flight
                .as_ref()
                .is_some_and(|f| f.tier.kind == Kind::Batch || f.beside_batch());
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
        let mut owned = if (lane.is_some() || (routed && tier.kind == Kind::Batch))
            && matches!(
                self.config.hosts[part],
                Spec::Js(squeal_wire::HostRunner::Vitest, _)
            ) {
            Some(match &self.hosts[part] {
                Host::Routed(h) => h.instance(&self.remote, lane.as_deref().unwrap_or("batch"))?,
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
                Host::Js(fast) => self.config.vitest_instance(&self.reg, part, fast)?,
                _ => unreachable!(),
            })
        } else {
            None
        };
        if beside
            && paired_batch
            && owned.as_ref().is_none_or(|host| {
                !host.healthy() || host.omitted() != 0 || host.pid() == self.hosts[part].pid()
            })
        {
            return Err(io::Error::other("unproven beside Vitest instance"));
        }
        let logs = logs::RunLogs::dispatch(
            self.reg.env.temp(),
            matches!(self.hosts[part], Host::Js(_) | Host::Routed(_)),
        )?;
        let mut options = object! {
            "runId" => run.clone(),
            "logDir" => text(logs.writer())?,
            "timeoutMs" => timeout.map_or(Value::Null, |ms| Value::from(ms as i64)),
            "workers" => workers,
            "beforeForce" => true
        };
        if let Value::Object(o) = &mut options {
            if routed {
                o.insert("background", !promoted);
            }
            if let Some(lane) = lane
                && (routed || owned.is_some())
            {
                o.insert("lane", lane);
            }
        }
        let budget = Duration::from_millis(timeout.unwrap_or(3_600_000))
            .saturating_add(self.reg.cancel_timeout());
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
        let call = owned
            .as_mut()
            .unwrap_or(&mut self.hosts[part])
            .run(&files, options, budget);
        if beside && let Some(h) = &self.remote.handoff {
            h.beside(&tier);
        }
        let slot = if let Some(other) = &mut self.flight {
            other.paired_batch = paired_batch;
            &mut self.sibling
        } else {
            &mut self.flight
        };
        *slot = Some(Flight {
            owned,
            coverage: vec![],
            draining: false,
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
            logs,
            files,
            started_at: Some(at),
            tier_load: sample(),
            sequence: seq,
            part,
            call: None,
            cut: None,
            timed_out: false,
            not_started: call.is_err(),
            remote,
            routed,
            machines: HashMap::new(),
            others: Default::default(),
            report: None,
            lost: false,
            learned: None,
            barred: HashSet::new(),
            bar_all: false,
        });
        match call {
            Ok(call) => slot.as_mut().unwrap().call = Some(call),
            Err(e) if paired_batch => {
                // Registration already owns this turn and its charge. Stage
                // NotStarted first; only its exact ack can release either.
                std::mem::swap(&mut self.flight, &mut self.sibling);
                let run = &self.flight.as_ref().unwrap().run;
                self.last_loss = Some(format!("{run}: run launch: {e}"));
                self.reconcile();
                if !beside {
                    // The failed warm send was on the listing session. It
                    // must not fail the next drain; the survivor owns its pass.
                    if let Err(e) = self.retire_hosts() {
                        self.last_loss = Some(format!("retiring launch: {e}"));
                    }
                }
            }
            Err(e) => return Err(io::Error::other(e)),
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
