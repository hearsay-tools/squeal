//! `snapshot-shape.ts`'s daemon parts (spec 014 D1, D8): a found daemon as the snapshot shows it,
//! with its work, consumers, test processes and runner hosts, and the pids a repository's total
//! sums.

use std::cell::OnceCell;

use crate::model::discover::FoundDaemon;
use crate::model::measure::{ProcessCost, sum_costs};
use crate::model::pids::PidMap;
use crate::model::types::TestProcessModel;
use crate::model::work::{DaemonWork, Phase, phase_text};
use crate::model::worktrees::ServedWorktree;
use crate::ticks_to_ms;

use super::machines::{MachineRecord, machine_of, read_machines_at};
use super::model::FlagFindings;
use super::shape::{
    Cost, PsConsumer, PsDaemon, PsDescendant, PsDescendants, PsRunnerHost, PsTestProcess, PsWork,
};
use super::shape_of::WindowRead;

pub(super) fn costs_of<'c>(costs: &'c PidMap<ProcessCost>, pids: &[f64]) -> Vec<&'c ProcessCost> {
    pids.iter().filter_map(|p| costs.get(*p)).collect()
}

/// What shapes each daemon of one snapshot.
pub(super) struct Daemons<'r, 'a, P> {
    pub r: &'r WindowRead<'a>,
    pub findings: &'r FlagFindings,
    pub full: bool,
    /// `phaseOn(source)`.
    pub phase: P,
    pub ticks: f64,
    /// The remote machines, read once and only when a remote host is there to name.
    pub machines: OnceCell<Vec<MachineRecord>>,
}

impl<P: Fn(&FoundDaemon, Option<&DaemonWork>, f64) -> Phase> Daemons<'_, '_, P> {
    fn start_of(&self, start_ticks: f64) -> Option<f64> {
        let boot = self.r.boot_time?;
        Some(boot + ticks_to_ms(start_ticks, self.ticks))
    }

    fn machines(&self) -> &[MachineRecord] {
        self.machines.get_or_init(|| {
            let path = self.r.model.places.remote_machines.as_deref();
            path.map_or_else(Vec::new, read_machines_at)
        })
    }

    fn process_of(&self, p: &TestProcessModel) -> PsTestProcess {
        let (table, costs) = (&self.r.model.first.sample.table, &self.r.costs);
        let row = table.get(p.pid);
        let sum = sum_costs(&costs_of(costs, &p.descendants));
        let list = self.full.then(|| {
            p.descendants
                .iter()
                .map(|pid| PsDescendant {
                    pid: *pid,
                    comm: table.get(*pid).map(|r| r.comm.clone()).unwrap_or_default(),
                    cost: Cost::of(costs.get(*pid)),
                })
                .collect()
        });
        PsTestProcess {
            pid: p.pid,
            lane: p.lane.clone(),
            runner: p.runner.clone(),
            run_id: p.run_id.clone(),
            files: p.files.clone(),
            escaped: p.escaped,
            cost: Cost::of(costs.get(p.pid)),
            nice: row.map_or(0.0, |r| r.nice),
            started_at: row.and_then(|r| self.start_of(r.start_ticks)),
            descendants: PsDescendants {
                count: p.descendants.len() as f64,
                sum,
                list,
            },
            flags: self
                .findings
                .processes
                .get(p.pid)
                .cloned()
                .unwrap_or_default(),
        }
    }

    fn hosts_of(&self, pid: f64, worktree_id: Option<&str>) -> Option<Vec<PsRunnerHost>> {
        let first = &self.r.model.first;
        let hosts: Vec<_> = first
            .attribution
            .hosts
            .iter()
            .flatten()
            .filter(|h| h.daemon_pid == pid)
            .collect();
        if hosts.is_empty() {
            return None;
        }
        let host = |h: &&crate::model::types::RunnerHostModel| PsRunnerHost {
            pid: h.pid,
            runner: h.runner.clone(),
            target: h.target.clone(),
            machine: h
                .target
                .as_deref()
                .and_then(|t| machine_of(self.machines(), Some(t), worktree_id)),
            started_at: (first.sample.table.get(h.pid)).and_then(|r| self.start_of(r.start_ticks)),
            cost: Cost::of(self.r.costs.get(h.pid)),
        };
        Some(hosts.iter().map(host).collect())
    }

