//! Why a tool or prompt hook was silent though it had news, or told a part of
//! it: one line in the daemon's log, for a person (032-577). Never part of a
//! message. A hook that had nothing to tell writes nothing, unless it could not
//! know that from the store alone: that costs it a full read (032-690).
use super::*;
use crate::hook_read::Held;

pub(super) struct Path {
    began: Instant,
    /// How long the hook waited before for the engine to see a moved HEAD.
    head: Duration,
    pub reads: u32,
    /// How long the hook asked the engine, and whether it answered.
    pub engine: Option<(Duration, bool)>,
    /// How long it asked about the files of its message, and whether the engine
    /// confirmed them (032-715).
    pub named: Option<(Duration, bool)>,
    /// The end of the hook, where `reads` gives a read less.
    pub end: Option<Instant>,
    pub held: Option<Held>,
    /// Why the store alone could not end the hook.
    pub doubt: Option<crate::context::Doubt>,
    pub told: bool,
    /// The one comparison of the last read did not prove it, or the engine had no
    /// answer to the last of two. The next one reads what is recorded.
    pub recorded: bool,
    /// The engine has answered this hook that the result of a file no longer
    /// counts. The record does not say so, and is not told instead (032-998).
    pub grown: bool,
}
/// A wait of a hook that the log names also where the hook told its news.
const LONG: Duration = Duration::from_millis(100);

impl Path {
    pub fn new(head: Duration) -> Self {
        Self {
            began: Instant::now(),
            head,
            reads: 0,
            engine: None,
            named: None,
            end: None,
            held: None,
            doubt: None,
            told: false,
            recorded: false,
            grown: false,
        }
    }

    pub fn asked(&mut self, question: Option<crate::hook_read::Question>) {
        self.named = question.and_then(|q| q.took).or(self.named);
    }

    fn line(&self, reply: &Result<Reply>) -> Option<String> {
        let held = match (reply, &self.held) {
            (Err(why), _) => format!("nothing told: {why:?}"),
            (_, Some(held)) => format!("held back {held}"),
            _ if self.doubt.is_some() && !self.told => "nothing to tell".into(),
            // The one message that says less than it could, and took longer.
            _ if self.named.is_some_and(|(took, yes)| !yes && took >= LONG) => {
                "told as recorded".into()
            }
            _ if self.head >= LONG && self.told => "told".into(),
            _ if self.head >= LONG => "nothing to tell".into(),
            _ => return None,
        };
        let head = (self.head >= LONG)
            .then(|| format!(" after {} ms for a moved HEAD", self.head.as_millis()));
        let doubt = self.doubt.map(|why| format!(" for {why}"));
        let engine = match self.engine {
            None => "engine not asked".into(),
            Some((took, true)) => format!("engine answered in {} ms", took.as_millis()),
            Some((took, false)) => format!("no engine answer in {} ms", took.as_millis()),
        };
        let named = self.named.map(|(took, confirmed)| {
            let not = if confirmed { "" } else { "not " };
            format!(", its files {not}confirmed in {} ms", took.as_millis())
        });
        let took = self.began.elapsed().as_millis();
        Some(format!(
            "hook, {took} ms{}, reads {}{}, {engine}{}; {held}",
            head.unwrap_or_default(),
            self.reads,
            doubt.unwrap_or_default(),
            named.unwrap_or_default()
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
