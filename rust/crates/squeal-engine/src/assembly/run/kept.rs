//! 032-1407. The batches of a named check use one runner process, as in the
//! stable. Between two of them it waits here: at most one in a worktree.
use super::*;

/// How long one waits for the next batch (TS `SLOW_RELEASE_MS`).
const WAITS_MS: u64 = 60_000;

pub(in crate::assembly) struct Kept {
    part: usize,
    group: u32,
    /// `WorktreeEngine::news` as it started. Nobody tells it of a change, so
    /// it ends with the first one, and the next batch starts another.
    news: u64,
    until: u64,
    host: Host,
}

impl WorktreeEngine {
    /// Something changed in the worktree, or its runner processes end.
    pub(in crate::assembly) fn note_news(&mut self) {
        self.news = self.news.wrapping_add(1);
    }

    /// The process that the last batch of this check left, if it is as good as
    /// a new one: nothing has changed since it started.
    pub(super) fn take_kept(&mut self, tier: &Tier, part: usize) -> Option<(Host, u64)> {
        let group = self.scheduler.keeps_process(tier.id)?;
        let kept = self.kept_pass.as_ref()?;
        let (Host::Js(own), Host::Js(fast)) = (&kept.host, &self.hosts[part]) else {
            return None;
        };
        let identity = |host: &Session| crate::keying::Identity::host(host.started()).ok();
        let good = (kept.part, kept.group, kept.news) == (part, group, self.news)
            && kept.host.healthy()
            && !own.values().restart_host
            && identity(own).is_some_and(|own| identity(fast) == Some(own));
        let kept = self.kept_pass.take_if(|_| good)?;
        Some((kept.host, kept.news))
    }

    /// `f` needs its process no more. It waits for the next batch of `group`,
    /// the check that `f` is of, or ends.
    pub(super) fn leave_pass(
        &mut self,
        f: &mut Flight,
        group: Option<u32>,
        good: bool,
    ) -> io::Result<()> {
        let Some(host) = f.owned.take() else {
            return Ok(());
        };
        let keeps = good
            && matches!(host, Host::Js(_))
            && host.healthy()
            && f.news == self.news
            && !self.held_back();
        let Some(group) = group.filter(|&id| keeps && self.scheduler.waits_in_group(id)) else {
            return self.retire_pass(host, Some(&f.logs));
        };
        let other = self.kept_pass.replace(Kept {
            part: f.part,
            group,
            news: f.news,
            until: self.now.saturating_add(WAITS_MS),
            host,
        });
        other.map_or(Ok(()), |k| self.retire_pass(k.host, None))
    }

    /// Ends it when it is no use any more. When to look again, if it is.
    pub(in crate::assembly) fn end_kept(&mut self) -> u64 {
        let held = self.held_back();
        let over = |k: &mut Kept| k.news != self.news || k.until <= self.now || held;
        if let Some(kept) = self.kept_pass.take_if(over)
            && let Err(e) = self.retire_pass(kept.host, None)
        {
            self.last_loss = Some(format!("retiring a check's runner: {e}"));
        }
        self.kept_pass.as_ref().map_or(u64::MAX, |k| k.until)
    }

    pub(in crate::assembly) fn close_kept(&mut self) -> io::Result<()> {
        (self.kept_pass.take()).map_or(Ok(()), |k| self.retire_pass(k.host, None))
    }

    /// `squeal hold`: what a global setup holds is free meanwhile.
    fn held_back(&self) -> bool {
        self.hold.is_some_and(|until| until > self.now)
    }
}