    /// The daemon `d` as the snapshot shows it.
    pub fn daemon_of(&self, d: &FoundDaemon) -> PsDaemon {
        let model = &self.r.model;
        let findings = self.findings;
        let pid = d.row.pid;
        // A lock the first `/proc/locks` reading missed has its store read at the second.
        let work: Option<&DaemonWork> =
            (model.first.work.get(pid)).or_else(|| model.second.work.get(pid));
        let own = phase_text((self.phase)(d, work, model.now));
        let state = findings.states.get(pid).cloned();
        let served = self.r.served.get(pid);
        let mut shown = work_of(work, findings.drain_left_ms.get(pid).copied());
        if let Some(served) = served {
            shown.pending = sum(served, |w| w.pending);
            shown.on_request = sum(served, |w| w.on_request);
            shown.running = sum(served, |w| w.running);
        }
        PsDaemon {
            pid,
            phase: own,
            state: state.unwrap_or_else(|| own.to_owned()),
            worktree_id: d.worktree_id.clone(),
            root: d.root.clone(),
            // A checkout's `dist` names no version; its store row's own record does.
            version: d.version.clone().or_else(|| {
                work.and_then(|w| w.record.as_ref())
                    .map(|r| r.squeal_version.clone())
            }),
            harness: d.harness.clone(),
            started_at: self.start_of(d.row.start_ticks),
            cost: Cost::of(self.r.costs.get(pid)),
            permits: (model.pool.pool.held)
                .map(|_| model.pool.permits.get(pid).copied().unwrap_or(0.0)),
            work: shown,
            consumers: work.map_or_else(Vec::new, |w| {
                w.consumers
                    .iter()
                    .map(|c| PsConsumer {
                        harness_pid: c.harness.as_ref().map(|h| h.pid),
                        alive: c.alive,
                        version: c.version.clone(),
                    })
                    .collect()
            }),
            processes: (model.first.attribution.processes.iter())
                .filter(|p| p.daemon_pid == pid)
                .map(|p| self.process_of(p))
                .collect(),
            flags: findings.daemons.get(pid).cloned().unwrap_or_default(),
            hosts: self.hosts_of(pid, d.worktree_id.as_deref()),
            worktrees: d.is_native().then(|| served.cloned()),
        }
    }

    /// The daemons, their test processes and their descendants, and their runner hosts: what a
    /// total sums.
    pub fn pids_of(&self, daemons: &[PsDaemon]) -> Vec<f64> {
        let processes = &self.r.model.first.attribution.processes;
        // The last attribution of a pid wins, as a `Map` keeps it.
        let below = |pid: f64| -> Vec<f64> {
            (processes.iter().rev().find(|p| p.pid == pid))
                .map(|p| p.descendants.clone())
                .unwrap_or_default()
        };
        let mut pids: Vec<f64> = daemons.iter().map(|d| d.pid).collect();
        for p in daemons.iter().flat_map(|d| &d.processes) {
            pids.push(p.pid);
            pids.extend(below(p.pid));
        }
        let hosts = daemons.iter().flat_map(|d| d.hosts.iter().flatten());
        pids.extend(hosts.map(|h| h.pid));
        pids
    }
}

/// `None` when one of them is unknown.
fn sum(served: &[ServedWorktree], of: fn(&ServedWorktree) -> Option<f64>) -> Option<f64> {
    served.iter().map(of).sum()
}

/// `workOf`: `drainLeftMs` is the drain the flags found.
fn work_of(work: Option<&DaemonWork>, drain_left_ms: Option<f64>) -> PsWork {
    PsWork {
        pending: work.map(|w| w.pending),
        on_request: None,
        running: work.map(|w| w.running),
        tiers: work.map_or_else(Vec::new, |w| w.tiers.clone()),
        checkpoints: work.map_or_else(Vec::new, |w| w.checkpoints.clone()),
        departed_at: work.and_then(|w| w.departed_at),
        drain_left_ms,
        last_used_at: work.and_then(|w| w.last_use).map(|u| u.used_at),
    }
}
