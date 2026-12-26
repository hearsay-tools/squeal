//! 032-255: A's local witness survives B replacing the shared result.
use super::*;
use squeal_daemon::results;
use squeal_engine::outcomes::Known;
use squeal_states::model::{CheckId, Kind};

const UNKNOWN: &str = "Recorded at an unknown time and load: the result that produced it is no longer identifiable in the store";

// Read the producing run, never the load of this test process at rendering.
pub(super) fn recorded_here(pair: &Pair<'_>, revision: i64) -> String {
    let key = pair.key(0, "session", "main");
    let load: f64 = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        tx.query_row(
            "SELECT j.value FROM meta m, json_each(m.value) j JOIN results r ON r.run_id=j.key
             WHERE m.key='failed-run-loads' AND r.worktree_id=? AND r.revision=? AND r.outcome='fail'",
            (&key.identity().worktree_id, revision), |r| r.get(0))
    }).unwrap();
    assert!(load.is_finite() && load >= 0.);
    let busy = if load >= 1. {
        "; if the changed files are not the cause, `squeal retry x.test.mjs --reason load` runs it once more when the one-minute load average is below the CPU count"
    } else {
        ""
    };
    format!(
        "No pass at these inputs is on record before this failure: look first at the changed files it reads; recorded just now in this worktree at revision {revision}, load {} per CPU when it ran; no retry asked at these inputs{busy}",
        squeal_text::js::to_fixed(load, 2)
    )
}

// TS shared/stop.ts::newsText returns the registration, not a delta. Neither
// proof of the original run nor the stop mark confirms today's workspace.
fn header(sides: &str, location: &str, origin: &str) -> String {
    let news = format!("SQUEAL · registered at revision 1
Recorded at revision 1; workspace not confirmed.
Revision 1 (changed helper.mjs): The daemon is stopped until `squeal start` (`squeal stop --until-start`); no edit or Git operation starts one; results are as of revision 1. No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.
Known failures: 1 (1 test); 1 of 1 test file matched recorded inputs.{sides}

FAIL  [app] x.test.mjs > linked
      fixed diagnostic
      at {location}
      observed at revision 1. {origin}

Full output: squeal why '[app] x.test.mjs > linked'");
    to_string(&object! {"decision"=>"block", "reason"=>news})
}

pub(super) fn block(pair: &Pair<'_>) -> String {
    let sides = "
Complexity: 1 function over 20; squeal code lists them.
Lint: 1 file with findings; squeal lint lists them.";
    header(sides, "x.test.mjs:26:33", &recorded_here(pair, 1))
}

// Identical inputs, throw and fingerprint, but two distinct test-file frames.
const BROKEN: &str = "export default function fail() { throw Error('fixed diagnostic'); }";
const CALLS: &str = "  if (typeof value === 'function') {
    if (process.cwd().endsWith('/linked')) value();
    else value();
  }";

fn evidence(pair: &Pair<'_>, owner: usize) -> Known {
    let ids = [0, 1].map(|i| {
        pair.key(i, "session", "main")
            .identity()
            .worktree_id
            .clone()
    });
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let witness = |i: usize| {
            let mut rows = results::load(tx, &ids[i])?;
            assert_eq!(rows.len(), 1);
            let (file, known) = rows.pop().unwrap();
            assert_eq!(
                (file.project.as_str(), file.path.as_str()),
                ("app", "x.test.mjs")
            );
            assert_eq!(known.run.worktree, ids[i]);
            assert_eq!(known.run.revision, 1);
            assert!(
                known
                    .run
                    .run_id
                    .starts_with(&format!("{}-", pair.roots[i].reg))
            );
            assert_eq!(known.states.len(), 2);
            assert!(known.states.iter().any(|s| s.outcome == Outcome::Fail));
            Ok::<_, rusqlite::Error>(known)
        };
        let a = witness(0)?;
        let loaded: i64 = tx.query_row(
            "SELECT count(*) FROM meta m, json_each(m.value) j WHERE m.key='failed-run-loads'",
            [],
            |r| r.get(0),
        )?;
        // The new failure ran once more, the peer's confirmed it (001-170).
        assert_eq!(loaded, (owner + 2) as i64, "no loads for initial passes");
        let replacement = (owner == 1).then(|| witness(1)).transpose()?;
        let current = replacement.as_ref().unwrap_or(&a);
        assert_eq!(a.key, current.key);
        assert_eq!(a.run.commit, current.run.commit);
        // The entire (check, key) slot, not just a lookalike failure. A's
        // known state still matches it even when the producing run is B's.
        let mut query = tx.prepare(
            "SELECT r.worktree_id,r.run_id,r.recorded_at,f.errors
            FROM results r JOIN known_states s USING(check_id,fingerprint)
            JOIN checks c ON c.id=s.check_id JOIN failure_texts f ON f.id=r.failure_id
            WHERE s.worktree_id=? AND r.key=? AND c.kind='test' AND c.full_name='linked'
            AND s.outcome='fail' AND s.origin_kind='own' AND r.outcome='fail'
            AND s.observed_at=1 AND r.revision=1 AND r.commit_sha IS s.commit_sha",
        )?;
        let mut rows = query.query([&ids[0], a.key.as_ref().unwrap()])?;
        let row = rows.next()?.expect("shared failure at A's witnessed key");
        assert_eq!(row.get::<_, String>(0)?, ids[owner]);
        assert_eq!(row.get::<_, String>(1)?, current.run.run_id);
        assert_eq!(row.get::<_, i64>(2)?, current.recorded_at);
        let errors = squeal_json::parse(&row.get::<_, String>(3)?).unwrap();
        let check = CheckId {
            kind: Kind::Test,
            project: "app".into(),
            test_path: "x.test.mjs".into(),
            full_name: Some("linked".into()),
        };
        let (line, column) = [(28, 10), (27, 44)][owner];
        assert_eq!(
            squeal_states::test_file_frame(&check, errors.as_array().unwrap()),
            Some(object! {"path"=>"x.test.mjs", "line"=>line, "column"=>column})
        );
        assert!(rows.next()?.is_none());
        Ok(a)
    })
    .unwrap()
}

