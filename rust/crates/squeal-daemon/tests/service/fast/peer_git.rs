use super::*;

#[test]
fn git_releases_the_peer_and_rechecks_after_the_only_probe() {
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
  n=0
  while ! test -f ../released; do
    n=$((n+1))
    test "$n" -le 70 || exit 1
    sleep 0.01
  done
fi
exec /usr/bin/git "$@"
"#,
        )
        .unwrap();
        fs::set_permissions(&f.settings.git, fs::Permissions::from_mode(0o700)).unwrap();
        let setup = main(true);
        peer(&f, &setup, |ctx| in_turn(ctx, &setup, || {})).unwrap();
        write(&f, PENDING);
        let h = main(true);
        let result = thread::scope(|scope| {
            let fast = scope.spawn(|| {
                f.service.peer_fast(
                    &f.settings,
                    &h,
                    start(&f, &h),
                    end(),
                    || true,
                    |_, reply| Ok(reply.encode()?),
                )
            });
            wait(|| dir.join("entered").exists() || fast.is_finished());
            assert!(dir.join("entered").exists());
            if moved {
                prompt(&f, &h);
            } else {
                // A concurrent Slow record must be visible after Git releases.
                let mut slow = stop("main", Event::StopSlow { guarded: false });
                slow.harness = h.harness;
                let Prior::Expected(expected) = prior(&f, &h) else {
                    unreachable!()
                };
                peer(&f, &slow, |ctx| {
                    ctx.prelude(
                        &slow,
                        &Operation::RecordWait {
                            engine: None,
                            expected,
                        },
                        false,
                    )
                })
                .unwrap();
            }
            fs::write(dir.join("released"), "").unwrap();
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
