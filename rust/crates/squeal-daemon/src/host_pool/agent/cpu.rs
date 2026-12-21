//! The clone's one CPU split (032-375) on the agent (row 032-388): readers
//! from actual registration, one share per resolved pool, weights from the
//! executing work, and one sample per round before any driver read.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::super::Worktree;
use super::super::cpu::{CloneSplit, Share};
use super::{Agent, Weight};

/// The split and the live share of each resolved pool with its last weight.
pub(super) struct Cpu {
    pub(super) split: CloneSplit,
    shares: BTreeMap<(PathBuf, String), (Share, usize)>,
}

impl Cpu {
    pub(super) fn new(split: CloneSplit) -> Self {
        Self {
            split,
            shares: BTreeMap::new(),
        }
    }

    /// Gives `worktree` a new share's readers, replacing any it carried: the
    /// split is the clone's one source. The share is kept only if the driver
    /// keeps its readers (see [`Cpu::adopt`]).
    pub(super) fn supply(&mut self, worktree: &mut Worktree) -> Share {
        let readers = self.split.readers();
        worktree.tree = readers.tree;
        worktree.host = readers.host;
        readers.share
    }

    /// After the driver served a registration of `key`: a share whose
    /// readers the new pool kept is the key's live share. A joining
    /// incarnation's readers were dropped, so its share is dead and the live
    /// pool's share stays.
    pub(super) fn adopt(&mut self, key: (PathBuf, String), share: Share) {
        if share.live() {
            self.shares.insert(key, (share, 0));
        }
    }

    fn any_live(&self) -> bool {
        self.shares.values().any(|(s, _)| s.live())
    }
}

impl Agent {
    /// What the split was last told per resolved pool with a live share,
    /// zeros included; empty without a split or a source.
    pub fn weighed(&self) -> Vec<Weight> {
        let Some(cpu) = self.cpu.as_ref() else {
            return Vec::new();
        };
        (cpu.shares.iter())
            .filter(|(_, (share, _))| share.live())
            .map(|((dir, id), (_, workers))| Weight {
                dir: dir.clone(),
                id: id.clone(),
                workers: *workers,
            })
            .collect()
    }

    /// Reads the clone's source once, before the round's first driver call,
    /// while any pool holds a share. The split skips a read closer than
    /// `SAMPLE_GAP_MS` to the last one. No deadline is added for it.
    pub(super) fn sample(&mut self) {
        if let Some(cpu) = self.cpu.as_mut()
            && cpu.any_live()
        {
            cpu.split.sample();
        }
    }

    /// Weighs each live share to its pool's executing workers when they
    /// changed (0 when none run), and forgets dead shares.
    pub(super) fn reweigh(&mut self) {
        if self.cpu.is_none() {
            return;
        }
        let weights: BTreeMap<(PathBuf, String), usize> = (self.weights().into_iter())
            .map(|w| ((w.dir, w.id), w.workers))
            .collect();
        let Some(cpu) = self.cpu.as_mut() else {
            return;
        };
        cpu.shares.retain(|_, (share, _)| share.live());
        for (key, (share, last)) in &mut cpu.shares {
            let workers = weights.get(key).copied().unwrap_or(0);
            if workers != *last {
                cpu.split.weigh(share, workers);
                *last = workers;
            }
        }
    }
}
