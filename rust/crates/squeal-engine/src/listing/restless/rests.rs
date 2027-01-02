//! A test rests after a few refused runs. What moved during its own run it can
//! have moved itself, and no event tells of a name that git ignores. So somebody
//! who writes in a folder that it lists is not seen, nor is the end of that. Its
//! folders are looked at while it rests: what moves then, somebody else moves. The
//! test waits until the folder stands still, and then it runs. The folder is listed
//! as before, so an edit or a request has the runs that it had without this.
use super::*;

/// The first look, and the pause after it. Each later one is twice as long.
const PROBE_MS: u64 = 250;
/// So long a request waits for what the first two of them say. Both begin anew while
/// another test that lists the folder runs.
const DOUBT_MS: u64 = 1_000;
/// A test that lists more folders than this only rests.
const MOST: usize = 1_000;
/// What a run started and left behind can write after each run, and the end of
/// that would begin the next. So each time the folder has to stand still for twice
/// as long, and after so many rounds in a row its tests only rest. Somebody else
/// writes at other times too, see `Folder::touched`.
const ROUNDS: u32 = 10;
/// Half of the pause in the second round. In the first a moment is enough.
pub(super) const ROUND_MS: u64 = 500;
/// A round is forgotten after this. A few runs of a slow test take a while.
const KEPT_MS: u64 = 600_000;

pub(super) struct Probe {
    at: u64,
    pause: u64,
    from: u64,
    /// As the first look found it.
    first: Option<Read>,
}

impl Probe {
    fn new(now: u64) -> Self {
        Self {
            at: now + PROBE_MS,
            pause: PROBE_MS,
            from: now,
            first: None,
        }
    }
    pub fn at(&self) -> u64 {
        self.at
    }
}

impl Folder {
    pub(super) fn suspect(&mut self, now: u64) {
        self.probe = (!self.watched() && self.rounds < ROUNDS).then(|| Probe::new(now));
    }
    /// One that is not hidden moved. `own`: a run that lists it can have done that.
    /// The first move after it was listed again is always one of its runs if they
    /// leave somebody behind, and seldom if somebody else writes there.
    pub(super) fn touched(&mut self, own: bool) {
        if std::mem::take(&mut self.untouched) && !own {
            self.rounds = 0;
        }
    }
    /// Somebody asks for a result. A moment of stillness is enough then, and there
    /// is one more round.
    pub(super) fn asked(&mut self, now: u64) {
        self.rounds = self.rounds.min(ROUNDS - 1);
        (self.least, self.eager) = (0, now);
    }
    /// A test that lists it has begun to rest, and nobody knows yet why.
    pub(super) fn in_doubt(&self, now: u64) -> bool {
        let new = |p: &Probe| p.pause == PROBE_MS && now.saturating_sub(p.from) < DOUBT_MS;
        self.probe.as_ref().is_some_and(new)
    }
    pub(super) fn remembers(&self, since: u64) -> bool {
        self.rounds > 0 && since < KEPT_MS
    }
    /// What such a look found. Its tests wait for its end if somebody writes there. Whether
    /// this was the second look, and nobody does.
    pub(super) fn probed(&mut self, read: Option<Read>, now: u64) -> bool {
        let Some(mut probe) = self.probe.take().filter(|_| !self.watched()) else {
            return false;
        };
        if read.is_none() || probe.first.is_some() && read != probe.first {
            // However many tests list it, this is one round.
            let least = match self.rounds {
                0 => 0,
                n => (ROUND_MS << n.min(6)).min(LONGEST_MS),
            };
            self.rounds += 1;
            self.gap = 0;
            self.awaited = true;
            self.watch(now, least);
            (self.seen, self.last) = (read, now);
            return false;
        }
        let second = probe.first.is_some() && probe.pause == PROBE_MS;
        if probe.first.is_none() {
            (self.last, probe.first) = (now, read);
        } else {
            probe.pause *= 2;
        }
        probe.at = now + probe.pause;
        self.probe = Some(probe).filter(|p| p.pause <= LONGEST_MS);
        second
    }
}

impl Listing {
    /// A test that lists these rests now.
    pub(crate) fn suspect(&mut self, dirs: Vec<Directory>, now: u64) {
        if dirs.len() > MOST {
            return;
        }
        for dir in dirs {
            let folder = self.restless.0.entry(dir);
            folder.or_insert_with(|| Folder::new(now)).suspect(now);
        }
    }

    /// The looks at the folders of a test that rests. Those in which the second one
    /// has just found that nobody writes. `own`: a run that is open can have moved
    /// this folder, and its end brings looks of its own.
    pub(crate) fn looked_twice(
        &mut self,
        ledger: &Ledger,
        now: u64,
        own: impl Fn(&Path) -> bool,
    ) -> io::Result<Vec<Directory>> {
        let mut due = vec![];
        for (&dir, folder) in &mut self.restless.0 {
            let Some(probe) = &mut folder.probe else {
                continue;
            };
            if own(path(bare(ledger, dir)?.as_bytes())) {
                *probe = Probe::new(now);
            } else if now >= probe.at {
                due.push((dir, folder));
            }
        }
        if due.is_empty() {
            return Ok(vec![]);
        }
        let root = Root::open(&self.repo.root)?;
        let mut still = vec![];
        for (dir, folder) in due {
            if folder.probed(now_read(&root, bare(ledger, dir)?)?, now) {
                still.push(dir);
            }
        }
        Ok(still)
    }
}
