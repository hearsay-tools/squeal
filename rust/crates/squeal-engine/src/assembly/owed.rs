//! 032-394 (011 C4 as amended for 011-33; 0.1.812 `releaseRunning` and
//! `handover`): keyed work a retired engine selected or queued and did not
//! finish. It is debt at its stored key only. It never becomes a claim, a
//! promotion or idle-delivery debt, and it never moves to a new key. No SQL:
//! the journal reads and writes the rows.
//!
//! A row whose key a revision withdrew (key NULL until an inventory proves
//! it again) carries debt at an unknown key: it runs once on a miss at the
//! proven key and is then settled, like debt at another key.
use super::*;

/// What a retiring engine still owes, each at the key it was selected at.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Handover {
    /// Selections of a flight whose claim the writer may have published.
    pub claimed: Vec<(TestFileRef, String)>,
    /// Queued or unsent work, and inherited debt not yet run.
    pub queued: Vec<(TestFileRef, String)>,
    /// Inherited debt at a withdrawn key, not yet run.
    pub unkeyed: Vec<TestFileRef>,
}

impl WorktreeEngine {
    /// Before the first step: this worktree's rows left `queued`, at their
    /// stored keys (None where a revision withdrew the key).
    pub fn owe(&mut self, rows: impl IntoIterator<Item = (TestFileRef, Option<String>)>) {
        self.owed.extend(rows);
    }

    /// The inherited key of `file`, while no result is known there.
    pub(super) fn owed_at(&self, file: &TestFileRef) -> Option<&str> {
        let key = self.owed.get(file)?.as_deref()?;
        let known = self.outcomes.known(&self.ledger, file);
        (known.and_then(|k| k.key.as_deref()) != Some(key)).then_some(key)
    }

    /// Inherited debt still unrun, for an inventory capture to keep `queued`
    /// at the same key. A live claim still wins with `running`.
    pub fn owed_rows(&self) -> impl Iterator<Item = (&TestFileRef, &str)> {
        self.owed.keys().filter_map(|f| Some((f, self.owed_at(f)?)))
    }

    /// After a complete (not tentative) publication: drop debt for a file no
    /// longer listed or now at another key. Such a file ran on a miss, if at
    /// all, as its own work; the old key's debt does not transfer (395).
    pub(super) fn settle_owed(&mut self, next: &Inventory) {
        let ledger = &self.ledger;
        self.owed.retain(|file, key| {
            next.index
                .as_ref()
                .and_then(|i| i.get(ledger, file))
                .is_some_and(|k| key.as_ref() == Some(&k.key))
        });
    }

    /// Unmade inputs have no reusable key: such a file is never handed over,
    /// as 0.1.812 `requeueFile` skips an unkeyed file. Unlisted yet: keyed.
    fn keyed(&self, file: &TestFileRef) -> bool {
        let Some(key) = self
            .inventory
            .index
            .as_ref()
            .and_then(|i| i.get(&self.ledger, file))
        else {
            return true;
        };
        if self.tentative_inventory() {
            !self.unresolved_dormant(file)
        } else {
            key.unmade.is_empty()
        }
    }

    /// Before shutdown. The writer must skip a row whose key moved or whose
    /// result is already committed at that key, even if its ack was lost.
    pub fn handover(&self) -> Handover {
        let mut out = Handover::default();
        for f in self.flight.iter().chain(&self.sibling) {
            // A stop's cancel bars the whole flight: bars are not completion.
            let selected = f.tier.files.iter().zip(&f.files).filter_map(|(&id, file)| {
                let work = self.scheduler.selected(f.tier.id, id)?;
                Some((file.clone(), work.key.clone()))
            });
            if f.unsent.is_some() {
                out.queued.extend(selected);
            } else {
                out.claimed.extend(selected);
            }
        }
        for w in self.scheduler.queued() {
            if self.inventory.contains(w.id) {
                out.queued
                    .push((self.inventory.file(&self.ledger, w.id), w.key.clone()));
            }
        }
        let named = |out: &Handover, file: &TestFileRef| {
            out.claimed
                .iter()
                .chain(&out.queued)
                .any(|(f, _)| f == file)
        };
        for (file, key) in self.owed_rows() {
            if !named(&out, file) {
                out.queued.push((file.clone(), key.to_owned()));
            }
        }
        for (file, key) in &self.owed {
            if key.is_none() && !named(&out, file) {
                out.unkeyed.push(file.clone());
            }
        }
        out.claimed.retain(|(f, _)| self.keyed(f));
        out.queued.retain(|(f, _)| self.keyed(f));
        out.unkeyed.retain(|f| self.keyed(f));
        out
    }
}
