//! 032-248: first Fast on a stopped root with no main consumer.
use super::*;
use squeal_keys::digest::sha256_hex;
use std::{
    io::Write,
    os::unix::fs::PermissionsExt,
    path::Path,
    time::{Duration, Instant},
};

fn replace(path: &Path, old: &str, new: &str) {
    let raw = fs::read_to_string(path).unwrap();
    assert!(raw.contains(old));
    fs::write(path, raw.replacen(old, new, 1)).unwrap();
}

fn mark(pair: &Pair<'_>) -> tempfile::NamedTempFile {
    let key = pair.key(0, "session", "main");
    let digest = sha256_hex(&[
        pair.scratch.clone_id().as_bytes(),
        b"\0",
        key.identity().worktree_id.as_bytes(),
    ]);
    let socket = pair.scratch.socket().unwrap();
    let mut file = tempfile::Builder::new()
        .prefix(&format!("stop-{digest}.json"))
        .rand_bytes(0)
        .tempfile_in(socket.parent().unwrap())
        .unwrap();
    file.write_all(br#"{"at":1,"untilStart":true,"tree":null}"#)
        .unwrap();
    file
}

// Side producers arrive in Wave 9. Use the same scratch rows as service/fast/sides.
fn seed(pair: &Pair<'_>) {
    use writer::{Completion, Job, Priority, Writers};
    let _guard = ServerGuard::acquire(pair.scratch).unwrap();
    let writers = Writers::open(pair.scratch).unwrap();
    let key = pair.key(0, "session", "main");
    let tickets = [
        (StoreKind::Code, r#"INSERT INTO meta VALUES('pass:@id','{"revision":1}');
        INSERT INTO checks VALUES(1,'x.ts','fn',0);
        INSERT INTO states VALUES('@id',1,'complexity','fail',23,20,10,'a',1,NULL,NULL);
        INSERT INTO transitions VALUES(NULL,'@id',1,'complexity','pass-to-fail','pass','fail',18,23,20,1,100);"#),
        (StoreKind::Lint, r#"INSERT INTO meta VALUES('lint-cursor:@id','{"revision":1,"environment":"env"}');
        INSERT INTO checks VALUES(1,'x.js','eslint');
        INSERT INTO states VALUES('@id',1,'fail','K','fail','F','blob',1,0,NULL,10);
        INSERT INTO transitions VALUES(NULL,'@id',1,'pass-to-fail','[]','[]',1,10);"#),
    ].map(|(kind, sql)| {
        let sql = sql.replace("@id", &key.identity().worktree_id);
        let job = Job::new("side", Priority::Edit, move |tx| tx.execute_batch(&sql));
        writers.writer(kind).submit(job).unwrap()
    });
    writers.close().unwrap();
    for mut ticket in tickets {
        let result = ticket.poll();
        assert!(
            matches!(result, Some(Completion::Committed(()))),
            "{result:?}"
        );
    }
    let config = pair.roots[0].path.join("squeal.config.json");
    replace(&config, "{", r#"{"lint":{"enabled":true},"#);
}

// TS shared/stop.ts::newsText returns the registration, not a delta. Unlike
// 232/244 there is no prior pass to announce or report to vote on. The Rust
// writer has a local run witness but not the TS failure-producers/keys pair
// used by known_failures. Keep the observed revision distinct from run time.
const NEWS: &str = "SQUEAL · registered at revision 1
Recorded at revision 1; workspace not confirmed.
Revision 1 (changed helper.mjs): The daemon is stopped until `squeal start` (`squeal stop --until-start`); no edit or Git operation starts one; results are as of revision 1. No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.
Known failures: 1 (1 test); 1 of 1 test file matched recorded inputs.
Complexity: 1 function over 20; squeal code lists them.
Lint: 1 file with findings; squeal lint lists them.

FAIL  [app] x.test.mjs > linked
      fixed diagnostic
      at x.test.mjs:26:33
      observed at revision 1. Recorded at an unknown time and load: the result that produced it is no longer identifiable in the store

Full output: squeal why '[app] x.test.mjs > linked'";

fn block() -> String {
    to_string(&object! {"decision"=>"block", "reason"=>NEWS})
}

// Neither the peer's passing result nor the unobserved repair replaced this run.
fn producer(pair: &Pair<'_>) -> (String, i64, String) {
    let key = pair.key(0, "session", "main");
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        tx.query_row(
            "SELECT run_id,recorded_at,r.key FROM results r
             JOIN known_states s USING(worktree_id,check_id,fingerprint)
             JOIN test_file_keys k ON k.worktree_id=s.worktree_id AND k.key=r.key
             WHERE s.worktree_id=? AND r.outcome='fail' AND r.revision=1 AND s.origin_kind='own'
             AND s.observed_at=r.revision AND s.commit_sha IS r.commit_sha",
            [&key.identity().worktree_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
    })
    .unwrap()
}

fn history(linked: bool, failing: bool, test: impl FnOnce(&Pair<'_>)) {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        pair.roots[0].edit(if failing { "broken" } else { "good" }, "before-loss");
        pair.produced(&d, 0, 1, i64::from(failing));
        let original = failing.then(|| producer(pair));
        pair.shutdown(d);
        seed(pair);
        pair.roots[0].edit(if failing { "good" } else { "broken" }, "unobserved");
        let peer = linked.then(|| {
            let payload = object! {
                "session_id"=>"peer", "hook_event_name"=>"SessionStart",
                "cwd"=>pair.roots[1].name(), "source"=>"startup"
            };
            let mut call = pair.native(1, Codex, "session-start", payload, Broken);
            pair.launcher.wait(2, &mut call);
            pair.launcher.release();
            let out = call.finish();
            assert_eq!((out.code, out.err), (0, String::new()));
            let d = pair.connect(2, 1);
            pair.produced(&d, 1, 0, 0);
            let pin = debt(pair, &pair.key(1, "peer", "main"), Codex, true, false);
            (d, pin)
        });
        let before = pair.launcher.launches();
        test(pair);
        if let Some(result) = original {
            assert_eq!(producer(pair), result);
        }
        assert_eq!(pair.launcher.launches(), before);
        if let Some((d, pin)) = peer {
            let stats = pair.stats(&d);
            let roots = stats["roots"].as_array().unwrap();
            assert_eq!(roots.len(), 1);
            assert_eq!(roots[0]["registration"], pair.roots[1].reg.as_str());
            peer_intact(pair, &d, &pin);
            pair.shutdown(d);
        }
    });
}

fn verify(pair: &Pair<'_>, pin: &Pin, failing: bool, ended: bool) {
    let state = paid(pair, pin, 1);
    assert!(state.delivered.is_none());
    if ended {
        let idle = state.idle.expect("silent Stop must End");
        assert_eq!(idle.revision, Some(1));
        assert_eq!(idle.keys, Some(vec![]));
        assert!(idle.files.is_empty() && !idle.new_files && idle.handoff_at.is_none());
    } else {
        assert!(state.idle.is_none());
    }
    let id = pin.key().identity();
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let stamp = consumers::preflight(tx, pin.key(), Some(pin), Codex)?.unwrap();
        assert_eq!(stamp.turn, 0);
        let registration = pin.key().registration(tx)?.unwrap();
        assert_eq!(registration["since"], 1);
        assert!(registration["scanned"].is_null());
        assert_eq!(
            pin.read(tx, Slot::Liveness)?.stored().unwrap()["state"],
            "stopped by request"
        );
        let (check, fingerprint): (i64, Option<String>) = tx.query_row(
            "SELECT check_id,fingerprint FROM known_states s JOIN checks c ON s.check_id=c.id
             WHERE worktree_id=? AND c.kind='test' AND observed_at=1 AND origin_kind='own'",
            [&id.worktree_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let view = pin.view(tx)?.told(check).unwrap();
        let outcome = if failing {
            Outcome::Fail
        } else {
            Outcome::Pass
        };
        assert_eq!(view.outcome, outcome);
        assert_eq!(view.told_at, pin.registered_at());
        assert_eq!(view.fingerprint, fingerprint);
        let lines = lifecycle::lines(tx, pin, "squeal")?;
        assert_eq!(
            lines.code.unwrap(),
            "Complexity: 1 function over 20; squeal code lists them."
        );
        assert_eq!(
            lines.lint.unwrap(),
            "Lint: 1 file with findings; squeal lint lists them."
        );
        Ok(())
    })
    .unwrap();
    for (kind, evidence) in [
        (StoreKind::Code, "measure='complexity' AND threshold=20"),
        (StoreKind::Lint, "fingerprint='F'"),
    ] {
        writer::snapshot(pair.scratch, kind, |tx| {
            let key = format!("dev-surface:{}:{}:main", id.worktree_id, id.session_id);
            let stamp: String =
                tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))?;
            assert_eq!(
                squeal_json::parse(&stamp).unwrap(),
                array![&id.session_id, "main", &pin.generation().0, 1]
            );
            let sql = format!(
                "SELECT told_at FROM views WHERE worktree_id=? AND session_id=? AND agent_id='main'
                    AND check_id=1 AND outcome='fail' AND told='count' AND {evidence}"
            );
            let told: i64 = tx.query_row(&sql, [&id.worktree_id, &id.session_id], |r| r.get(0))?;
            assert_eq!(told, pin.registered_at());
            Ok(())
        })
        .unwrap();
    }
}

fn first(linked: bool, failing: bool) {
    history(linked, failing, |pair| {
        let marker = mark(pair);
        let expected = if failing { block() } else { String::new() };
        for (session, lost) in [("session", false), ("broken-pipe", true)] {
            let key = pair.key(0, session, "main");
            let stop = object! {"session_id"=>session,"hook_event_name"=>"Stop","cwd"=>pair.roots[0].name()};
            let prior =
                writer::snapshot(pair.scratch, StoreKind::Main, |tx| key.absence(tx)).unwrap();
            assert!(prior.is_some());
            if lost {
                lost_live(pair, 0, Codex, "stop", stop.clone());
            } else {
                check(pair, "stop", stop.clone(), &expected);
            }
            let pin = writer::snapshot(pair.scratch, StoreKind::Main, |tx| key.resolve(tx))
                .unwrap()
                .unwrap();
            verify(pair, &pin, failing, !failing);
            check(pair, "stop", stop, "");
            verify(pair, &pin, failing, true);
        }
        writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
            let n = i64::from(linked);
            let count = |sql| tx.query_row(sql, [], |r| r.get::<_, i64>(0));
            assert_eq!(count("SELECT count(*) FROM consumers")?, n + 2);
            assert_eq!(
                count("SELECT count(*) FROM meta WHERE key LIKE 'dev.hook-seed:%'")?,
                n
            );
            Ok(())
        })
        .unwrap();
        marker.close().unwrap();
    });
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn private_first() {
    first(false, true);
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn peer_first() {
    first(true, true);
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn private_ends_at_open() {
    first(false, false);
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn peer_ends_at_open() {
    first(true, false);
}

const GIT: &str = r#"#!/bin/sh
set -eu
umask 077
if [ "$1" = status ]; then
    echo status >> ../entered
    n=0
    while ! test -e ../released; do
        n=$((n+1))
        test "$n" -le 100 || exit 1
        sleep 0.01
    done
    echo resumed >> ../entered
fi
exec /usr/bin/git "$@"
"#;

// A required group forces a clean-HEAD probe between first admission and
// opening. Remove the actual stop mark there, not before preflight. The
// second call with a new mark proves the gated Git and policy can succeed.
fn suppression(linked: bool) {
    history(linked, true, |pair| {
        let root = &pair.roots[0].path;
        let gate = root.with_file_name("first-git");
        fs::write(&gate, GIT).unwrap();
        fs::set_permissions(&gate, fs::Permissions::from_mode(0o700)).unwrap();
        let settings = root.with_file_name("settings-0");
        replace(&settings, "/usr/bin/git", gate.to_str().unwrap());
        let config = root.join("squeal.config.json");
        let required = r#"{"checks":[{"name":"suite","runner":"nodeTest","at":"stop"}],"#;
        replace(&config, "{", required);

        let key = pair.key(0, "session", "main");
        let absent = writer::snapshot(pair.scratch, StoreKind::Main, |tx| key.absence(tx))
            .unwrap()
            .unwrap();
        let marker = mark(pair);
        let cwd = pair.roots[0].name();
        let quiet = object! {"session_id"=>"session","hook_event_name"=>"Stop","cwd"=>cwd,"stop_hook_active"=>true};
        let child = object! {"session_id"=>"session","hook_event_name"=>"SubagentStop","cwd"=>cwd,"agent_id"=>"child"};
        check(pair, "stop", quiet, "");
        check(pair, "subagent-stop", child, "");
        remaining(pair, i64::from(linked));
        let entered = root.with_file_name("entered");
        assert!(!entered.exists());
        let stop = input(pair, "Stop");
        let mut call = pair.native(0, Codex, "stop", stop.clone(), Capture);
        let by = Instant::now() + Duration::from_secs(2);
        while !entered.exists() {
            call.assert_running();
            assert!(Instant::now() < by, "expected outside Git");
            std::thread::sleep(Duration::from_millis(2));
        }
        marker.close().unwrap();
        fs::write(root.with_file_name("released"), "").unwrap();
        let out = call.finish();
        assert_eq!(
            (out.code, out.err, out.out.unwrap()),
            (0, String::new(), String::new())
        );
        assert_eq!(fs::read_to_string(&entered).unwrap(), "status\nresumed\n");
        remaining(pair, i64::from(linked));
        assert!(
            writer::snapshot(pair.scratch, StoreKind::Main, |tx| absent.current(tx, &key)).unwrap()
        );
        for kind in [StoreKind::Code, StoreKind::Lint] {
            writer::snapshot(pair.scratch, kind, |tx| {
                let views: i64 = tx.query_row(
                    "SELECT count(*) FROM views WHERE worktree_id=?",
                    [&key.identity().worktree_id],
                    |r| r.get(0),
                )?;
                assert_eq!(views, 0);
                Ok(())
            })
            .unwrap();
        }
        let _mark = mark(pair);
        check(pair, "stop", stop, &block());
        assert_eq!(
            fs::read_to_string(&entered).unwrap(),
            "status\nresumed\nstatus\nresumed\n"
        );
    });
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn private_loses_suppression() {
    suppression(false);
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn peer_loses_suppression() {
    suppression(true);
}
