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
    socket::native::{Prior, Stamp},
    waiter_lock,
};
use squeal_hooks::Harness;
use squeal_policy::{LoadedPolicy, POLICY_FILE, load_policy};
use std::{
    ops::ControlFlow::{Break, Continue},
    path::Path,
    thread,
    time::{Duration, Instant},
};

fn registered(root: &Root, key: &Key) -> Result<Option<(TurnStamp, Stamp)>, Fault> {
    writer::snapshot(&root.scratch, StoreKind::Main, |tx| {
        let local = key.resolve(tx)?;
        let expected = consumers::preflight(tx, key, local.as_ref(), Harness::ClaudeCode)?;
        let turn = local.map(|pin| pin.turn_stamp(tx)).transpose()?;
        Ok(turn.zip(expected))
    })
    .map_err(|_| MISS)
}

// Apply the same regular-file bound as 211 before loading this policy.
fn wait_policy(path: &Path) -> Result<LoadedPolicy, Fault> {
    match path.join(POLICY_FILE).symlink_metadata() {
        Ok(m) if m.is_file() && m.len() <= 1 << 20 => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        _ => return Err(MISS),
    }
    Ok(load_policy(path))
}

fn pause(entry: &Entry, due: Instant) -> Result<(), Fault> {
    while let Some(left) = due.checked_duration_since(Instant::now()) {
        active(entry, entry.deadline)?;
        thread::sleep(left.min(Duration::from_millis(25)));
    }
    Ok(())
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
            if let Some((turn, expected)) = registered(root, &key)? {
                return self
                    .observe(root, request, news_by, turn, expected)
                    .map(Some);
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
        turn: TurnStamp,
        expected: Stamp,
    ) -> Result<Prepared, Fault> {
        let by = request.by().min(news_by + Duration::from_secs(2));
        let mut selection = Selection::new(root, &self.fixture.dev, by);
        let path = &root.settings.root;
        let policy = wait_policy(path)?;
        let mut selected = false;
        loop {
            active(request.entry(), by)?;
            let (client, engine) =
                selection.lookup_checked(|| super::cancelled(request.entry()))?;
            let ready = matches!(client.target, Target::Ready(_));
            // 211 checks quiet polls. Recheck after the last selection too,
            // including when a Ready peer arrived while we slept.
            if (ready || selected) && wait_policy(path)? != policy {
                return Err(MISS);
            }
            if ready {
                let g = expected.generation.clone();
                return request.admit(client, engine, Prior::Expected(expected), Some(g), false);
            }
            let delay = if selected {
                // A hint cannot authorize an effect. 195 replans under a new
                // lifetime only after this second selection proves absence.
                match request.idle_step(client, expected.clone())? {
                    Break(answer) => return Ok(answer),
                    Continue(delay) => delay,
                }
            } else {
                match turn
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
