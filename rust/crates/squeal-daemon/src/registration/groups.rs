//! Only a waiting Stop carries authority to survive terminal publication.
use super::*;
use crate::consumers::{HandoffStamp, Pin};
use handle::{Command, Response};
use squeal_engine::assembly::WorktreeEngine;

pub(crate) struct GroupPin {
    pub consumer: Pin,
    pub handoff: HandoffStamp,
    pub policy: squeal_policy::LoadedPolicy,
}

pub(super) struct Groups {
    names: Vec<String>,
    pin: Option<Box<GroupPin>>,
}

impl Handle {
    /// One dispatch for all open required test groups. Count queued and running files.
    pub fn request_groups(&self, names: &[&str], deadline: Instant) -> io::Result<usize> {
        self.dispatch_groups(names, deadline, None)
    }

    pub(crate) fn dispatch_groups(
        &self,
        names: &[&str],
        deadline: Instant,
        pin: Option<GroupPin>,
    ) -> io::Result<usize> {
        let deadline = deadline.min(Instant::now() + Duration::from_secs(2));
        if names.is_empty()
            || names.len() > 1024
            || names
                .iter()
                .try_fold(256 * 1024usize, |n, s| n.checked_sub(s.len()))
                .is_none()
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let pin = pin.map(Box::new);
        let names = names.iter().map(|&name| name.to_owned()).collect();
        let Response::Queued(count) =
            self.send(Command::Groups(Groups { names, pin }), deadline, false)?
        else {
            unreachable!()
        };
        Ok(count)
    }
}

impl Groups {
    pub(super) fn settling(&self, engine: &WorktreeEngine) -> bool {
        let c = engine.control();
        self.pin.is_some() && c.running && !c.executing
    }

    pub(super) fn queue(
        &self,
        engine: &mut WorktreeEngine,
        pool: &Pool,
        mail: &Mailbox,
        deadline: Instant,
    ) -> io::Result<usize> {
        let view = engine.status_view();
        let c = view.control();
        projection::budget(c.files, c.hosts).map_err(|_| io::ErrorKind::FileTooLarge)?;
        if let Some(pin) = &self.pin {
            if !c.ready || view.policy().as_ref() != &pin.policy {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            // End can replace an idle handoff at the same time and turn. Compare
            // its original nonce after any wait, not the public timestamp.
            if !crate::writer::snapshot(&pool.scratch, squeal_store::StoreKind::Main, |tx| {
                pin.handoff.current(tx, &pin.consumer)
            })? {
                return Err(io::ErrorKind::WouldBlock.into());
            }
        }
        if mail.stopped() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        // Check the actual settled policy at dispatch, even for an unpinned
        // request. Reject the entire batch before scheduling any file.
        if !c.ready {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let required: std::collections::HashSet<_> = view
            .groups()
            .iter()
            .filter(|g| g.stop_requires && g.select_kind() != "lint")
            .filter_map(|g| g.name.as_str())
            .collect();
        if self
            .names
            .iter()
            .any(|name| !required.contains(name.as_str()))
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        engine.request_groups(&self.names)
    }
}
