//! The owner's side: look, record a demand, claim. Called only under the
//! pool mutex from `Turn::offer`, `Permit::back` and rooted analysis.

use super::{Answer, Bridge, Hold, INTEREST_MS, RunId, Stage, Wanted, host};

/// What the host allows an owner's ask now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::capacity) enum Cap {
    /// The pool failed for this demand: clone accounting alone (TS runs
    /// the tier without a grant).
    Clone,
    /// A stage for exactly this demand, unclaimed.
    Staged { token: u64, grant: usize },
    /// No answer yet. Not a refusal.
    Pending,
    /// The agent's look took nothing.
    Refused,
}

impl Bridge {
    /// What `ask` of `flight` may take now. Pure: records nothing. A demand
    /// with another key is not this ask's: pending.
    pub(in crate::capacity) fn look(
        &self,
        owner: u64,
        flight: u64,
        ask: host::Ask,
        now: u64,
    ) -> Cap {
        if self.lost.is_some() {
            return Cap::Clone;
        }
        let Some(root) = self.roots.get(&owner) else {
            return Cap::Pending;
        };
        let Some(w) =
            (root.wanted.iter()).find(|w| w.flight == flight && w.ask == ask && w.expires > now)
        else {
            return Cap::Pending;
        };
        let staged =
            (root.holds.iter()).find(|h| h.generation == w.generation && h.stage == Stage::Staged);
        match (staged, w.answer) {
            (Some(h), _) => Cap::Staged {
                token: h.token,
                grant: h.grant,
            },
            (None, Some(Answer::Failed)) => Cap::Clone,
            (None, Some(Answer::Busy)) => Cap::Refused,
            (None, None) => Cap::Pending,
        }
    }

    /// A real offer renews the demand of `flight` for `ask`, or replaces it
    /// with a new generation (withdrawing the old one first). Identical
    /// renewals neither wake the agent nor count a generation.
    pub(in crate::capacity) fn want(&mut self, owner: u64, flight: u64, ask: host::Ask, now: u64) {
        let expires = now.saturating_add(INTEREST_MS);
        let answered = self.lost.is_none(); // Nobody would answer it.
        let Some(root) = (self.roots.get_mut(&owner)).filter(|r| answered && !r.retired) else {
            return;
        };
        // A lapsed demand is never renewed, even before a sweep removed it.
        let live = |w: &&mut Wanted| w.flight == flight && w.ask == ask && w.expires > now;
        if let Some(w) = root.wanted.iter_mut().find(live) {
            w.expires = w.expires.max(expires);
            return;
        }
        self.withdraw(owner, flight);
        self.generation = self
            .generation
            .checked_add(1)
            .expect("host demand generation");
        self.stats.generations += 1;
        let generation = self.generation;
        let root = self.roots.get_mut(&owner).unwrap();
        root.wanted.push(Wanted {
            flight,
            generation,
            ask,
            expires,
            sent: false,
            answer: None,
        });
        self.wake();
    }

    /// Whether `flight`'s live demand for `ask` was refused. Only such a
    /// demand renews without clone room: it holds no stage (H2).
    pub(in crate::capacity) fn parked(&self, owner: u64, flight: u64, ask: host::Ask) -> bool {
        self.roots.get(&owner).is_some_and(|r| {
            (r.wanted.iter())
                .any(|w| w.flight == flight && w.ask == ask && w.answer == Some(Answer::Busy))
        })
    }

    /// Takes the stage: it stops expiring and its demand is served. `tier`:
    /// the running tier it is for, None for the one a turn may still start.
    pub(in crate::capacity) fn claim(&mut self, owner: u64, token: u64, tier: Option<RunId>) {
        let Some(root) = self.roots.get_mut(&owner) else {
            return;
        };
        let Some(h) = root.holds.iter_mut().find(|h| h.token == token) else {
            return;
        };
        h.stage = Stage::Claimed;
        h.tier = tier;
        let generation = h.generation;
        root.wanted.retain(|w| w.generation != generation);
        root.failed = false;
        self.stats.claims += 1;
        self.wake();
    }

    /// An analysis claim is its permit's lease at once.
    pub(in crate::capacity) fn hold(&mut self, owner: u64, token: u64, workers: usize) {
        self.claim(owner, token, None);
        if let Some(h) =
            (self.roots.get_mut(&owner)).and_then(|r| r.holds.iter_mut().find(|h| h.token == token))
        {
            h.stage = Stage::Held;
            h.grant = h.grant.min(workers);
        }
    }

    /// An analysis permit ended: release its token if still held.
    pub(in crate::capacity) fn release(&mut self, owner: u64, token: u64) {
        let Some(root) = self.roots.get_mut(&owner) else {
            return;
        };
        if let Some(i) = root.holds.iter().position(|h| h.token == token) {
            root.holds.remove(i);
            root.releases.push(token);
            self.stats.releases += 1;
            self.wake();
        }
    }

    /// Installs the agent's stage for a live, unanswered-or-refused demand.
    pub(super) fn install(
        &mut self,
        owner: u64,
        generation: u64,
        token: u64,
        grant: usize,
    ) -> bool {
        let Some(root) = self.roots.get_mut(&owner).filter(|r| !r.retired) else {
            return false;
        };
        let Some(w) = root.wanted.iter_mut().find(|w| w.generation == generation) else {
            return false;
        };
        if grant < w.ask.least.max(1)
            || w.answer == Some(Answer::Failed)
            || root.holds.iter().any(|h| h.generation == generation)
        {
            return false;
        }
        w.answer = None;
        root.holds.push(Hold {
            token,
            flight: w.flight,
            tier: None,
            generation,
            grant,
            stage: Stage::Staged,
            claim_sent: false,
            sent_grant: grant,
        });
        true
    }
}
