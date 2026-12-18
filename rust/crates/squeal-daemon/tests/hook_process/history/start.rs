//! One invocation's native evidence, before the shell converts a miss to silence.
//! No launch, Register, retry of a broken exchange, or adoption of a successor.
use super::*;
use std::{
    io,
    os::unix::net::UnixDatagram,
    sync::atomic::{AtomicU64, Ordering},
};

pub(super) struct Attempt {
    pub number: u64,
    began: Instant,
    probe: UnixDatagram,
}

impl Attempt {
    pub fn new(settings: &Path) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let probe = UnixDatagram::bind(settings.with_extension(format!("probe-{number}"))).unwrap();
        probe.set_nonblocking(true).unwrap();
        Self {
            number,
            began: Instant::now(),
            probe,
        }
    }

    fn evidence(&self) -> Vec<String> {
        let mut messages = vec![];
        // Bounded even if the child violated the two-message contract.
        for _ in 0..3 {
            let mut buf = [0; 160];
            match self.probe.recv(&mut buf) {
                Ok(n) => messages.push(String::from_utf8(buf[..n].to_vec()).unwrap()),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => panic!("start probe: {e}"),
            }
        }
        messages
    }

    pub fn registered(
        self,
        pair: &Pair<'_>,
        n: usize,
        root: usize,
    ) -> Result<(Live, String), String> {
        let launches = pair.launcher.launches();
        let native = self.evidence();
        let end = deadline();
        let first = socket::ping(pair.scratch, end);
        let context = format!(
            "attempt={} root={root} launches={launches:?} native={native:?} (no outcome = interrupted or watchdog) first={first:?} after {:?}",
            self.number,
            self.began.elapsed()
        );
        let fail = |e: String| format!("{context}; {e} after {:?}", self.began.elapsed());
        if launches.len() != n || n == 0 {
            return Err(fail(format!("expected {n} launches")));
        }
        let owner = ready(first.map_err(|e| fail(e.to_string()))?, end, || {
            socket::ping(pair.scratch, end)
        })
        .map_err(|e| fail(format!("Ready: {e}")))?;
        if owner.clone_id != pair.scratch.clone_id() {
            return Err(fail("wrong clone".into()));
        }
        let ready_at = self.began.elapsed();
        let worktree = worktree_id_for(&pair.roots[root].path).unwrap();
        let pid = launches[n - 1];
        let registration = loop {
            let stats = socket::call(pair.scratch, &owner, &Request::Stats, end)
                .map_err(|e| fail(format!("Ready at {ready_at:?}, Stats: {e}")))?
                .map_err(|e| fail(format!("Ready at {ready_at:?}, Stats: {e:?}")))?;
            if stats["server"] != owner.incarnation.as_str()
                || stats["pid"] != pid
                || pair.launcher.launches() != launches
            {
                return Err(fail(format!(
                    "owner changed: {:?} pid={:?}",
                    stats["server"], stats["pid"]
                )));
            }
            match stats["roots"].as_array().map(Vec::as_slice) {
                Some([r]) if r["worktree"] == worktree.as_str() && r["phase"] == "active" => {
                    break r["registration"]
                        .as_str()
                        .filter(|id| socket::lower_hex(id, 32))
                        .ok_or_else(|| fail("invalid active registration".into()))?
                        .to_owned();
                }
                Some([r])
                    if r["worktree"] == worktree.as_str()
                        && r["phase"] == "starting"
                        && Instant::now() < end =>
                {
                    std::thread::sleep(Duration::from_millis(5))
                }
                _ => {
                    return Err(fail(format!(
                        "Ready at {ready_at:?}, expected active {worktree}, roots={:?}",
                        stats["roots"]
                    )));
                }
            }
        };
        let joined = format!("joined {} {registration} ", owner.incarnation);
        if !matches!(&native[..], [binding,outcome] if binding.starts_with(&joined) && (outcome.starts_with("silent ") || outcome.starts_with("prepared ")))
        {
            return Err(fail(format!(
                "Ready at {ready_at:?}, active {registration:?} without matching native success"
            )));
        }
        let server = Server {
            id: owner.incarnation.clone(),
            pid: children::pid(&pid.into()),
        };
        Ok((
            Live {
                server,
                owner,
                launches,
            },
            registration,
        ))
    }
}

fn ready(
    mut first: Pong,
    end: Instant,
    mut ping: impl FnMut() -> io::Result<Pong>,
) -> io::Result<Pong> {
    let mut current = first.clone();
    first.lifecycle = Lifecycle::Ready;
    while current.lifecycle == Lifecycle::Starting && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
        current = ping()?;
        if first.incarnation != current.incarnation {
            return Err(io::Error::other(format!("replacement: {current:?}")));
        }
    }
    if current != first || current.version != VERSION {
        return Err(io::Error::other(format!("not ready: {current:?}")));
    }
    Ok(current)
}

#[test]
fn starting_only_advances_on_the_original_incarnation() {
    let mut pong = Pong {
        version: VERSION.into(),
        clone_id: "clone".into(),
        incarnation: "original".into(),
        lifecycle: Lifecycle::Starting,
    };
    let first = pong.clone();
    pong.lifecycle = Lifecycle::Ready;
    assert_eq!(
        ready(first.clone(), deadline(), || Ok(pong.clone())).unwrap(),
        pong
    );
    pong.incarnation = "replacement".into();
    assert!(ready(first.clone(), deadline(), || Ok(pong.clone())).is_err());
    assert!(ready(first, Instant::now(), || unreachable!()).is_err());
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn expired_start_cannot_claim_a_ready_unregistered_daemon() {
    with_clone(|pair| {
        let mut call = pair.native(
            0,
            Harness::Codex,
            "session-start",
            crate::start(pair, "startup"),
            command::Sink::Capture,
        );
        pair.launcher.wait(1, &mut call);
        // Hold the real launch claim until the hook has returned silently.
        let out = call.finish();
        assert_eq!(
            (out.code, out.out.as_deref(), out.err.as_str()),
            (0, Some(""), "")
        );
        assert!(!pair.scratch.socket().unwrap().exists());
        pair.launcher.release();
        let end = deadline();
        crate::poll::until(end, 5, || pair.scratch.socket().unwrap().exists());
        let attempt = pair.starts[0].lock().unwrap().take().unwrap();
        let error = attempt
            .registered(pair, 1, 0)
            .err()
            .expect("expired start accepted");
        assert!(
            error.contains("expected active") && error.contains("Ready at"),
            "{error}"
        );
        let owner = socket::ping(pair.scratch, end).unwrap();
        let launches = pair.launcher.launches();
        assert_eq!(launches.len(), 1);
        let server = Server {
            id: owner.incarnation.clone(),
            pid: children::pid(&launches[0].into()),
        };
        let live = Live {
            server,
            owner,
            launches,
        };
        assert!(pair.stats(&live)["roots"].as_array().unwrap().is_empty());
        pair.shutdown(live);
    });
}
