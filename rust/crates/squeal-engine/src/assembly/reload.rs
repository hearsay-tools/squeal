//! A runner reads a configuration once, so a change of what it read needs a
//! new process (032-1096, 032-1360). The configuration can write such a file
//! itself, by a process that it starts, and then each start asks for the next.
//! Whether a load was true only the runner knows, which compares what it read
//! with what is there. Here the starts get rarer while none lasts.
use super::*;
use crate::revision::Content;
use squeal_json::Object;

/// So many starts in a row follow at once when files moved as they loaded.
const AT_ONCE: u32 = 3;
/// And so many when that was later: somebody can be at work on such a file.
const EDITS_AT_ONCE: u32 = 8;
/// Something moved so soon after a start: the start can have moved it.
const SOON_MS: u64 = 10_000;
const PAUSE_MS: u64 = 2_000;
const NEAR_MS: u64 = 2 * PAUSE_MS;
const LONGEST_MS: u64 = 300_000;

#[derive(Default)]
pub(super) struct Reloads {
    /// So many in a row, each soon after the one before.
    row: u32,
    /// Of these, the last ones in which files moved as they loaded.
    unsure: u32,
    /// The last hosts said from their start that files moved meanwhile.
    moved: bool,
    /// What the last one said that its load moved itself.
    loads: Option<Value>,
    /// Runs on such a host were refused, and nothing else need be wrong.
    refused: bool,
    /// When the present hosts were first seen.
    since: Option<u64>,
    /// They are to be replaced at this moment.
    due: Option<u64>,
}

impl Reloads {
    /// The hosts are there. `moved`: one says so from its start. True: the
    /// first ones since a refusal that do not.
    fn seen(&mut self, now: u64, moved: bool) -> bool {
        if self.since.is_some() {
            return false;
        }
        (self.since, self.moved) = (Some(now), moved);
        self.unsure = if moved {
            self.unsure.saturating_add(1)
        } else {
            0
        };
        !moved && std::mem::take(&mut self.refused)
    }
    /// Nothing is worth a start until the next hosts, which are near.
    pub fn is_near(&self, now: u64) -> bool {
        (self.due).is_some_and(|due| due > now && due - now <= NEAR_MS)
    }
    fn ask(&mut self, now: u64) {
        if self.due.is_none() {
            let since = *self.since.get_or_insert(now);
            if now.saturating_sub(since) >= SOON_MS {
                (self.row, self.unsure) = (0, 0);
            }
            let pause = |row: u32, at_once: u32| match row.checked_sub(at_once) {
                None => 0,
                Some(n) => (PAUSE_MS << n.min(16)).min(LONGEST_MS),
            };
            let pause = pause(self.row, EDITS_AT_ONCE).max(pause(self.unsure, AT_ONCE + 1));
            self.due = Some(now.saturating_add(pause));
        }
    }
    fn begins(&mut self, now: u64) -> bool {
        let begins = self.due.is_some_and(|due| due <= now);
        if begins {
            self.row = self.row.saturating_add(1);
            (self.since, self.due) = (None, None);
        }
        begins
    }
    /// An edit, and not of these hosts as they started. It can be the repair.
    pub fn edited(&mut self, now: u64) {
        let of_start = |since| now.saturating_sub(since) < SOON_MS;
        if self.due.is_some() && !self.since.is_some_and(of_start) {
            (self.row, self.unsure, self.due) = (0, 0, Some(now));
        }
    }
    /// For the process that starts next: what the one before it left.
    pub fn before(&self) -> Option<Value> {
        if self.row == 0 && !self.moved && self.loads.is_none() {
            return None;
        }
        let mut out = Object::new();
        if self.moved {
            out.insert("moved", true);
        }
        if let Some(loads) = &self.loads {
            out.insert("loads", loads.clone());
        }
        Some(out.into())
    }
}

