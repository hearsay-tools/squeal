//! The fake host agent: what the daemon's agent thread will do with the
//! bridge's notices, over the real 359 policy and in-memory permits.
use super::*;

/// The host agent's half, as the daemon will drive it: the real 359 policy
/// over in-memory permits. Foreign marks stand for other daemons' leases.
pub(super) struct Agent {
    pub(super) ex: Exchange,
    pub(super) pool: host::Pool,
    /// Live leases by bridge token.
    pub(super) leases: BTreeMap<u64, host::LeaseId>,
    pub(super) token: u64,
    /// Refused live demands, looked at again after a change or 2 s.
    pub(super) refused: Vec<(Root, u64, host::Ask)>,
    pub(super) relook: bool,
    pub(super) refused_at: u64,
    pub(super) foreign: Vec<host::Mark>,
    pub(super) edit: Option<host::EditId>,
    /// Leave demands unanswered (pending, not refused) while set.
    pub(super) hold: bool,
    /// The pool cannot be used: each demand fails while set.
    pub(super) broken: bool,
    /// Every statement of workers that run here without a permit.
    pub(super) stated: Vec<usize>,
    unanswered: Vec<(Root, u64, host::Ask)>,
    /// Every demand as `(purpose, want, least, kind)`.
    pub(super) demands: Vec<(Purpose, usize, usize, host::Kind)>,
    /// Every installed stage's grant and every Busy answer (0).
    pub(super) answers: Vec<usize>,
    pub(super) released: Vec<u64>,
}
impl Agent {
    pub(super) fn new(ex: Exchange, cap: Cap) -> Self {
        Self {
            ex,
            pool: host::Pool::new(config(cap), None, None, WALL),
            leases: BTreeMap::new(),
            token: 0,
            refused: vec![],
            relook: false,
            refused_at: 0,
            foreign: vec![],
            edit: None,
            hold: false,
            broken: false,
            stated: vec![],
            unanswered: vec![],
            demands: vec![],
            answers: vec![],
            released: vec![],
        }
    }
    /// The daemon's registration of `root`: its permanent widths.
    pub(super) fn limits(&mut self, root: Root) {
        let most = self.pool.most();
        let budget = host::backlog_share_slots(self.pool.ceiling(), most, 1);
        assert!(self.ex.limits(root, Limits { most, budget }));
    }
    /// Another daemon holding `grant` permits.
    pub(super) fn foreign(&mut self, grant: usize) {
        self.foreign = vec![host::Mark {
            id: "other".into(),
            want: grant,
            grant,
            since: Some(WALL),
            slow: false,
            least: 1,
            project: None,
            cores: None,
            background: None,
        }];
    }
    pub(super) fn clear_foreign(&mut self) {
        self.foreign.clear();
        self.relook = true;
    }
    fn free(&self) -> usize {
        let used: usize = self.foreign.iter().map(|m| m.grant).sum::<usize>()
            + (self.leases.values())
                .filter_map(|l| self.pool.grant(*l))
                .sum::<usize>();
        self.pool.config().host_slots.saturating_sub(used)
    }
    pub(super) fn held(&self) -> usize {
        (self.leases.values())
            .filter_map(|l| self.pool.grant(*l))
            .sum()
    }
    pub(super) fn round(&mut self, now: u64) {
        let wall = WALL + now as i64;
        for n in self.ex.poll(now) {
            match n {
                Notice::Withdrawn { generation, .. } => {
                    self.refused.retain(|r| r.1 != generation);
                    self.unanswered.retain(|r| r.1 != generation);
                    let _ = self.pool.withdraw(wall);
                }
                Notice::Release { token, .. } => {
                    if let Some(lease) = self.leases.remove(&token) {
                        let _ = self.pool.release(lease, wall);
                        self.released.push(token);
                    }
                    self.relook = true;
                }
                Notice::Shrink { token, workers, .. } => {
                    if let Some(lease) = self.leases.get(&token) {
                        let _ = self.pool.shrink(*lease, workers, wall);
                    }
                    self.relook = true;
                }
                Notice::Claimed { .. } | Notice::Quiet { .. } | Notice::Retired { .. } => {}
                Notice::Running { workers, .. } => {
                    self.stated.push(workers);
                    if let Some(edit) = self.edit.take() {
                        let _ = self.pool.end(edit, wall);
                    }
                    if workers > 0 {
                        self.edit = self.pool.running(workers, wall).map(|(e, _)| e);
                    }
                }
                Notice::Demand {
                    root,
                    generation,
                    purpose,
                    ask,
                } => {
                    self.demands.push((purpose, ask.want, ask.least, ask.kind));
                    self.unanswered.push((root, generation, ask));
                }
            }
        }
        if !self.hold {
            for (root, generation, ask) in std::mem::take(&mut self.unanswered) {
                self.look(now, root, generation, ask);
            }
        }
        if !self.refused.is_empty() && (self.relook || now >= self.refused_at + 2_000) {
            self.relook = false;
            for (root, generation, ask) in std::mem::take(&mut self.refused) {
                self.look(now, root, generation, ask);
            }
        }
    }
    fn look(&mut self, now: u64, root: Root, generation: u64, ask: host::Ask) {
        let wall = WALL + now as i64;
        if self.broken {
            self.ex.refused(now, root, generation, Answer::Failed);
            return;
        }
        let Some(plan) = self.pool.look(ask, &self.foreign, wall) else {
            return;
        };
        let taken = (plan.seek + plan.reserve).min(self.free());
        let kept = plan.keep(taken);
        let settled = self.pool.settle(plan, kept, |_| Ok::<(), ()>(())).unwrap();
        let Some(lease) = settled.lease else {
            self.answers.push(0);
            if self.ex.refused(now, root, generation, Answer::Busy) == Reply::Installed {
                self.refused.push((root, generation, ask));
                self.refused_at = now;
            } else {
                let _ = self.pool.withdraw(wall);
            }
            return;
        };
        self.token += 1;
        match self
            .ex
            .staged(now, root, generation, self.token, settled.grant)
        {
            Reply::Installed => {
                self.answers.push(settled.grant);
                self.leases.insert(self.token, lease);
            }
            Reply::Stale => {
                let _ = self.pool.release(lease, wall);
            }
        }
    }
}
