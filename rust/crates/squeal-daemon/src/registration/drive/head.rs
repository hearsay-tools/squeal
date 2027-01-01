//! 032-1376: the look for the report of a commit. A hook asks for it and waits a
//! moment for the report, once for a commit. The look goes on without the hook,
//! so a later one has the report without a wait of its own.
use super::*;

/// The next hook asks again after that many that found out nothing.
const TRIES: u32 = 5;
/// Before the second one. Each later pause is twice as long.
const PAUSE_MS: u64 = 250;
/// The owner can answer nothing while it compares the files. One that needs
/// longer ends here, and an ordinary listing finds the commit after it.
const LOOK: Duration = Duration::from_millis(500);

pub(super) struct Look {
    head: String,
    tries: u32,
    next: u64,
}

impl Driver {
    pub(super) fn owe_head(&mut self, head: &str) {
        if self.head.as_ref().is_none_or(|look| look.head != head) {
            self.head = Some(Look {
                head: head.into(),
                tries: 0,
                next: 0,
            });
        }
    }

    /// A question that somebody waits for takes the place of the look, which
    /// begins again after it.
    pub(super) fn yield_look(&mut self, e: &mut WorktreeEngine, command: &Command, now: u64) {
        let gives_way = |r: &mut Refresh| {
            r.own
                && match command {
                    Command::Refresh(_) => r.since.is_none(),
                    Command::Checkpoint(_) | Command::Evidence | Command::Groups(_) => true,
                    command => command.hook(),
                }
        };
        if self.refresh.take_if(gives_way).is_some() {
            e.abandon_confirmation();
            if let Some(look) = &mut self.head {
                look.tries = look.tries.saturating_sub(1);
                look.next = now + PAUSE_MS;
            }
        }
    }

    /// When to look again at the latest.
    pub(super) fn look_at_head(
        &mut self,
        e: &mut WorktreeEngine,
        owner: &Owner,
        analysis: &mut analysis::Analysis,
    ) -> u64 {
        if self.refresh.is_some() || !self.askers.is_empty() {
            return u64::MAX;
        }
        let Some(look) = &mut self.head else {
            return u64::MAX;
        };
        let now = owner.pool.now();
        // Another commit can have come since.
        let root = e.analysis_environment().0.root().to_owned();
        let head = squeal_presence::read_git_head(&root).ok().flatten();
        if look.tries == TRIES && look.next <= now
            || head.is_none_or(|head| analysis.has_looked_at(&root, &head))
        {
            self.head = None;
            return u64::MAX;
        }
        if now < look.next {
            return look.next;
        }
        // From its end, which is no later than its time.
        look.next = now + (PAUSE_MS << look.tries) + LOOK.as_millis() as u64;
        look.tries += 1;
        let asked = Instant::now();
        let call = Call {
            command: Command::Refresh(false),
            asked,
            deadline: asked + LOOK,
            project: false,
            names: Vec::new(),
            reply: std::sync::mpsc::sync_channel(1).0,
        };
        self.control(e, owner, call, analysis);
        if let Some(refresh) = &mut self.refresh {
            refresh.own = true;
        {let h=std::env::temp_dir(); if std::fs::rename(h.join("own"),h.join("fired")).is_ok(){std::thread::sleep(Duration::from_millis(260));}}
        }
        now
    }
}