impl WorktreeEngine {
    /// Another process is asked for, or has been. True: now.
    pub(super) fn reloads(&mut self) -> bool {
        if self.hosts.is_empty() || self.restart {
            (self.reload.since, self.reload.due) = (None, None);
            return false;
        }
        for js in self.hosts.iter().filter_map(|h| match h {
            Host::Js(js) if js.started().adapter.name.as_str() == Some("vitest") => Some(js),
            _ => None,
        }) {
            if js.values().loads != self.reload.loads {
                self.reload.loads.clone_from(&js.values().loads);
            }
        }
        let asks = |h: &Host| matches!(h, Host::Js(js) if js.values().restart_host);
        let asked = self.hosts.iter().any(asks);
        if self.reload.seen(self.now, asked) {
            self.scheduler.try_again();
        }
        if asked {
            self.reload.refused = true;
            self.reload.ask(self.now);
        }
        self.reload.begins(self.now)
    }
    /// The files of this pass need one.
    pub(super) fn asks_to_reload(&mut self) -> bool {
        self.reload.ask(self.now);
        self.reload.begins(self.now)
    }
    /// When the next one is due.
    pub(super) fn next_reload(&self) -> u64 {
        self.reload.due.unwrap_or(u64::MAX)
    }
    /// It was an input until the configuration's own doing changed it (`HostValues::settled`).
    pub(super) fn was_settled(&self, id: PathId) -> bool {
        let name = self.ledger.paths().resolve(id);
        let Some(name) = name.and_then(|n| str::from_utf8(n).ok()) else {
            return false;
        };
        let has =
            |h: &Host| matches!(h, Host::Js(js) if js.values().settled.iter().any(|s| s == name));
        self.hosts.iter().any(has)
    }
    /// Every process that runs this has read the file as it now is. One that
    /// begins to read it does not count: it compares for itself.
    pub(super) fn read_as_it_is(&self, id: PathId, now: Content) -> bool {
        let name = self.ledger.paths().resolve(id);
        let Some(name) = name.and_then(|n| str::from_utf8(n).ok()) else {
            return false;
        };
        let now = match now {
            Content::Unknown => return false,
            Content::Absent => None,
            Content::Present(hash) => Some(hash),
        };
        let read = self.hosts.iter().filter_map(|h| match h {
            Host::Js(js) => js.values().read_as.get(name),
            _ => None,
        });
        let mut read = read.peekable();
        read.peek().is_some() && read.all(|hash| hash.as_deref() == now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each start is asked for the next one after `ms`, and says what it is given.
    fn starts(ms: u64, until: u64, unsure: impl Fn(usize) -> bool) -> Vec<u64> {
        let (mut r, mut now, mut at) = (Reloads::default(), 0, vec![]);
        while now < until {
            r.seen(now, unsure(at.len()));
            r.ask(now + ms);
            now = r.due.unwrap();
            assert!(r.begins(now));
            at.push(now);
        }
        at
    }
    #[test]
    fn starts_that_do_not_last_get_rarer() {
        let at = starts(1_000, 60_000, |_| true);
        assert_eq!(
            at,
            [1_000, 2_000, 3_000, 6_000, 11_000, 20_000, 37_000, 70_000]
        );
        // At least every five minutes, and never an overflow.
        let all = starts(1_000, 100_000_000, |_| true);
        let gaps = all.windows(2).map(|w| w[1] - w[0]);
        assert_eq!(gaps.max(), Some(LONGEST_MS + 1_000));
    }
    #[test]
    fn edits_one_after_another_start_at_once_but_not_without_end() {
        // One of them is saved while the process loads.
        for unsure in [usize::MAX, 4] {
            let at = starts(1_500, 60_000, |n| n == unsure);
            let gaps: Vec<_> = at.windows(2).map(|w| w[1] - w[0]).collect();
            assert!(gaps[..7].iter().all(|gap| *gap == 1_500), "{gaps:?}");
            assert_eq!(gaps[7..10], [3_500, 5_500, 9_500]);
        }
    }
    #[test]
    fn an_edit_of_somebody_starts_at_once() {
        let at = starts(SOON_MS, 200_000, |_| false);
        assert!(at.windows(2).all(|w| w[1] - w[0] == SOON_MS), "{at:?}");
    }
    #[test]
    fn asked_twice_it_keeps_its_moment() {
        let mut r = Reloads {
            unsure: 5,
            since: Some(0),
            ..Default::default()
        };
        r.ask(100);
        r.ask(3_000);
        assert_eq!(r.due, Some(4_100));
        assert!(!r.begins(4_099) && r.begins(4_100) && !r.begins(4_100));
    }
    #[test]
    fn a_later_edit_ends_the_pause() {
        let mut r = Reloads::default();
        r.seen(0, true);
        (r.row, r.due) = (9, Some(200_000));
        r.edited(SOON_MS - 1);
        assert!(!r.begins(SOON_MS));
        r.edited(SOON_MS);
        assert!(r.begins(SOON_MS));
        assert_eq!(r.row, 1);
    }
    #[test]
    fn only_a_start_in_which_files_moved_is_tried_again() {
        let mut r = Reloads::default();
        for (moved, again) in [(false, false), (true, true), (true, true), (false, false)] {
            r.seen(0, moved);
            assert_eq!(r.moved, again);
            // Asked later, it was no fault of the start.
            r.seen(5, true);
            r.ask(5);
            assert!(r.begins(u64::MAX));
            assert_eq!(r.before().unwrap()["moved"], Value::Bool(again));
        }
    }
}
