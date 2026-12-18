use super::*;
use crate::service::faults::peer_clock::GitGate;

#[test]
fn git_releases_the_peer_and_rechecks_after_the_only_probe() {
    check_peer(GitGate::Reentry);
}

#[test]
fn peer_is_available_at_git_probe_entry() {
    check_peer(GitGate::Entry);
}

fn check_peer(at: GitGate) {
    use std::os::unix::fs::PermissionsExt;
    for moved in [false, true] {
        let mut f = Fixture::new();
        let root = &f.settings.root;
        let dir = root.parent().unwrap();
        fs::write(
            root.join("squeal.config.json"),
            r#"{"checks":[{"name":"suite","runner":"vitest","at":"stop"}]}"#,
        )
        .unwrap();
        f.settings.git = dir.join("git");
        fs::write(
            &f.settings.git,
            r#"#!/bin/sh
umask 077
if [ "$1" = status ]; then
  echo status >> ../entered
fi
exec /usr/bin/git "$@"
"#,
        )
        .unwrap();
        fs::set_permissions(&f.settings.git, fs::Permissions::from_mode(0o700)).unwrap();
        let h = main(true);
        peer(&f, &h, |ctx| in_turn(ctx, &h, || {})).unwrap();
        write(&f, PENDING);
        let (paused, ready) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        let result = thread::scope(|scope| {
            let fast = scope.spawn(|| {
                let clock = EventClock::start();
                clock.gate_git(at, paused, resume);
                let h = first_entry(h.clone());
                f.service.peer_fast(
                    &f.settings,
                    &h,
                    start(&f, &h),
                    end(),
                    || true,
                    |_, reply| Ok(reply.encode()?),
                )
            });
            // Stop just before the probe or just after it, never while the
            // real Git subprocess budget is ticking.
            ready
                .recv_timeout(Duration::from_secs(8))
                .unwrap_or_else(|e| panic!("Fast did not reach Git {at:?}: {e}"));
            assert_eq!(
                dir.join("entered").try_exists().unwrap(),
                at == GitGate::Reentry
            );
            if moved {
                prompt(&f, &h);
            } else {
                // A concurrent Slow record must be visible after Git releases.
                let mut slow = stop("main", Event::StopSlow { guarded: false });
                slow.harness = h.harness;
                let Prior::Expected(expected) = prior(&f, &h) else {
                    unreachable!()
                };
                let op = Operation::RecordWait {
                    engine: None,
                    expected,
                };
                let record = || peer(&f, &slow, |ctx| ctx.prelude(&slow, &op, false));
                if at == GitGate::Entry {
                    // Negative control: the same admission must detect real
                    // lifecycle exclusion while Fast is still stopped.
                    let blocked = f.service.lifecycle.exclusive(end(), || Ok(record().err()));
                    assert_eq!(blocked, Ok(Some(Refusal::Busy)));
                }
                record().unwrap();
            }
            release.send(()).unwrap();
            fast.join().unwrap()
        });
        assert_eq!(fs::read_to_string(dir.join("entered")).unwrap(), "status\n");
        if moved {
            assert_eq!(result.err(), Some(Refusal::Conflict));
            assert!(turn(&f, &h).unwrap().idle.is_none());
        } else {
            silent(Reply::decode(&result.unwrap().break_value().unwrap()).unwrap());
            assert!(turn(&f, &h).unwrap().idle.unwrap().handoff_at.is_some());
        }
    }
}
