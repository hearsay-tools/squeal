use super::*;
use crate::layout::home;
use squeal_daemon::consumers::{self, Idle};
use squeal_engine::outcomes::Outcome::{self, Fail, Pass};
use std::fs;

// The diagnostic and test declaration positions belong to live/fixture.rs.
const FAILURE: &str = "SQUEAL · 1 check changed (1 test) at revision 1
Revision 1 (changed helper.mjs). No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.

FAIL  [app] x.test.mjs > linked
      PASS -> FAIL, seen by Squeal's run at revision 1
      fixed diagnostic
      at x.test.mjs:26:33
      its imports include files changed here since this session started: helper.mjs

Full output: squeal why '[app] x.test.mjs > linked'";
const RECOVERY: &str = "SQUEAL · 1 check changed (1 test) at revision 2
Revision 2 (changed helper.mjs).

PASS  [app] x.test.mjs > linked
      FAIL -> PASS
      at x.test.mjs:9:1";

struct State {
    seen: i64,
    delivered: Option<i64>,
    idle: Option<Idle>,
    mark: Option<Value>,
}
fn state(pair: &Pair<'_>, pin: &Pin, revision: i64, told: Outcome) -> State {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let c = consumers::candidates(tx, &pin.key().identity().worktree_id)?;
        assert_eq!(c.len(), 1);
        assert!(c[0].pin == *pin);
        let id = tx.query_row(
            "SELECT id FROM checks WHERE project='app'
             AND test_path='x.test.mjs' AND full_name='linked'",
            [],
            |r| r.get(0),
        )?;
        let view = pin.view(tx)?;
        assert_eq!(view.told(id).unwrap().outcome, told);
        assert_eq!(
            pin.read(tx, Slot::Revision)?.stored().unwrap(),
            &Value::from(revision)
        );
        Ok(State {
            seen: c[0].last_seen_at,
            delivered: c[0].last_delivered_at,
            idle: pin.turn(tx)?.idle,
            mark: view.mark().cloned(),
        })
    })
    .unwrap()
}

fn held(r: &Value, index: usize, g: &str, answer: Value, accepted: bool) {
    let report = &r[index][2];
    assert_eq!(
        r[index],
        array!["answer", g, report.clone(), answer, "cleared"]
    );
    vote(r, index + 1, report, accepted);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn linked_writer_block_then_recovery_in_one_batch_entry() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let pin = startup(pair, &d);
        let g = pin.generation().0.as_str();
        let baseline = state(pair, &pin, 0, Pass);
        assert!(baseline.idle.is_none() && baseline.delivered.is_none());
        pair.roots[0].edit("broken", "before-tool");
        pair.produced(&d, 0, 1, 1);
        let a = play(pair, &d, "tool", &["prepare"; 3]);
        kept(&a, g);
        let reason = format!(
            "{}\n\nSqueal policy interrupt.onRegression denied this write call, so the edit was not applied. The same call can be re-issued; this regression does not deny again.",
            FAILURE
        );
        assert_eq!(
            a["calls"],
            array![VOID, object! {"block"=>true,"reason"=>&reason}, VOID, VOID]
        );
        assert_eq!(a["attempts"], array![]);
        let r = &a["replies"];
        held(r, 2, g, array!["reason", reason], true);
        assert_eq!(r.as_array().unwrap().len(), 6);
        for (i, kind) in [(4, "reason"), (5, "text")] {
            assert_eq!(r[i], cleared(g, array![kind, Value::Null]));
        }
        let blocked = state(pair, &pin, 1, Fail);
        assert!(blocked.delivered.unwrap() > baseline.seen);
        assert!(blocked.seen >= blocked.delivered.unwrap() && blocked.idle.is_none());
        pair.roots[0].edit("good", "fixed");
        pair.produced(&d, 0, 2, 0);
        let b = play(pair, &d, "batch", &["prepare"; 3]);
        kept(&b, g);
        let entry = object! {"type"=>"custom_message","customType"=>"squeal","content"=>RECOVERY,"display"=>true};
        assert_eq!(
            b["calls"],
            array![
                VOID,
                object! {"entries"=>array![entry]},
                VOID,
                run(VOID.into())
            ]
        );
        assert_eq!(b["attempts"], array![]);
        held(&b["replies"], 2, g, array!["text", RECOVERY], true);
        quiet_tail(&b["replies"], 4, g);
        let fixed = state(pair, &pin, 2, Pass);
        assert!(fixed.delivered.unwrap() > blocked.seen && fixed.idle.is_none());
        pair.shutdown(d);
    });
}

