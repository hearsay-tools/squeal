//! 032-184. Only for a decoded native Preflight. Never call for Admit,
//! RecordWait or Leave. A later launch check after Leave is a new Preflight.
//! No launch, join or evidence of death. Fail closed, never retry on loss.
use super::{
    Service,
    hooks::{Binding, Call, Continuation, Engine, history, now},
    registry, unavailable,
};
use crate::{
    consumers::{self, Key},
    hook_presence::{Decision, Evidence, Git, History, LegacyChange},
    journal,
    receipts::{Private, Route},
    scratch::Scratch,
    socket::{Refusal, Settings},
};
use squeal_hooks::{Action, Event, Hook};
use std::{fs::File, io, os::unix::fs::MetadataExt, path::Path, sync::Arc, time::Instant};

type Result<T> = std::result::Result<T, Refusal>;
type Owner = Private<Continuation>;

struct Entry {
    root: File,
    settings: Settings,
    /// `None` only for a whole-root bind (032-384), which never reaches a Call.
    key: Option<Key>,
    end: Instant,
}
impl Entry {
    fn new(scratch: &Scratch, s: &Settings, hook: &Hook, end: Instant) -> Result<Self> {
        registry::check(end)?;
        let key = history::validate(s, hook)?;
        if !matches!(&hook.action, Action::Prepare(p) if p.generation.is_none()) {
            return Err(Refusal::Invalid);
        }
        Self::root(scratch, s, Some(key), end)
    }
    fn root(scratch: &Scratch, s: &Settings, key: Option<Key>, end: Instant) -> Result<Self> {
        registry::check(end)?;
        s.validate_literals()?;
        scratch.validate_root(&s.root).map_err(unavailable)?;
        Ok(Self {
            root: File::open(&s.root).map_err(unavailable)?,
            settings: s.clone(),
            key,
            end,
        })
    }
    fn check(&self, scratch: &Scratch) -> Result<()> {
        registry::check(self.end)?;
        let root = &self.settings.root;
        scratch.validate_root(root).map_err(unavailable)?;
        let named = root.symlink_metadata().map_err(unavailable)?;
        let held = self.root.metadata().map_err(unavailable)?;
        if (held.dev(), held.ino()) != (named.dev(), named.ino()) {
            return Err(Refusal::Conflict);
        }
        registry::check(self.end)
    }
}

enum Source {
    Engine(Arc<Engine>),
    Peer(Arc<Binding>, Evidence),
    Child(Route, Evidence),
}

/// One use. Pass engine() to Service::event, None to HistoryAccess::admit.
/// Inside that call (or Private::with_call), compare before invoking prelude.
pub(crate) struct Launch(Entry, Source);
impl Launch {
    pub(crate) fn engine(&self) -> Option<&str> {
        match &self.1 {
            Source::Engine(e) => Some(e.handle.incarnation()),
            _ => None,
        }
    }
    pub(crate) fn eligible(self, call: &Call<'_>) -> Result<bool> {
        let Self(entry, source) = self;
        if call.settings != &entry.settings
            || entry.key.as_ref() != Some(&call.key)
            || call.deadline > entry.end
        {
            return Err(Refusal::Conflict);
        }
        entry.check(call.scratch)?;
        #[cfg(test)]
        if let Some(probe) = crate::lifecycle::PIN_ENTER.take() {
            probe();
        }
        call.recheck()?;
        let evidence = match source {
            Source::Engine(e) if std::ptr::eq(&e.book, call.book) => return Ok(false),
            Source::Peer(h, evidence) if std::ptr::eq(&h.book, call.book) => evidence,
            Source::Child(route, evidence) if call.book.matches_private(&route) => evidence,
            _ => return Err(Refusal::Conflict),
        };
        let decision = evidence
            .verify(call.scratch, &entry.settings.root, now()?, call.deadline)
            .map_err(unavailable)?;
        if decision != call.history_presence()?.decision() {
            return Err(Refusal::Conflict);
        }
        Ok(decision == Decision::Open)
    }
}

impl Launch {
    /// 032 D16, a start intent only: the History binding this Preflight held
    /// and its stop decision, verified again now. No consumer, no Call.
    pub(super) fn intent(self, scratch: &Scratch) -> Result<(Arc<Binding>, Decision)> {
        let Self(entry, source) = self;
        entry.check(scratch)?;
        let Source::Peer(binding, evidence) = source else {
            return Err(Refusal::Conflict);
        };
        let decision = evidence
            .verify(scratch, &entry.settings.root, now()?, entry.end)
            .map_err(unavailable)?;
        Ok((binding, decision))
    }
}

impl Service {
    pub(crate) fn preflight(
        &self,
        settings: &Settings,
        hook: &Hook,
        selected: Option<&str>,
        end: Instant,
    ) -> Result<Launch> {
        let entry = Entry::new(&self.scratch, settings, hook, end)?;
        self.launch(entry, selected)
    }

    /// 032-384: the same Preflight for a whole root, for `hook bind` (no
    /// session, stamp or consumer). The History binding it held, and its stop
    /// decision verified again now.
    pub(super) fn root_preflight(
        &self,
        settings: &Settings,
        end: Instant,
    ) -> Result<(Arc<Binding>, Decision)> {
        let entry = Entry::root(&self.scratch, settings, None, end)?;
        self.launch(entry, None)?.intent(&self.scratch)
    }

