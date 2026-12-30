//! 032-542: the stop mark, and the stop's wait, after a start and a stop
//! overlapped. The order at the daemon decides who won.
use super::{
    leaving::{Owner, REGISTER, STATS, beside, send},
    *,
};
use std::{
    process::Stdio,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    thread,
};

const UNREGISTER: u8 = 6;
const STATUS: u8 = 2;

/// The inventory of `owner` with this root active under `letter`'s id.
pub(super) fn active(r: &Repo, owner: &Owner, letter: &str) -> String {
    format!(
        r#"{{"server":"{}","pid":{},"roots":[{{"worktree":"{}","phase":"active","registration":"{}","hostPids":[]}}]}}"#,
        owner.token,
        std::process::id(),
        r.id,
        letter.repeat(32)
    )
}

pub(super) fn root_lock(r: &Repo) -> Connection {
    let db = Connection::open(r.dir.join(format!("locks/{}.sqlite", r.id))).unwrap();
    db.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE")
        .unwrap();
    db
}

/// A real stop ends the stand-in `old`, which leaves. `between` runs before
/// the stop hears that its target is gone. Its own lock on the root is handed
/// over, so the stop knows that a native owner held it.
pub(super) fn stop_meets(
    r: &Repo,
    args: &[&str],
    between: impl FnOnce(Connection),
) -> (Output, Duration) {
    r.run(&["stop", "--until-start"], 0);
    fs::remove_file(r.mark()).unwrap();
    let mut old = Owner::bound(r, 'a');
    let lock = root_lock(r);
    let child = r
        .cli()
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Who holds the lock, again when one read of its holders missed the owner, then the stop
    // itself.
    let row = active(r, &old, "1");
    let mut stream = loop {
        let (mut stream, tag) = old.asked();
        if tag == UNREGISTER {
            break stream;
        }
        assert_eq!(tag, STATS);
        send(&mut stream, &format!(r#"[1,"{}",true,{row}]"#, old.token));
    };
    old.leaves();
    between(lock);
    let began = Instant::now();
    send(&mut stream, &format!(r#"[1,"{}",true,{{}}]"#, old.token));
    (child.wait_with_output().unwrap(), began.elapsed())
}

fn overtaken(r: &Repo, (out, took): &(Output, Duration)) {
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains(r.root.to_str().unwrap()) && err.contains("started again"),
        "{err}"
    );
    assert!(*took < Duration::from_secs(5), "{took:?}");
}

const STOPS: [&[&str]; 2] = [&["stop"], &["stop", "--until-start"]];

/// a. Start is served, then the old stop writes.
#[test]
fn a_stop_that_lost_to_a_served_start_leaves_no_mark() {
    for args in STOPS {
        let r = Repo::new();
        let met = stop_meets(&r, args, |lock| {
            drop(lock);
            r.run(&["start"], 0);
        });
        overtaken(&r, &met);
        if args.len() == 2 {
            let err = String::from_utf8_lossy(&met.0.stderr);
            assert!(
                err.contains("squeal start") && !err.contains("--until-start"),
                "{err}"
            );
        }
        assert!(!r.mark().exists(), "{args:?}");
        // The next stop has no rival: it stops that daemon and is marked.
        r.run(args, 0);
        assert!(r.mark().exists(), "{args:?}");
    }
}

/// 032-1191: one hook already past preflight can win a plain stop. A held
/// stop retires that replacement once, never a served explicit start.
#[test]
fn a_hook_beside_a_stop_voids_only_a_plain_mark() {
    for args in STOPS {
        let r = Repo::new();
        let mut new = None;
        let met = stop_meets(&r, args, |lock| {
            let owner = Owner::bound(&r, 'b');
            let row = active(&r, &owner, "2");
            new = Some(thread::spawn(move || {
                // The holder of the lock is never waited for.
                owner.answers(STATS, &row);
                if args.len() == 2 {
                    let (mut stream, tag) = owner.asked();
                    assert_eq!(tag, UNREGISTER);
                    drop(lock);
                    let mut owner = owner;
                    owner.leaves();
                    send(&mut stream, &format!(r#"[1,"{}",true,{{}}]"#, owner.token));
                } else {
                    drop(lock);
                }
            }));
        });
        new.unwrap().join().unwrap();
        if args.len() == 2 {
            assert!(met.0.status.success(), "{met:?}");
        } else {
            overtaken(&r, &met);
            assert!(String::from_utf8_lossy(&met.0.stderr).contains("--until-start"));
        }
        assert_eq!(r.mark().exists(), args.len() == 2, "{args:?}");
    }
}

/// b. The old stop writes while the start runs, then the start is served.
/// e. The mark of another worktree of the clone is not touched.
#[test]
fn a_served_start_clears_the_mark_of_the_stop_it_beat() {
    for mark in [r#"{"at":1,"tree":null}"#, r#"{"at":1,"untilStart":true}"#] {
        let r = Repo::new();
        let sibling = r.dir.join("locks/0123456789abcdef.sqlite.stopped");
        let out = beside(&r, |o| {
            o.seen();
            // The start is past its first clearing.
            fs::write(r.mark(), mark).unwrap();
            fs::write(&sibling, mark).unwrap();
        });
        assert!(out.status.success(), "{out:?}");
        assert!(!r.mark().exists(), "{mark}");
        assert_eq!(fs::read_to_string(&sibling).unwrap(), mark);
    }
}

/// c. A new stop ends the start's own registration before the start clears.
/// The same steps without that stop clear the mark: the registration decides.
#[test]
fn a_mark_newer_than_the_served_registration_stays() {
    for (stopped, letter) in [(true, None), (true, Some("4")), (false, Some("3"))] {
        let r = Repo::new();
        beside(&r, |o| {
            o.answers(STATS, &o.inventory());
            o.answers(
                REGISTER,
                &format!(r#"{{"registration":"{}"}}"#, "3".repeat(32)),
            );
            o.answers(STATS, &active(&r, o, "3"));
            o.answers(STATUS, "{}");
            fs::write(r.mark(), r#"{"at":1}"#).unwrap();
            // None is left, or a later start's.
            let now = letter.map_or_else(|| o.inventory(), |l| active(&r, o, l));
            o.answers(STATS, &now);
            thread::sleep(Duration::from_millis(200));
        });
        assert_eq!(r.mark().exists(), stopped, "{letter:?}");
    }
}

/// The stop wrote first and waits for the lock when a later daemon, which
/// holds it, starts to serve.
#[test]
fn a_stop_ends_its_lock_wait_when_a_later_daemon_serves() {
    let r = Repo::new();
    thread::scope(|scope| {
        let mut new = None;
        let met = stop_meets(&r, &["stop"], |lock| {
            let r = &r;
            new = Some(scope.spawn(move || {
                let _lock = lock;
                let end = Instant::now() + Duration::from_secs(10);
                while !r.mark().exists() {
                    assert!(Instant::now() < end, "no mark");
                    thread::sleep(Duration::from_millis(5));
                }
                let mut owner = Owner::bound(r, 'b');
                owner.answers(STATS, &active(r, &owner, "2"));
                // Until the stop has read it, the lock stays held.
                thread::sleep(Duration::from_millis(500));
                owner.leaves();
            }));
        });
        overtaken(&r, &met);
        new.unwrap().join().unwrap();
    });
}

/// One "busy" is no answer: the stop asks again and hears of the start that
/// beat it. While nobody answers, no mark is written and the stop says so.
#[test]
fn a_busy_successor_is_asked_again_and_never_taken_for_none() {
    for (args, healthy) in STOPS.into_iter().flat_map(|a| [(a, true), (a, false)]) {
        let r = Repo::new();
        let over = AtomicBool::new(false);
        let met = thread::scope(|scope| {
            let met = stop_meets(&r, args, |lock| {
                let id = "2".repeat(32);
                // What a served start leaves in the mark's lock file.
                Connection::open(r.mark().with_extension("stopped.lock"))
                    .unwrap()
                    .execute_batch(&format!(
                        "CREATE TABLE IF NOT EXISTS served(id INTEGER PRIMARY KEY, v TEXT);
                         INSERT OR REPLACE INTO served VALUES (1,'{id}')"
                    ))
                    .unwrap();
                let mut owner = Owner::bound(&r, 'b');
                let row = active(&r, &owner, "2");
                let over = &over;
                scope.spawn(move || {
                    // The silent one is not waited for by its lock.
                    let _lock = healthy.then_some(lock);
                    let end = Instant::now() + Duration::from_secs(30);
                    let mut busy = false;
                    while !over.load(Relaxed) && Instant::now() < end {
                        let Ok((stream, _)) = owner.listener.as_ref().unwrap().accept() else {
                            thread::sleep(Duration::from_millis(1));
                            continue;
                        };
                        stream.set_nonblocking(false).unwrap();
                        // Only a "busy" that was sent counts as the first answer.
                        if healthy && busy {
                            owner.serve(stream, |_| Some(format!("true,{row}")));
                        } else {
                            busy |= owner.serve(stream, |_| Some("false,0".into()));
                        }
                    }
                    owner.leaves();
                });
            });
            over.store(true, Relaxed);
            met
        });
        assert!(!r.mark().exists(), "{args:?} {healthy} {met:?}");
        if healthy {
            overtaken(&r, &met);
        } else {
            assert_eq!(met.0.status.code(), Some(i32::from(args.len() == 2)));
            let err = String::from_utf8_lossy(&met.0.stderr);
            assert!(err.contains("could not record the stop"), "{err}");
        }
    }
}

/// 032-596: both starts clear the same stop mark. One waits for the other, and
/// a stop after them still wins.
#[test]
fn two_starts_after_a_stop_get_one_daemon() {
    let r = Repo::new();
    r.run(&["start"], 0);
    for _ in 0..12 {
        r.run(&["stop"], 0);
        assert!(r.mark().exists());
        let starts = [(); 2].map(|()| {
            let mut start = r.cli();
            start.arg("start").stdout(Stdio::piped());
            start.stderr(Stdio::piped()).spawn().unwrap()
        });
        let outs = starts.map(|start| start.wait_with_output().unwrap());
        assert!(outs.iter().all(|out| out.status.success()), "{outs:?}");
        assert!(!r.mark().exists());
        let end = Instant::now() + Duration::from_secs(5);
        let (s, owner) = (r.layout().unwrap(), super::busy_store::owner(&r).unwrap());
        let stats = socket::call(&s, &owner, &Request::Stats, end)
            .unwrap()
            .unwrap();
        assert_eq!(stats["roots"].as_array().unwrap().len(), 1, "{stats:?}");
    }
    r.run(&["stop"], 0);
    assert!(r.mark().exists() && super::busy_store::owner(&r).is_none());
}
