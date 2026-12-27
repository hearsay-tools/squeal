//! No run in a container takes coverage (027 D4.4), whatever the policy says.
use super::kept::js;
use super::*;
use crate::discovery::busy::now;
use crate::lanes::{FAIL, PASS};
use squeal_wire::Event;

const TEST: &str = "import test from 'node:test';test('works',async()=>{const at='./'+['late','mjs'].join('.');if((await import(at)).default!==1)throw Error('wrong');});";

/// What the runs until everything is known said, and how many had coverage.
fn settle(e: &mut WorktreeEngine) -> (Vec<(Decision, Option<Outcome>)>, usize) {
    let (mut said, mut taken) = (vec![], 0);
    e.reconcile();
    until_in(30, || {
        let grant = |ask: squeal_scheduler::Ask| Some(squeal_scheduler::Grant::local(ask.want));
        let (now, at) = (now(), 1000 + now() as i64);
        let event = |event| taken += usize::from(matches!(event, Event::Coverage(_)));
        e.step_with(now, at, grant, event).unwrap();
        if let Some((token, write)) = e.pending() {
            if let Write::Results(r) = write {
                let file = |f: &squeal_engine::outcomes::FileOutcome| {
                    (f.decision, f.states.first().map(|s| s.outcome))
                };
                said.extend(r.files.iter().map(file));
            }
            e.ack(token).unwrap();
        }
        let c = e.control();
        c.ready && !c.running && !c.pending && e.status().files.iter().all(|f| f.current)
    });
    (said, taken)
}

/// Its key is that of a project without coverage. What the test loads only
/// while it runs is found without coverage too: an edit of it runs the test.
#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn a_run_takes_none_and_still_tells_what_it_loaded() {
    let t = Scratch::new("no-coverage");
    t.write("late.mjs", "export default 1;");
    t.write("a.test.mjs", TEST);
    let mut e = js(&t);
    let policy = t.0.join("repo/squeal.config.json");
    let off = fs::read_to_string(&policy).unwrap();
    let on = off.replace(r#""enabled":false"#, r#""enabled":true"#);
    assert_ne!(on, off);
    t.write("squeal.config.json", &on);
    let (said, taken) = settle(&mut e);
    assert_eq!((said.last(), taken), (Some(&PASS), 0), "{said:?}");
    let key = e.status().files[0].key.clone();
    t.write("late.mjs", "export default 2;");
    let (said, taken) = settle(&mut e);
    assert_eq!((said.last(), taken), (Some(&FAIL), 0), "{said:?}");
    assert_ne!(e.status().files[0].key, key);
    t.write("late.mjs", "export default 1;");
    t.write("squeal.config.json", &off);
    settle(&mut e);
    assert_eq!(e.status().files[0].key, key);
    e.shutdown().unwrap();
}
