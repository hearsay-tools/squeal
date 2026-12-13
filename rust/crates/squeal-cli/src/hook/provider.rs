mod wait;

use super::{
    engine::{self, Existing, MISS},
    fixture::{Fixture, Root},
    now_ms,
};
use squeal_daemon::{
    consumers::{self, Key},
    context::{self, Presence},
    hook_registration::{self, Inputs},
    invocation::{Binding, Entry, Provider},
    lifecycle,
    session_roots::SessionRoots,
    socket::Refusal,
    waiter_lock::{self, WaiterLock},
    writer,
};
use squeal_hooks::{
    Event, Generation, Harness, Hook, Lifecycle, LifecycleReply, Origin,
    shell::{Call, Fault, Input, Location},
};
use squeal_presence::Down;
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
    fn join(&self, root: &Root, entry: &Entry, by: Instant) -> Result<Binding, Fault> {
        active(entry, by)?;
        let owner = engine::ensure(root, &self.fixture.dev, by)?;
        active(entry, by)?;
        engine::join(root, owner, by)
    }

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

    fn open(
        &self,
        root: &Root,
        call: &Call,
        entry: &Entry,
        origin: Origin,
        by: Instant,
    ) -> Connection {
        let hook = Hook {
            harness: call.harness,
            session: call.input.session.clone(),
            agent: call.input.agent.clone().unwrap_or_else(|| "main".into()),
            action: Lifecycle::Open {
                process: entry.process.clone(),
                origin,
            },
        };
        let s = &root.scratch;
        let opened = lifecycle::open_with(
            s,
            &root.settings,
            hook,
            by,
            context::forget,
            |owner, path, hook, end| {
                hook_registration::before_engine(s, &root.settings, |env| {
                    let inputs = Inputs {
                        scratch: s,
                        env,
                        presence: Presence::down(Down::default()),
                    };
                    hook_registration::handle(
                        owner,
                        &mut waiter_lock::Offline(s),
                        &path,
                        &hook,
                        now_ms().ok_or(Refusal::Failed)?,
                        Some(inputs),
                        end,
                    )
                })
            },
        );
        // The offline writer and lifetime guard must be gone before ensure.
        // Attempt startup even on error. Never reuse an ambiguous lifecycle reply.
        active(entry, by)?;
        let ensured = engine::ensure(root, &self.fixture.dev, by);
        let (prior, reply) = opened.map_err(|_| MISS)?;
        let owner = ensured?;
        if prior
            .as_ref()
            .is_some_and(|p| p.incarnation != owner.incarnation)
        {
            return Err(MISS);
        }
        active(entry, by)?;
        let joined = engine::join(root, owner, by);
        let reply = reply.map_err(|_| Fault("registration unavailable"))?;
        let kept = matches!(reply, LifecycleReply::Kept(_));
        match reply {
            LifecycleReply::Opened(g) | LifecycleReply::Kept(g) => {
                let mut b = joined?;
                b.kept = kept;
                b.generation = Some(g);
                Ok(Some(b))
            }
            LifecycleReply::Miss => {
                joined?;
                Ok(None)
            }
            _ => Err(MISS),
        }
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

    fn connect(&mut self, call: &Call, entry: &Entry, by: Instant) -> Connection {
        use Event::*;
        let root = self.root(call.at)?;
        active(entry, by)?;
        let usable = consumers::has_store(&root.scratch).map_err(|_| MISS)?;
        if let Start { source } | SubagentStart { source } = call.event {
            if !usable {
                self.join(root, entry, by)?;
                return Ok(None);
            }
            return self.open(
                root,
                call,
                entry,
                Origin::Start {
                    source: source.clone(),
                },
                by,
            );
        }
        if !usable {
            return Ok(None);
        }
        let mut pin = None;
        let ensure = match call.event {
            Wait { timeout_ms } => return self.wait(root, key(call)?, entry, *timeout_ms, by),
            Prompt { .. } | PreInvocation { first: true } => {
                let key = key(call)?;
                // A presence check, not a binding. Native renewal can rotate
                // the generation in Prepare(None), never in a pinned reply.
                let present = writer::snapshot(&root.scratch, StoreKind::Main, |tx| {
                    Ok(key.resolve(tx)?.is_some())
                })
                .map_err(|_| MISS)?;
                if !present {
                    if matches!(call.event, Prompt { interactive: false }) {
                        return Ok(None);
                    }
                    return self.open(root, call, entry, Origin::InTurn { primed: false }, by);
                }
                false
            }
            PostToolBatch { .. } | PostToolUse | PreInvocation { first: false } => true,
            Stop { active, guarded } => {
                !*guarded && (!*active || call.harness == Harness::ClaudeCode)
            }
            SubagentStop { .. } => {
                let Some(g) = generation(root, &key(call)?)? else {
                    return Ok(None);
                };
                // No client-side leaving write or early ensure. Only the owner
                // can mark this exact child before further work.
                pin = Some(g);
                false
            }
            StopSlow { .. } | Interrupt | Before { .. } => false,
            _ => return Err(MISS),
        };
        if ensure {
            self.join(root, entry, by).map(Some)
        } else {
            active(entry, by)?;
            let mut b = Existing::default().lookup(root, by)?.ok_or(MISS)?;
            b.generation = pin;
            Ok(Some(b))
        }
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
