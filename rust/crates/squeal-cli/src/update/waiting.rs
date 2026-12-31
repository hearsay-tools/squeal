//! 032-786: a tool that stays on the stable starts a daemon with each tool
//! call. It waits up to 30 s for the lock of its worktree, which the native
//! daemon holds. A rollback that stops the native one would hand it the lock
//! in the middle of the switch. So the rollback first waits until they end. A
//! command line is evidence for that, never for a signal.
use super::{
    Io, Result,
    active::{Active, Host, Kind},
};
use squeal_store::layout;
use std::{
    collections::BTreeSet,
    os::unix::net::UnixStream,
    path::Path,
    thread,
    time::{Duration, Instant},
};

/// The stable's own wait (`VACANT_LOCK_WAIT_MS`), and time to end after it.
pub(super) const LIMIT: Duration = Duration::from_secs(45);

impl Host {
    /// The daemons, once no stable one waits for its turn.
    pub fn settled(&self, limit: Duration, io: &mut Io<'_>) -> Result<Vec<Active>> {
        let end = Instant::now() + limit;
        let mut told = false;
        loop {
            let (list, mut waiting) = self.census()?;
            // One that serves answers on its socket; a killed one leaves the
            // file. A try for the lock can look like holding it.
            waiting.retain(|root| {
                UnixStream::connect(self.endpoint(Kind::Ts, root)).is_err()
                    && has_lock(root).unwrap_or(false)
            });
            if waiting.is_empty() {
                return Ok(list);
            }
            if Instant::now() >= end {
                let roots: BTreeSet<_> = waiting.iter().collect();
                let lines: String = roots
                    .iter()
                    .map(|root| format!("\n  {}", root.display()))
                    .collect();
                return Err(format!(
                    "a session of the stable Squeal keeps starting daemons in:{lines}\nEnd that session, then retry. Nothing changed.",
                )
                .into());
            }
            if !told {
                told = true;
                writeln!(
                    io.stdout,
                    "Waiting up to {} s for {} waiting daemon(s) of the stable Squeal to end",
                    limit.as_secs(),
                    waiting.len()
                )?;
                io.stdout.flush()?;
            }
            thread::sleep(Duration::from_millis(200));
        }
    }
}

/// Whether Squeal ever served this worktree. Another program's `daemon` in a
/// worktree without Squeal holds nothing up.
fn has_lock(root: &Path) -> Option<bool> {
    let common = layout::resolve_common_dir(root).ok()??;
    let id = layout::worktree_id_for(root).ok()?;
    Some(common.join(format!("squeal/locks/{id}.sqlite")).is_file())
}

#[cfg(test)]
mod tests {
    use super::super::active::tests::{host, repo};
    use super::*;
    use std::{fs, os::unix::net::UnixListener};

    #[test]
    fn only_a_stable_daemon_without_its_socket_holds_a_rollback_up() {
        let tmp = repo();
        let home = tmp.path();
        let root = home.join("work tree");
        let args = ["node", "/p/squeal.mjs", "daemon", root.to_str().unwrap()];
        let host = host(home, "node", &args, None);
        let settled = || {
            let mut io = Io {
                env: &|_| None,
                stdout: &mut std::io::sink(),
                stderr: &mut std::io::sink(),
                cwd: Default::default(),
                now: 0.,
                origin: Instant::now(),
            };
            host.settled(Duration::ZERO, &mut io)
                .map(|list| list.len())
                .map_err(|e| e.to_string())
        };
        // Squeal never served this worktree.
        assert_eq!(settled(), Ok(0));
        let locks = root.join(".git/squeal/locks");
        fs::create_dir_all(&locks).unwrap();
        let id = layout::worktree_id_for(&root).unwrap();
        fs::write(locks.join(format!("{id}.sqlite")), "").unwrap();
        assert_eq!(
            settled(),
            Err(format!(
                "a session of the stable Squeal keeps starting daemons in:\n  {}\nEnd that session, then retry. Nothing changed.",
                root.display()
            ))
        );
        let socket = UnixListener::bind(host.endpoint(Kind::Ts, &root)).unwrap();
        assert_eq!(settled(), Ok(1));
        drop(socket);
        assert!(host.endpoint(Kind::Ts, &root).exists());
        // A process that another test starts holds a copy of it for an instant.
        let end = Instant::now() + Duration::from_secs(5);
        while settled().is_ok() {
            assert!(Instant::now() < end, "a killed one left its socket");
            thread::sleep(Duration::from_millis(1));
        }
    }
}
