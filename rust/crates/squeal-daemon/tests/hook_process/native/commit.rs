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

/// 032-742: no hook waits for the listing after a switch. The report comes with
/// a later hook of the session, also when that only reads or ends the turn.
#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn the_report_after_a_switch_comes_with_a_later_hook() {
    use std::os::unix::fs::PermissionsExt;
    for (entry, name) in [("post-tool-batch", "PostToolBatch"), ("stop", "Stop")] {
        fixture::with_clone(|pair| {
            let root = &pair.roots[0].path.clone();
            let base = root.parent().unwrap();
            let config = root.join("squeal.config.json");
            let checks = r#"{"checks":[{"name":"fast","runner":"nodeTest","at":"edit"}],"#;
            let text = fs::read_to_string(&config).unwrap();
            fs::write(config, text.replacen('{', checks, 1)).unwrap();
            git(root, &["add", "."]);
            git(root, &["commit", "-qm", "policy"]);
            git(root, &["checkout", "-qb", "other"]);
            let helper = fs::read_to_string(root.join("helper.mjs")).unwrap();
            fs::write(root.join("helper.mjs"), format!("{helper}\n// other\n")).unwrap();
            git(root, &["commit", "-qam", "other"]);
            git(root, &["checkout", "-q", "-"]);
            let (hold, shim) = (base.join("hold-git"), base.join("git-hold"));
            let wait =
                "while [ -e \"$0.on\" ] && [ $n -lt 400 ]; do /bin/sleep .02; n=$((n+1)); done";
            let text = format!("#!/bin/sh\nn=0\n{wait}\nexec /usr/bin/git \"$@\"\n")
                .replace("$0.on", hold.to_str().unwrap());
            fs::write(&shim, text).unwrap();
            fs::set_permissions(&shim, fs::Permissions::from_mode(0o700)).unwrap();
            let file = base.join("settings-0");
            let settings = fs::read_to_string(&file).unwrap();
            fs::write(
                file,
                settings.replace("/usr/bin/git", shim.to_str().unwrap()),
            )
            .unwrap();
            let d = empty_start(pair);
            C.start(pair, "startup", &header(0, true));

            fs::write(&hold, "").unwrap();
            git(root, &["checkout", "-q", "other"]);
            let head = squeal_presence::read_git_head(root).unwrap().unwrap();
            let (first, _, payload) = C.post_input(pair);
            let now = Instant::now();
            let out = pair.native(0, ClaudeCode, first, payload, Capture);
            let said = out.finish().out.unwrap();
            let took = now.elapsed();
            assert!(took < Duration::from_millis(450), "{took:?}: {said}");
            // Neither the report nor the results of the old commit as current.
            assert!(!said.contains("Commit "), "{said}");
            assert!(!said.contains("current"), "{said}");
            fs::remove_file(&hold).unwrap();
            let key = pair.key(0, "claude", "main");
            let row = format!("commit-reports:{}", key.identity().worktree_id);
            let seen = format!("%\"seen\":\"{head}\"%");
            crate::poll::until(Instant::now() + Duration::from_secs(10), 20, || {
                let sql = "SELECT count(*) FROM meta WHERE key=?1 AND value LIKE ?2";
                let stored = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                    tx.query_row(sql, (&row, &seen), |r| r.get::<_, i64>(0))
                });
                stored.unwrap() == 1
            });
            let payload = object! {
                "session_id" => "claude", "hook_event_name" => name,
                "cwd" => pair.roots[0].name(),
                "tool_calls" => array![object! {"tool_name" => "Read"}]
            };
            // The engine may still close its run, on Node 22 nearly always. No
            // hook waits for a commit report alone (032-716): it says nothing,
            // and one of the next hooks brings the report. A hook that waited
            // for it in vain leaves it for 30 s (`boundary/short.rs`).
            let mut said = String::new();
            crate::poll::until(Instant::now() + Duration::from_secs(60), 20, || {
                let out = pair.native(0, ClaudeCode, entry, payload.clone(), Capture);
                said = out.finish().out.unwrap();
                !said.is_empty()
            });
            assert!(
                said.contains(&format!("Commit {}:", &head[..7])),
                "{name}: {said}"
            );
            pair.shutdown(d);
        });
    }
}
