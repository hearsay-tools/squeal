//! One invocation's native evidence, including its decision after watchdog disarm.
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
    /// Entry on the file clock: dates the launch log and socket inode.
    wall: std::time::SystemTime,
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
            wall: std::time::SystemTime::now(),
            began: Instant::now(),
            probe,
        }
    }

    fn evidence(&self) -> Vec<String> {
        let mut messages = vec![];
        // Read one extra to reject violations of the three-message contract.
        for _ in 0..4 {
            let mut buf = [0; 160];
            match self.probe.recv(&mut buf) {
                Ok(n) => messages.push(String::from_utf8(buf[..n].to_vec()).unwrap()),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => panic!("start probe: {e}"),
            }
        }
        messages
    }

    /// The strict cold start: this hook joined and completed in time.
    pub fn registered(
        self,
        pair: &Pair<'_>,
        n: usize,
        root: usize,
    ) -> Result<(Live, String), String> {
        self.settle(pair, n, root, false)
    }

    /// Pristine `empty_start` only (032-455): either the strict start, or a
    /// SessionStart that handed its one intent to this exact launch while it
    /// was still Starting and completed silently in time. Then that same
    /// owner registers this worktree. The hook's own evidence selects the
    /// check; the intent never stands in for a join, a watchdog exit or a vote.
    pub fn started(self, pair: &Pair<'_>, n: usize, root: usize) -> Result<(Live, String), String> {
        self.settle(pair, n, root, true)
    }

    fn settle(
        self,
        pair: &Pair<'_>,
        n: usize,
        root: usize,
        intent: bool,
    ) -> Result<(Live, String), String> {
        let launches = pair.launcher.launches();
        let native = self.evidence();
        let intent = intent && native.first().is_some_and(|m| m.starts_with("intended "));
        let end = deadline();
        let first = socket::ping(pair.scratch, end);
        // Last launch logged, test hold, socket bound, first answer: the
        // phases a cold start spends inside the entry deadline.
        let since = |path: &Path| {
            let modified = fs::metadata(path).and_then(|m| m.modified()).ok()?;
            modified.duration_since(self.wall).ok()
        };
        let context = format!(
            "attempt={} root={root} launches={launches:?} launch logged={:?} test hold={:?} socket bound={:?} native={native:?} (no completion = interrupted or watchdog) first={first:?} after {:?}",
            self.number,
            since(pair.launcher.log()),
            pair.launcher.marks(self.began),
            pair.scratch.socket().ok().and_then(|p| since(&p)),
            self.began.elapsed()
        );
        let fail = |e: String| format!("{context}; {e} after {:?}", self.began.elapsed());
        let late = late(&first);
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
                // The intent starts only after Ready, on its own thread.
                Some([]) if intent && Instant::now() < end => {
                    std::thread::sleep(Duration::from_millis(5))
                }
                _ => {
                    return Err(fail(format!(
                        "{late}Ready at {ready_at:?}, expected active {worktree}, roots={:?}",
                        stats["roots"]
                    )));
                }
            }
        };
        let matched = if intent {
            late_ready::handed(&native, &owner.incarnation)
        } else {
            completed(&native, &owner.incarnation, &registration)
        };
        if !matched {
            let path = if intent { "intent" } else { "native success" };
            return Err(fail(format!(
                "Ready at {ready_at:?}, active {registration:?} without matching {path}"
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
                engines_fail: false,
            },
            registration,
        ))
    }
}

// Every caller finishes the hook before `settle` (NOTES), so a first
// greeting still Starting proves Ready came after the hook exited. Name that
// setup timing apart from a registration defect.
fn late(first: &io::Result<Pong>) -> &'static str {
    match first {
        Ok(p) if p.lifecycle == Lifecycle::Starting => {
            "late Ready (Starting after the hook exited): "
        }
        _ => "",
    }
}

