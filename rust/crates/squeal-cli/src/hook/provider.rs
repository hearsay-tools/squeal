mod native;
mod wait;

use super::{
    engine::{Existing, MISS},
    fixture::{Fixture, Root},
    now_ms,
};
use squeal_daemon::{
    consumers::{self, Key},
    context, hook_registration,
    invocation::{Admission, Binding, Entry, Prepared, Provider},
    lifecycle,
    session_roots::SessionRoots,
    socket::Refusal,
    waiter_lock::{self, WaiterLock},
    writer,
};
use squeal_hooks::{
    Event, Generation, Hook, Lifecycle, LifecycleReply,
    shell::{Call, Fault, Input, Location},
};
use squeal_store::{StoreKind, layout::worktree_id_of_real_path};
use std::{cell::RefCell, path::Path, sync::atomic::Ordering, time::Instant};

pub(super) struct Client<'a> {
    pub fixture: &'a Fixture,
    pub roots: &'a RefCell<SessionRoots>,
    pub origin: Instant,
    pub waiter: Option<WaiterLock>,
}

type Connection = Result<Option<Binding>, Fault>;

fn active(entry: &Entry, by: Instant) -> Result<(), Fault> {
    (Instant::now() < by && !entry.cancelled.load(Ordering::Acquire))
        .then_some(())
        .ok_or(MISS)
}

fn key(call: &Call) -> Result<Key, Fault> {
    let agent = match &call.input.agent {
        Some(a) => a.as_str().ok_or(MISS)?,
        None => "main",
    };
    Key::new(
        &worktree_id_of_real_path(&call.at.root),
        call.input.session.as_str().ok_or(MISS)?,
        agent,
    )
    .map_err(|_| MISS)
}

fn generation(root: &Root, key: &Key) -> Result<Option<Generation>, Fault> {
    writer::snapshot(&root.scratch, StoreKind::Main, |tx| {
        Ok(key.resolve(tx)?.map(|p| p.generation().clone()))
    })
    .map_err(|_| MISS)
}

impl<'a> Client<'a> {
    fn root(&self, at: &Location) -> Result<&'a Root, Fault> {
        let mut roots = self.roots.borrow_mut();
        if roots.take_error().is_some() {
            return Err(MISS);
        }
        roots.lookup(at).map_err(|_| MISS)?;
        self.fixture
            .roots
            .iter()
            .find(|r| r.settings.root.as_os_str() == Path::new(&at.root).as_os_str())
            .ok_or(MISS)
    }

    fn end(&self, input: &Input, at: &Location, entry: &Entry) -> Result<(), Fault> {
        active(entry, entry.deadline)?;
        let r = self.root(at)?;
        let s = &r.scratch;
        if !consumers::has_store(s).map_err(|_| MISS)? {
            return Ok(());
        }
        let hook = Hook {
            harness: entry.options.harness,
            session: input.session.clone(),
            agent: "main".into(),
            action: Lifecycle::EndSession { generation: None },
        };
        let response = lifecycle::call(
            s,
            &r.settings.root,
            hook,
            entry.deadline,
            context::forget,
            |owner, path, hook, end| {
                hook_registration::handle(
                    owner,
                    &mut waiter_lock::Offline(s),
                    &path,
                    &hook,
                    now_ms().ok_or(Refusal::Failed)?,
                    None,
                    end,
                )
            },
        )
        .map_err(|_| MISS)?
        .map_err(|_| MISS)?;
        match response {
            LifecycleReply::Ended(1) | LifecycleReply::Miss => Ok(()),
            _ => Err(MISS),
        }
    }
}

impl Provider for Client<'_> {
    fn entry_cwd(&self) -> Option<&Path> {
        Some(&self.fixture.cwd)
    }

    fn prepare(&mut self, request: Admission<'_>) -> Result<Option<Prepared>, Fault> {
        let call = request.call();
        let entry = request.entry();
        let by = request.by();
        active(entry, by)?;
        let root = self.root(call.at)?;
        let usable = consumers::has_store(&root.scratch).map_err(|_| MISS)?;
        if !usable
            && !matches!(
                call.event,
                Event::Start { .. } | Event::SubagentStart { .. }
            )
        {
            return Ok(None);
        }
        // Waiting observers still require an existing engine. Preserve the
        // waiter's lock and grace across the legacy exchange and vote.
        let binding = match call.event {
            Event::Wait { timeout_ms } => self.wait(root, key(call)?, entry, *timeout_ms, by)?,
            Event::StopSlow { .. } => Some(Existing::default().lookup(root, by)?.ok_or(MISS)?),
            _ => return native::prepare(root, &self.fixture.dev, usable, request),
        };
        binding.map(|b| request.legacy(b)).transpose()
    }

    fn end_session(
        &mut self,
        input: &Input,
        locations: &[Location],
        entry: &Entry,
    ) -> Result<(), Fault> {
        if input.agent.is_some() || input.session.as_str().is_none() {
            return Err(MISS);
        }
        let mut result = Ok(());
        for at in locations {
            result = result.and(self.end(input, at, entry));
        }
        result
    }
}
