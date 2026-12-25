//! Why a tool or prompt hook was silent though it had news, or told a part of
//! it: one line in the daemon's log, for a person (032-577). Never part of a
//! message. A hook that had nothing to tell writes nothing, unless it could not
//! know that from the store alone: that costs it a full read (032-690).
use super::*;
use crate::hook_read::Held;

pub(super) struct Path {
    began: Instant,
    pub reads: u32,
    /// How long the hook asked the engine, and whether it answered.
    pub engine: Option<(Duration, bool)>,
    pub held: Option<Held>,
    /// Why the store alone could not end the hook.
    pub doubt: Option<crate::context::Doubt>,
    pub told: bool,
    /// The last read compared nothing before it.
    pub uncompared: bool,
    /// How long a read took that its one comparison did not prove. The next
    /// one reads what is recorded.
    pub recorded: Option<Duration>,
}
impl Path {
    pub fn new() -> Self {
        Self {
            began: Instant::now(),
            reads: 0,
            engine: None,
            held: None,
            doubt: None,
            told: false,
            uncompared: false,
            recorded: None,
        }
    }

    fn line(&self, reply: &Result<Reply>) -> Option<String> {
        let held = match (reply, &self.held) {
            (Err(why), _) => format!("nothing told: {why:?}"),
            (_, Some(held)) => format!("held back {held}"),
            _ if self.doubt.is_some() && !self.told => "nothing to tell".into(),
            _ => return None,
        };
        let doubt = self.doubt.map(|why| format!(" for {why}"));
        let engine = match self.engine {
            None => "engine not asked".into(),
            Some((took, true)) => format!("engine answered in {} ms", took.as_millis()),
            Some((took, false)) => format!("no engine answer in {} ms", took.as_millis()),
        };
        let took = self.began.elapsed().as_millis();
        Some(format!(
            "hook, {took} ms, reads {}{}, {engine}; {held}",
            self.reads,
            doubt.unwrap_or_default()
        ))
    }

    pub fn log(&self, ctx: &Live<'_>, reply: &Result<Reply>) {
        let Some(line) = self.line(reply) else {
            return;
        };
        #[cfg(test)]
        LINES.with_borrow_mut(|lines| lines.push(line.clone()));
        // Not here: the answer has not gone yet.
        let worktree = &ctx.key.identity().worktree_id;
        ctx.scratch.log_later(worktree, line);
    }
}

#[cfg(test)]
thread_local! {
    pub(in crate::service) static LINES: std::cell::RefCell<Vec<String>> =
        const { std::cell::RefCell::new(Vec::new()) };
}