fn first_stop(pair: &Pair<'_>, session: &str) -> String {
    let key = pair.key(0, session, "main");
    let marker = registration::mark(pair, &key);
    let stop = inputs::event(session, "Stop", pair.roots[0].name());
    let out = pair
        .native(0, Codex, "stop", stop.clone(), Capture)
        .finish();
    assert_eq!((out.code, out.err), (0, String::new()));
    let pin = writer::snapshot(pair.scratch, StoreKind::Main, |tx| key.resolve(tx))
        .unwrap()
        .unwrap();
    let payment = paid(pair, &pin, 1);
    assert!(payment.idle.is_none() && payment.delivered.is_none());
    check(pair, "stop", stop, "");
    let ended = paid(pair, &pin, 1);
    assert!(ended.idle.is_some() && ended.delivered.is_none());
    marker.close().unwrap();
    out.out.unwrap()
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn linked_replacement() {
    fixture::with_clone(|pair| {
        for r in &pair.roots {
            let path = r.path.join("x.test.mjs");
            let test = fs::read_to_string(&path).unwrap();
            let throw = "  if (value === 'broken') throw Error('fixed diagnostic');";
            assert!(test.contains(throw));
            fs::write(path, test.replace(throw, CALLS)).unwrap();
        }
        let d = empty_start(pair);
        fs::write(pair.roots[0].path.join("helper.mjs"), BROKEN).unwrap();
        pair.produced(&d, 0, 1, 1);
        pair.shutdown(d);
        pair.roots[0].edit("good", "unobserved");
        let original = evidence(pair, 0);
        let origin = recorded_here(pair, 1);
        let before = first_stop(pair, "before");

        // Unlike 248's passing peer, this peer must write the same key.
        let [a, b] = &mut pair.roots;
        b.version.clone_from(&a.version);
        b.node.clone_from(&a.node);
        fs::write(b.path.join(".node-version"), &b.version).unwrap();
        let server = producer::Server::ensure([a, b], pair.scratch);
        b.register(&server, false);
        let b = &pair.roots[1];
        let wait = |rev: i64, failures: i64, own: bool| {
            let status = b.until(&server, |v| {
                v["observation"]["revision"] == rev
                    && v["files"][0]["current"].as_bool() == Some(true)
                    // The peer's run is the one that keeps the failure.
                    && v["files"][0]["looksAgain"].as_bool().is_none()
            });
            let known = &status["files"][0]["known"];
            assert_eq!(known["fail"], failures);
            assert_eq!(known["pass"], 2 - failures);
            assert_eq!(known["revision"], rev);
            let run = known["runId"].as_str().unwrap();
            assert_eq!(run.starts_with(&format!("{}-", b.reg)), own);
        };
        // The other worktree's pass stands here, though that one has moved on
        // (032-657). Its failure at the next key is run here (001-170).
        wait(0, 0, false);
        assert_eq!(evidence(pair, 0), original);
        let peer_before = first_stop(pair, "peer-before");
        fs::write(b.path.join("helper.mjs"), BROKEN).unwrap();
        wait(1, 1, true);
        assert_eq!(evidence(pair, 1), original);
        let peer_after = first_stop(pair, "peer-after");
        producer::invoke(&b.path, "shutdown", &[&server.id], "", 0);
        assert_eq!(children::reap(server.pid).exit_status(), Some(0));
        children::no_children();
        assert_eq!(evidence(pair, 1), original);
        let after = first_stop(pair, "after");
        assert_eq!(pair.launcher.launches().len(), 1);
        assert_eq!(peer_after, after);
        assert_eq!(peer_before, before);
        assert_eq!(after, header("", "helper.mjs:1:40", UNKNOWN));
        assert_eq!(
            before,
            header("", "helper.mjs:1:40, called from x.test.mjs:28:10", &origin)
        );
    });
}