    fn launch(&self, mut entry: Entry, selected: Option<&str>) -> Result<Launch> {
        // Owned: the entry moves into the Launch below.
        let settings = &entry.settings.clone();
        let end = entry.end;
        self.validate(settings)?;
        // Remember even an initially absent slot across Git. A registration
        // that came and went must not make the old comparison valid again.
        let nonce = history::mint()?;
        if let Some(id) = selected {
            let engine = self
                .registry
                .lock()
                .unwrap()
                .active(&settings.root, id, end)?;
            if engine.settings != *settings {
                return Err(Refusal::Conflict);
            }
            return Ok(Launch(entry, Source::Engine(engine)));
        }
        let binding = self.join_history(settings, None, &nonce, end)?;
        // What the admission after this proof compares it with.
        entry.settings.clone_from(&binding.settings);
        let git = Git {
            scratch: &self.scratch,
            settings,
        };
        let plan = git.strict_preflight(now()?, end).map_err(unavailable)?;
        entry.check(&self.scratch)?;
        self.registry.lock().unwrap().check_history(&binding, end)?;
        let evidence = plan
            .finish(true, |change| self.change_legacy(&binding, change, end))
            .map_err(unavailable)?;
        self.registry.lock().unwrap().check_history(&binding, end)?;
        Ok(Launch(entry, Source::Peer(binding, evidence)))
    }

    /// 032 D16: the stop decision now, under an intent's own reservation.
    /// No legacy migration here (that needs the Preflight's binding): a
    /// legacy mark fails closed.
    pub(super) fn decision_now(&self, settings: &Settings, end: Instant) -> Result<Decision> {
        registry::check(end)?;
        let git = Git {
            scratch: &self.scratch,
            settings,
        };
        let plan = git.strict_preflight(now()?, end).map_err(unavailable)?;
        let evidence = plan
            .finish(true, |_| Err(io::Error::other("legacy stop needs a hook")))
            .map_err(unavailable)?;
        registry::check(end)?;
        Ok(evidence.decision())
    }

    fn change_legacy(
        &self,
        binding: &Binding,
        change: LegacyChange,
        end: Instant,
    ) -> io::Result<bool> {
        let lost = |_| io::Error::other("legacy admission lost");
        let check = |_: &Scratch, _: &Path| {
            self.registry
                .lock()
                .unwrap()
                .check_history(binding, end)
                .map_err(lost)
        };
        // Logical reservation only. No mutex during SQL, completion or drain.
        self.lifecycle
            .exclusive(end, || {
                self.registry.lock().unwrap().begin_change(end)?;
                let result = (|| {
                    let history = History::peer(
                        &self.scratch,
                        &binding.settings.root,
                        &check,
                        now().map_err(lost)?,
                        end,
                    )?;
                    history.commit_legacy(change, &self.writers[0])
                })();
                let written = !matches!(&result, Err(e) if e.kind() == io::ErrorKind::WouldBlock);
                let failed = result.is_err()
                    && written
                    && journal::fence(&self.writers[0], binding.book.worktree()).is_err();
                let mut r = self.registry.lock().unwrap();
                if failed {
                    r.fail();
                }
                r.changing = false;
                r.check_history(binding, end)?;
                Ok(result)
            })
            .map_err(lost)?
    }
}

/// Initial is a stamp-less start only. It never opens writers. Ready must
/// be used with this exact owner, closed or suspended after the call.
#[allow(clippy::large_enum_variant)] // One stack-local result per dedicated child.
pub(crate) enum Child {
    Initial(Decision),
    Ready(Launch, Owner),
}

pub(crate) fn child(
    scratch: &Scratch,
    settings: &Settings,
    hook: &Hook,
    end: Instant,
) -> Result<Child> {
    let entry = Entry::new(scratch, settings, hook, end)?;
    settings.validate_tools()?;
    let root = &settings.root;
    let guard = Owner::acquire(scratch, root, end).map_err(|_| Refusal::Unavailable)?;
    let initial = !consumers::has_store(scratch).map_err(unavailable)?;
    if initial
        && !matches!(&hook.action, Action::Prepare(p) if matches!(p.event,Event::Start{..}|Event::SubagentStart{..}))
    {
        return Err(Refusal::NotRegistered);
    }
    // Even a same-ms acquire/release invalidates this witness. Git inherits
    // neither the lifetime descriptor nor a private writer or another temp.
    let witness = guard.suspend(scratch).map_err(unavailable)?;
    let git = Git { scratch, settings };
    let plan = git.strict_preflight(now()?, end).map_err(unavailable)?;
    let guard = witness.resume().map_err(unavailable)?;
    entry.check(scratch)?;
    if initial {
        if consumers::has_store(scratch).map_err(unavailable)? {
            return Err(Refusal::Conflict);
        }
        History::private(scratch, root, &guard, now()?, end).map_err(unavailable)?;
        let evidence = plan
            .finish(true, |_| Err(io::Error::other("unexpected legacy stop")))
            .map_err(unavailable)?;
        let decision = evidence
            .verify(scratch, root, now()?, end)
            .map_err(unavailable)?;
        let history = History::private(scratch, root, &guard, now()?, end).map_err(unavailable)?;
        if history.decision() != decision || consumers::has_store(scratch).map_err(unavailable)? {
            return Err(Refusal::Conflict);
        }
        registry::check(end)?;
        return Ok(Child::Initial(decision));
    }
    let owner = Owner::from_guard(scratch, root, end, guard).map_err(|_| Refusal::Unavailable)?;
    let evidence = plan
        .finish(true, |change| {
            let at = now().map_err(|_| io::Error::other("clock unavailable"))?;
            let history = History::private(scratch, root, owner.guard(), at, end)?;
            owner.commit_legacy(history, change)
        })
        .map_err(unavailable)?;
    registry::check(end)?;
    let launch = Launch(entry, Source::Child(owner.route().clone(), evidence));
    Ok(Child::Ready(launch, owner))
}

#[cfg(test)]
#[path = "../../tests/service/preflight.rs"]
mod tests;
