//! Where the time of one hook went, for a person who asks why a tool call was
//! slow (032-715): one line in the daemon's log, never part of a message. All
//! work of a hook runs on the thread of its request, so the stopwatch is there.
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

/// What a hook waits for. The time of no part is "other" in the line.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// For the engine to see a moved HEAD, with all that this takes.
    Head,
    /// For its turn among the hooks that look a session up.
    Turn,
    /// For what the store has recorded.
    Reads,
    Engine,
    /// For the store to take the answer, or the vote, in.
    Stored,
}
const NAMES: [&str; 5] = ["HEAD", "turn", "reads", "engine", "stored"];

struct Watch {
    parts: [Duration; NAMES.len()],
    now: Option<Part>,
    since: Instant,
}

thread_local! {
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

impl Watch {
    /// Each moment counts for one part, so they never add up to more than the
    /// whole.
    fn turn_to(&mut self, next: Option<Part>) -> Option<Part> {
        let at = Instant::now();
        if let Some(part) = self.now {
            self.parts[part as usize] += at - self.since;
        }
        self.since = at;
        std::mem::replace(&mut self.now, next)
    }
}

struct Back(Option<Part>);
impl Drop for Back {
    fn drop(&mut self) {
        WATCH.with_borrow_mut(|w| {
            if let Some(w) = w {
                w.turn_to(self.0);
            }
        });
    }
}

/// Counts `work` for `part`, but for a part of its own inside. Outside a hook
/// it only does the work.
pub(crate) fn part<T>(part: Part, work: impl FnOnce() -> T) -> T {
    let _back = WATCH.with_borrow_mut(|w| {
        let w = w.as_mut()?;
        let next = if w.now == Some(Part::Head) {
            Part::Head
        } else {
            part
        };
        Some(Back(w.turn_to(Some(next))))
    });
    work()
}

#[cfg(feature = "daemon-allocator")]
pub(crate) mod hook {
    use super::*;
    use crate::{scratch::Scratch, socket::Request};
    use squeal_hooks::{Action, Event, Lifecycle};
    use std::path::{Path, PathBuf};

    /// A hook that took longer has a line.
    const SLOW: Duration = Duration::from_millis(150);
    /// An older start is of a clock that was set, or of a hook that waits.
    const START: Duration = Duration::from_secs(10);

    pub(crate) struct Hook {
        root: PathBuf,
        name: &'static str,
        began: Instant,
        /// From the start of the hook's process to this request.
        before: Duration,
    }

    fn event(event: &Event) -> &'static str {
        match event {
            Event::Start { .. } => "session start",
            Event::SubagentStart { .. } => "subagent start",
            Event::Prompt { .. } => "prompt",
            Event::PreInvocation { .. } => "before the model",
            Event::Before { .. } => "before a tool",
            Event::PostToolBatch { .. } | Event::PostToolUse | Event::After { .. } => {
                "after a tool"
            }
            Event::Stop { .. } | Event::StopSlow { .. } | Event::Settle => "stop",
            Event::SubagentStop { .. } => "subagent stop",
            Event::Interrupt => "interrupt",
            Event::Wait { .. } => "wait",
            Event::Run => "run",
            Event::Boundary { .. } => "boundary",
            Event::Register => "register",
            Event::EndTurn { .. } => "end of turn",
            Event::Ping => "ping",
        }
    }

    fn action(action: &Action) -> (&'static str, Option<i64>) {
        match action {
            Action::Prepare(p) | Action::PrepareHanded(p) | Action::PrepareKept(p) => {
                (event(&p.event), Some(p.started_ms))
            }
            Action::Poll(_) => ("poll", None),
            Action::Cancel(_) => ("cancel", None),
            Action::Verdict { .. } => ("vote", None),
        }
    }

    fn lifecycle(action: &Lifecycle) -> (&'static str, Option<i64>) {
        match action {
            Lifecycle::Open { .. } => ("registration", None),
            Lifecycle::EndSession { .. } | Lifecycle::EndConsumer { .. } => ("session end", None),
        }
    }

    impl Hook {
        /// None: not a request of a hook.
        pub fn of(request: &Request) -> Option<Self> {
            let (root, (name, started)): (&Path, _) = match request {
                Request::Hook { root, hook, .. } | Request::HistoryHook { root, hook, .. } => {
                    (root, action(&hook.action))
                }
                Request::Native { settings, hook, .. } => (&settings.root, action(&hook.action)),
                Request::HookLifecycle { root, hook } | Request::PinnedOpen { root, hook, .. } => {
                    (root, lifecycle(&hook.action))
                }
                Request::HookOpen { settings, hook, .. } => {
                    (&settings.root, lifecycle(&hook.action))
                }
                _ => return None,
            };
            let before = started.and_then(|ms| {
                let at = Duration::from_millis(u64::try_from(ms).ok()?);
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
                now.ok()?.checked_sub(at).filter(|before| *before < START)
            });
            Some(Self {
                root: root.to_owned(),
                name,
                began: Instant::now(),
                before: before.unwrap_or_default(),
            })
        }

        /// Runs the hook, and logs where its time went if it was slow.
        pub fn run<T>(self, scratch: &Scratch, work: impl FnOnce() -> T) -> T {
            let watch = Watch {
                parts: Default::default(),
                now: None,
                since: self.began,
            };
            WATCH.set(Some(watch));
            let reply = work();
            let took = self.began.elapsed();
            let parts = WATCH.take().map(|w| w.parts).unwrap_or_default();
            if let Some(line) = line(self.name, self.before, took, parts) {
                #[cfg(test)]
                LINES.with_borrow_mut(|lines| lines.push(line.clone()));
                let root = self.root.to_string_lossy();
                let worktree = squeal_store::layout::worktree_id_of_real_path(&root);
                scratch.log_later(&worktree, line);
            }
            reply
        }
    }

    fn line(
        name: &str,
        before: Duration,
        took: Duration,
        parts: [Duration; NAMES.len()],
    ) -> Option<String> {
        if before + took <= SLOW {
            return None;
        }
        let other = took.saturating_sub(parts.iter().sum());
        let parts = NAMES.iter().zip(parts).chain([(&"other", other)]);
        let parts = parts
            .map(|(name, took)| format!("{name} {}", took.as_millis()))
            .collect::<Vec<_>>();
        Some(format!(
            "slow hook, {name}, {} ms: {} before the daemon, {}",
            (before + took).as_millis(),
            before.as_millis(),
            parts.join(", ")
        ))
    }

    #[cfg(test)]
    thread_local! {
        pub(crate) static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    #[test]
    fn only_a_slow_hook_has_a_line_and_its_parts_add_up() {
        let ms = Duration::from_millis;
        let parts = [ms(10), ms(0), ms(20), ms(60), ms(5)];
        assert_eq!(line("vote", ms(50), ms(100), parts), None);
        assert_eq!(
            line("vote", ms(50), ms(101), parts).unwrap(),
            "slow hook, vote, 151 ms: 50 before the daemon, HEAD 10, turn 0, reads 20, engine 60, stored 5, other 6"
        );
    }

    #[test]
    fn a_part_inside_another_counts_once() {
        let ms = Duration::from_millis;
        let sleep = || std::thread::sleep(ms(20));
        let began = Instant::now();
        WATCH.set(Some(Watch {
            parts: Default::default(),
            now: None,
            since: began,
        }));
        part(Part::Reads, || {
            sleep();
            part(Part::Engine, sleep);
            sleep();
        });
        // All of the wait for a moved HEAD is that wait.
        part(Part::Head, || part(Part::Engine, sleep));
        let parts = WATCH.take().unwrap().parts;
        let of = |part: Part| parts[part as usize];
        assert!(of(Part::Reads) >= ms(40) && of(Part::Engine) >= ms(20));
        assert!(of(Part::Head) >= ms(20) && of(Part::Turn).is_zero());
        assert!(parts.iter().sum::<Duration>() <= began.elapsed());
        // Without a hook there is nothing to count.
        part(Part::Reads, || ());
        assert!(WATCH.take().is_none());
    }
}