// Hold the import until Pi has an actual wait token, not just a resolved
// agent_settled promise. Both markers live in the private fixture home.
fn pending(pair: &Pair<'_>, d: &Live) -> Value {
    let r = &pair.roots[0];
    let gate = home(r);
    fs::write(
        r.path.join("helper.mjs"),
        r#"
import { existsSync, writeFileSync } from 'node:fs';
import { setTimeout } from 'node:timers/promises';
const dir = process.env.HOME;
writeFileSync(dir+'/entered','waiting');
const end = Date.now()+15000;
while(!existsSync(dir+'/release')) {
  if(Date.now()>end) throw Error('producer gate timeout');
  await setTimeout(10);
}
export default 'broken';
"#,
    )
    .unwrap();
    let v = r.until(&d.server, |v| {
        v["observation"]["revision"] == 1
            && v["files"][0]["phase"] == "running"
            && gate.join("entered").exists()
    });
    assert!(v["files"][0]["key"].as_str().is_some());
    v["files"][0]["key"].clone()
}

fn wake(a: &Value, g: &str, accept: bool) {
    kept(a, g);
    let follow = array![
        message(FAILURE),
        object! {"triggerTurn"=>true,"deliverAs"=>"followUp"}
    ];
    assert_eq!(a["calls"], array![VOID, VOID]);
    assert_eq!(a["attempts"], array![follow.clone()]);
    let delivered = if accept { array![follow] } else { array![] };
    assert_eq!(a["accepted"], array![delivered]);
    let replies = &a["replies"];
    assert_eq!(
        replies[2],
        array!["answer", g, Value::Null, array!["silent"]]
    );
    let at = replies.as_array().unwrap().len() - 2;
    if accept {
        assert_eq!(
            at, 3,
            "reloaded wait has an untold failure at its saved key"
        );
    } else {
        assert!(at > 3, "the producer must be waiting at the initial poll");
    }
    for i in 3..at {
        let token = &replies[i][1];
        assert_eq!(replies[i], array!["pending", token.clone(), 250]);
        assert!(token.as_str().unwrap().starts_with('w'));
        assert_ne!(token, &replies[i - 1][1]);
    }
    held(replies, at, g, array!["text", FAILURE], accept);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn idle_cancellation_and_refused_follow_up_leave_the_news_unpaid() {
    if std::env::var_os("SQUEAL_REAL_HOSTS").is_some() {
        for mode in ["stale", "fresh", "async"] {
            installed::rpc(mode);
        }
    }
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let pin = startup(pair, &d);
        let g = pin.generation().0.as_str();
        let a = play(pair, &d, "cancel", &["prepare"; 2]);
        kept(&a, g);
        assert_eq!(a["calls"], array![VOID, VOID, VOID, VOID]);
        assert_eq!(a["attempts"], array![]);
        let r = &a["replies"];
        assert_eq!(r.as_array().unwrap().len(), 5);
        assert_eq!(r[2], cleared(g, array!["report", Value::Null]));
        let wait = &r[3][1];
        assert_eq!(r[3], array!["pending", wait.clone(), 250]);
        assert_eq!(r[4], array!["cancelled", wait.clone()]);
        let cancelled = state(pair, &pin, 0, Pass);
        assert!(cancelled.idle.unwrap().files.is_empty());
        assert!(cancelled.delivered.is_none());

        let key = pending(pair, &d);
        let b = play(pair, &d, "rejectWake", &["prepare"; 2]);
        wake(&b, g, false);
        pair.produced(&d, 0, 1, 1);
        let refused = state(pair, &pin, 0, Pass);
        assert_eq!(refused.mark, cancelled.mark);
        assert_eq!(refused.seen, cancelled.seen);
        assert!(refused.delivered.is_none());
        let idle = refused.idle.unwrap();
        assert_eq!(idle.revision, Some(1));
        assert_eq!(idle.files, ["app\0x.test.mjs"]);
        assert_eq!(
            idle.keys.unwrap(),
            [("app\0x.test.mjs".into(), Some(key.as_str().unwrap().into()))]
        );
        assert_eq!(idle.handoff_at, None);

        let c = play(pair, &d, "wake", &["prepare"; 2]);
        wake(&c, g, true);
        let awake = state(pair, &pin, 1, Fail);
        assert_eq!(awake.delivered, Some(awake.seen));
        assert!(awake.seen > refused.seen && awake.idle.is_none());
        assert_eq!(awake.mark, refused.mark);
        let after = play(pair, &d, "batch", &["prepare"; 3]);
        kept(&after, g);
        assert_eq!(after["calls"], array![VOID, VOID, VOID, run(VOID.into())]);
        assert_eq!(after["attempts"], array![]);
        let replies = &after["replies"];
        assert_eq!(replies[2], replies[3]);
        quiet_tail(replies, 3, g);
        assert_eq!(state(pair, &pin, 1, Fail).delivered, awake.delivered);
        pair.shutdown(d);
    });
}
#[path = "installed.rs"]
mod installed;
