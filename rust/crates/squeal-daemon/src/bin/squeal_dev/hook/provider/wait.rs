//! The native Claude caller owns exclusion until termination or vote. Only
//! registration gets grace. Once registered, even a peer can accept the wait.
use super::super::engine::Selection;
use super::{
    Admission, Client, Entry, Fault, Key, MISS, Prepared, Root, StoreKind, active, consumers,
    writer,
};
use squeal_daemon::{
    consumers::TurnStamp,
    invocation::native::Target,
    settlement,
    socket::{
        self,
        native::{Prior, Stamp},
    },
    waiter_lock,
};
use squeal_hooks::{
    Harness,
    stop::{Idle, Saved},
};
use squeal_policy::{LoadedPolicy, load_bounded_policy};
use std::{
    ops::ControlFlow::{Break, Continue},
    thread,
    time::{Duration, Instant},
};

struct Registered {
    turn: TurnStamp,
    expected: Stamp,
    pin: consumers::Pin,
    pending: Option<Idle>,
}

fn registered(root: &Root, key: &Key) -> Result<Option<Registered>, Fault> {
    writer::snapshot(&root.scratch, StoreKind::Main, |tx| {
        let local = key.resolve(tx)?;
        let expected = consumers::preflight(tx, key, local.as_ref(), Harness::ClaudeCode)?;
        let Some((pin, expected)) = local.zip(expected) else {
            return Ok(None);
        };
        // Initial registration also decodes as idle, but owes no wake.
        let pending = pin
            .turn(tx)?
            .idle
            .filter(|i| !i.files.is_empty() || i.new_files)
            .map(|i| settlement::idle(&i).map_err(|_| rusqlite::Error::InvalidQuery))
            .transpose()?;
        Ok(Some(Registered {
            turn: pin.turn_stamp(tx)?,
            expected,
            pin,
            pending,
        }))
    })
    .map_err(|_| MISS)
}

// A Ready peer has no live lanes for this root yet. Its history alone
// would trim a saved running key as soon as the old producer exits. Wait
// for a result or rekey hint, never a verdict: Admit still validates both.
fn needs_producer(
    root: &Root,
    pin: &consumers::Pin,
    turn: &TurnStamp,
    idle: &Idle,
) -> Result<bool, Fault> {
    writer::snapshot(&root.scratch, StoreKind::Main, |tx| {
        let current = pin.turn(tx)?.idle.ok_or(rusqlite::Error::InvalidQuery)?;
        if !turn.current(tx)?
            || pin.harness(tx)? != Harness::ClaudeCode
            || settlement::idle(&current).as_ref().ok() != Some(idle)
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let wt = &pin.key().identity().worktree_id;
        let mut query = tx.prepare(
            "SELECT key, EXISTS(SELECT 1 FROM checks c CROSS JOIN known_states s
             ON s.worktree_id=?1 AND s.check_id=c.id WHERE c.project=?2 AND c.test_path=?3
             AND c.kind IN ('test','file') AND s.validity='current')
             FROM test_file_keys WHERE worktree_id=?1 AND project=?2 AND path=?3",
        )?;
        let mut pending = false;
        for (file, key) in &idle.owed {
            let Saved::Key(Some(saved)) = key else {
                continue;
            };
            let (project, path) = file
                .as_str()
                .and_then(|f| f.split_once('\0'))
                .ok_or(rusqlite::Error::InvalidQuery)?;
            let mut rows = query.query([wt.as_str(), project, path])?;
            let Some(row) = rows.next()? else {
                return Ok(false);
            };
            let saved = saved.as_str().ok_or(rusqlite::Error::InvalidQuery)?;
            if row.get::<_, Option<String>>(0)?.as_deref() != Some(saved)
                || row.get::<_, bool>(1)?
            {
                return Ok(false);
            }
            pending = true;
        }
        Ok(pending)
    })
    .map_err(|_| MISS)
}

fn pause(entry: &Entry, due: Instant) -> Result<(), Fault> {
    while let Some(left) = due.checked_duration_since(Instant::now()) {
        active(entry, entry.deadline)?;
        thread::sleep(left.min(Duration::from_millis(25)));
    }
    Ok(())
}