// Stats above pins this pair of IDs to the launched PID and the one active
// worktree. The deadline runs from hook entry, not from observing Ready.
fn completed(native: &[String], server: &str, registration: &str) -> bool {
    let [joined, prepare, completion] = native else {
        return false;
    };
    let Some((decision, nanos)) = completion
        .strip_prefix(&format!("complete {server} {registration} "))
        .and_then(|s| s.split_once(' '))
    else {
        return false;
    };
    joined.starts_with(&format!("joined {server} {registration} "))
        && matches!(
            (prepare.split_once(' ').map(|p| p.0), decision),
            (Some("silent"), "Silent") | (Some("prepared"), "Silent" | "Output")
        )
        && nanos
            .parse::<u64>()
            .is_ok_and(|ns| Duration::from_nanos(ns) < Duration::from_secs(2))
}

#[test]
fn completion_must_match_the_join_and_decision_before_the_deadline() {
    let accepts = |prepare: &str, result: &str| {
        completed(
            &[
                "joined a b 1ms".into(),
                format!("{prepare} 2ms"),
                format!("complete {result}"),
            ],
            "a",
            "b",
        )
    };
    assert!(accepts("silent", "a b Silent 1999999999"));
    assert!(accepts("prepared", "a b Silent 3000000"));
    assert!(accepts("prepared", "a b Output 3000000"));
    assert!(!accepts("silent", "a b Output 3000000"));
    assert!(!accepts("prepared", "a b Miss 3000000"));
    assert!(!accepts("prepared", "a b Silent 2000000000"));
    assert!(!accepts("prepared", "c b Output 3000000"));
    assert!(!accepts("prepared", "a c Output 3000000"));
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

/// A launched daemon that no hook joined: its hook was over before the launch.
fn unregistered(pair: &Pair<'_>) -> Attempt {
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
    pair.starts[0].lock().unwrap().take().unwrap()
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn expired_start_cannot_claim_a_ready_unregistered_daemon() {
    with_clone(|pair| {
        let attempt = unregistered(pair);
        let error = attempt
            .registered(pair, 1, 0)
            .err()
            .expect("expired start accepted");
        assert!(
            error.contains("expected active") && error.contains("Ready at"),
            "{error}"
        );
        let live = launched(pair);
        assert!(pair.stats(&live)["roots"].as_array().unwrap().is_empty());
        pair.shutdown(live);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn expired_after_prepare_cannot_claim_an_active_registration() {
    with_clone(|pair| {
        // Ready before the hook starts, so the hook joins at once. One it launches itself can be
        // Ready too late for its two seconds: it then leaves an intent and never joins.
        drop(unregistered(pair));
        crate::poll::until(deadline(), 5, || {
            socket::ping(pair.scratch, deadline()).is_ok_and(|p| p.lifecycle == Lifecycle::Ready)
        });
        let attempt = Attempt::new(&pair.settings[0]);
        let call = pair.spawn(
            0,
            Harness::Codex,
            "session-start",
            crate::start(pair, "startup"),
            command::Sink::Capture,
            &format!("--scratch-probe={}:expire", attempt.number),
        );
        let out = call.finish();
        assert_eq!(
            (out.code, out.out.as_deref(), out.err.as_str()),
            (0, Some(""), "")
        );
        assert!(attempt.began.elapsed() >= Duration::from_secs(2));
        let error = attempt
            .registered(pair, 1, 0)
            .err()
            .expect("watchdog exit accepted");
        assert!(
            error.contains("native=[\"joined ")
                && (error.contains("\", \"silent ") || error.contains("\", \"prepared "))
                && !error.contains("complete ")
                && error.contains("without matching native success"),
            "{error}"
        );
        let live = launched(pair);
        assert_eq!(pair.stats(&live)["roots"][0]["phase"], "active");
        pair.shutdown(live);
    });
}

#[path = "late_ready.rs"]
mod late_ready;

fn launched(pair: &Pair<'_>) -> Live {
    let owner = socket::ping(pair.scratch, deadline()).unwrap();
    let launches = pair.launcher.launches();
    assert_eq!(launches.len(), 1);
    let server = Server {
        id: owner.incarnation.clone(),
        pid: children::pid(&launches[0].into()),
    };
    Live {
        server,
        owner,
        launches,
        engines_fail: false,
    }
}
