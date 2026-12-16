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
    test_news, waiter_lock,
};
use squeal_hooks::{
    Harness,
    news::{self, CheckId, TempRoots},
    stop::{self, Idle, Saved},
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

// A Ready peer without this root would trim *all* the saved keys. A
// settled or moved sibling only releases its own wait. Scoped news can
// release the whole wait: Admit still replans before it offers a wake.
fn needs_producer(
    root: &Root,
    pin: &consumers::Pin,
    turn: &TurnStamp,
    idle: &Idle,
) -> Result<bool, Fault> {
    let at = super::now_ms().ok_or(MISS)?;
    let hint = writer::snapshot(&root.scratch, StoreKind::Main, |tx| {
        let current = pin.turn(tx)?.idle.ok_or(rusqlite::Error::InvalidQuery)?;
        if !turn.current(tx)?
            || pin.harness(tx)? != Harness::ClaudeCode
            || settlement::idle(&current).as_ref().ok() != Some(idle)
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let wt = &pin.key().identity().worktree_id;
        let mut query = tx.prepare(
            "SELECT key, pending IS NOT NULL OR NOT EXISTS(
             SELECT 1 FROM checks c CROSS JOIN known_states s
             ON s.worktree_id=?1 AND s.check_id=c.id WHERE c.project=?2 AND c.test_path=?3
             AND c.kind IN ('test','file') AND s.validity='current')
             FROM test_file_keys WHERE worktree_id=?1 AND project=?2 AND path=?3",
        )?;
        let mut files = stop::Files::new();
        let mut pending = false;
        for (file, key) in &idle.owed {
            let Saved::Key(saved) = key else {
                continue;
            };
            let (project, path) = file
                .as_str()
                .and_then(|f| f.split_once('\0'))
                .ok_or(rusqlite::Error::InvalidQuery)?;
            let mut rows = query.query([wt.as_str(), project, path])?;
            let Some(row) = rows.next()? else { continue };
            let key = row
                .get::<_, Option<String>>(0)?
                .map(squeal_json::JsString::from);
            // Revision can withdraw keys (NULL) before inventory republishes
            // them. That's neither proof of a match nor a witnessed rekey.
            if key.is_none() && saved.is_some() {
                pending = true;
                continue;
            }
            if &key == saved {
                pending |= saved.is_some() && row.get::<_, bool>(1)?;
                files.insert(
                    file,
                    stop::File {
                        key: Some(saved.as_ref()),
                        ..Default::default()
                    },
                );
            }
        }
        if !pending {
            return Ok(None);
        }
        Ok(Some((test_news::read(tx, pin, at, None)?, files)))
    })
    .map_err(|_| MISS)?;
    let Some((read, files)) = hint else {
        return Ok(false);
    };
    Ok(!has_wake(&read, idle, &files)?)
}

// As in consumers::idle::scoped, plan complete history outside Main.
// Only eligibility matters here, never the history-only trim or patch.
fn has_wake(read: &test_news::Read, idle: &Idle, files: &stop::Files<'_>) -> Result<bool, Fault> {
    let roots = TempRoots::new::<&str>(&[]);
    for entry in news::plan(&read.snapshot(&roots), None).entries {
        let (CheckId::Test {
            project, test_path, ..
        }
        | CheckId::File { project, test_path }
        | CheckId::Setup { project, test_path }) = entry.check;
        let delta = stop::Delta {
            file: &squeal_text::js![project, "\0", test_path],
            first: entry.from.is_none(),
            retired: entry.kind == news::Kind::FailRetired,
            observed_at: entry.observed_at.try_into().map_err(|_| MISS)?,
        };
        if idle.waited_for(&delta, files) {
            return Ok(true);
        }
    }
    Ok(false)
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