impl Registered {
    fn after_launch(
        &self,
        root: &Root,
        entry: &Entry,
        owner: &socket::Pong,
        policy: &LoadedPolicy,
        news_by: Instant,
        by: Instant,
    ) -> Result<(), Fault> {
        let idle = self.pending.as_ref().ok_or(MISS)?;
        loop {
            active(entry, by)?;
            root.scratch.validate_root(&root.anchor).map_err(|_| MISS)?;
            root.scratch
                .validate_root(&root.settings.root)
                .map_err(|_| MISS)?;
            if load_bounded_policy(&root.settings.root).map_err(|_| MISS)? != *policy {
                return Err(MISS);
            }
            if Instant::now() >= news_by || !needs_producer(root, &self.pin, &self.turn, idle)? {
                return Ok(());
            }
            pause(
                entry,
                news_by.min(Instant::now() + Duration::from_millis(100)),
            )?;
            active(entry, by)?;
            let end = by.min(Instant::now() + Duration::from_secs(2));
            if socket::ping(&root.scratch, end).map_err(|_| MISS)? != *owner {
                return Err(MISS);
            }
        }
    }
}

impl Client<'_> {
    pub(super) fn wait(
        &mut self,
        root: &Root,
        key: Key,
        timeout_ms: u32,
        request: Admission<'_>,
    ) -> Result<Option<Prepared>, Fault> {
        let entry = request.entry();
        let news_by = request
            .by()
            .min(self.origin + Duration::from_millis(timeout_ms.into()));
        let grace = news_by.min(self.origin + Duration::from_secs(10));
        active(entry, grace)?;
        let Some(lock) = waiter_lock::acquire(&root.scratch, &key).map_err(|_| MISS)? else {
            return Ok(None);
        };
        self.waiter = Some(lock);
        while Instant::now() < grace {
            active(entry, grace)?;
            if let Some(prior) = registered(root, &key)? {
                return self.observe(root, request, news_by, prior).map(Some);
            }
            pause(
                entry,
                grace.min(Instant::now() + Duration::from_millis(100)),
            )?;
        }
        // Unregistered grace is not timeout. Never remove on uncertainty.
        if grace < news_by {
            active(entry, news_by)?;
            if registered(root, &key)?.is_none() {
                active(entry, news_by)?;
                self.waiter
                    .take()
                    .ok_or(MISS)?
                    .release(true)
                    .map_err(|_| MISS)?;
            }
        }
        Ok(None)
    }

    fn observe(
        &self,
        root: &Root,
        request: Admission<'_>,
        news_by: Instant,
        prior: Registered,
    ) -> Result<Prepared, Fault> {
        let by = request.by().min(news_by + Duration::from_secs(2));
        let mut selection = Selection::new(root, &self.fixture.dev, by);
        let path = &root.settings.root;
        let policy = load_bounded_policy(path).map_err(|_| MISS)?;
        let mut selected = false;
        loop {
            active(request.entry(), by)?;
            let observe = |owner: &socket::Pong| {
                prior.after_launch(root, request.entry(), owner, &policy, news_by, by)
            };
            let (client, engine) = if prior.pending.is_some() {
                selection
                    .lookup_with_launch(|| super::cancelled(request.entry()), Some(&observe))?
            } else {
                selection.lookup_checked(|| super::cancelled(request.entry()))?
            };
            let ready = matches!(client.target, Target::Ready(_));
            // 211 checks quiet polls. Recheck after the last selection too,
            // including when a Ready peer arrived while we slept.
            if (ready || selected) && load_bounded_policy(path).map_err(|_| MISS)? != policy {
                return Err(MISS);
            }
            if ready {
                let expected = prior.expected;
                let g = expected.generation.clone();
                return request.admit(client, engine, Prior::Expected(expected), Some(g), false);
            }
            let delay = if selected {
                // A hint cannot authorize an effect. 195 replans under a new
                // lifetime only after this second selection proves absence.
                match request.idle_step(client, prior.expected.clone())? {
                    Break(answer) => return Ok(answer),
                    Continue(delay) => delay,
                }
            } else {
                match prior
                    .turn
                    .select_history_idle(&root.scratch, path, &policy, request.hook(), news_by)
                    .map_err(|_| MISS)?
                {
                    Break(()) => {
                        selected = true;
                        continue;
                    }
                    Continue(delay) => delay,
                }
            };
            selected = false;
            pause(request.entry(), news_by.min(Instant::now() + delay))?;
        }
    }
}
