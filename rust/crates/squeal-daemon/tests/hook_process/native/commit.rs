use super::*;
use std::{
    fs,
    time::{Duration, Instant},
};

fn post(pair: &Pair<'_>) -> String {
    let (entry, _, payload) = X.post_input(pair);
    let out = pair.native(0, Codex, entry, payload, Capture).finish();
    assert_eq!(out.code, 0);
    assert_eq!(out.err, "");
    out.out.unwrap()
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn tool_boundary_reports_once_only_with_checks() {
    for configured in [true, false] {
        fixture::with_clone(|pair| {
            let root = pair.roots[0].path.clone();
            if configured {
                let config = root.join("squeal.config.json");
                let text = fs::read_to_string(&config).unwrap().replacen(
                    '{',
                    r#"{"checks":[{"name":"fast","runner":"nodeTest","at":"edit"}],"#,
                    1,
                );
                fs::write(config, text).unwrap();
            }
            git(&root, &["add", "."]);
            git(&root, &["commit", "-qm", "policy"]);
            let d = empty_start(pair);
            let start = pair
                .native(0, Codex, "session-start", start(pair, "startup"), Capture)
                .finish();
            assert_eq!(start.code, 0);
            X.paid(pair, true, 0);
            git(&root, &["commit", "--allow-empty", "-qm", "new HEAD"]);
            let head = squeal_presence::read_git_head(&root).unwrap().unwrap();
            let now = Instant::now();
            let line = post(pair);
            assert!(now.elapsed() < Duration::from_secs(2));
            assert_eq!(
                line.contains(&format!("Commit {}:", &head[..7])),
                configured,
                "{line}"
            );
            let id = pair
                .key(0, "session", "main")
                .identity()
                .worktree_id
                .clone();
            let stored = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                tx.query_row(
                    "SELECT value FROM meta WHERE key=?",
                    [format!("commit-reports:{id}")],
                    |r| r.get::<_, String>(0),
                )
            })
            .unwrap();
            assert_eq!(squeal_json::parse(&stored).unwrap()["seen"], head.as_str());
            assert!(!post(pair).contains("Commit "));
            pair.shutdown(d);
        });
    }
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn stalled_report_does_not_hold_a_tool_call_or_drop_the_report() {
    use std::os::unix::fs::PermissionsExt;
    fixture::with_clone(|pair| {
        let root = &pair.roots[0].path.clone();
        let base = root.parent().unwrap();
        let shim = base.join("git-delay");
        fs::write(&shim,"#!/bin/sh\nif [ \"$1\" = ls-tree ]; then sleep 1.4; exit 42; fi\nexec /usr/bin/git \"$@\"\n").unwrap();
        fs::set_permissions(&shim, fs::Permissions::from_mode(0o700)).unwrap();
        let file = base.join("settings-0");
        let cfg = fs::read_to_string(&file)
            .unwrap()
            .replace("/usr/bin/git", shim.to_str().unwrap());
        fs::write(file, cfg).unwrap();
        let d = empty_start(pair);
        X.start(pair, "startup", &header(0, true));
        git(root, &["commit", "--allow-empty", "-qm", "slow Git"]);
        let now = Instant::now();
        let line = post(pair);
        let elapsed = now.elapsed();
        assert!(
            (Duration::from_millis(450)..Duration::from_secs(1)).contains(&elapsed),
            "{elapsed:?}: {line}"
        );
        assert!(!line.contains("Commit "));
        crate::poll::until(now + Duration::from_secs(5), 20, || {
            writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                tx.query_row(
                    "SELECT count(*) FROM meta WHERE key LIKE 'commit-reports:%'
                    AND value LIKE '%git ls-tree exited with 42%'",
                    [],
                    |r| r.get::<_, i64>(0),
                )
            })
            .unwrap()
                == 1
        });
        pair.shutdown(d);
    });
}
