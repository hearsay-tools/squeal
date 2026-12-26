//! 032-917: a Stop asks the engine and then reads the store. An edit that is
//! recorded in between makes the store the newer one of the two. Such a Stop
//! reads again. Before, it ended without its answer.
use super::*;
use crate::hook_read::BEFORE_STORE;

/// Runs until the test makes `go` in its temporary directory.
const GATE: &str = r#"import test from 'node:test';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {setTimeout} from 'node:timers/promises';
test('gate',async()=>{
 const end=Date.now()+15000;
 while(!existsSync(tmpdir()+'/go')){if(Date.now()>end)throw Error('test gate');await setTimeout(10)}
});"#;

/// The answer of a Stop that waits as long as it is told to.
fn answer(c: &Case, mut reply: Reply) -> Answer {
    loop {
        match reply {
            Reply::Pending { wait, .. } => {
                std::thread::sleep(Duration::from_millis(20));
                let mut hook = prepare("main", None);
                hook.action = Action::Poll(wait);
                reply = c.request(hook);
            }
            Reply::Answer { answer, .. } => return answer,
            _ => panic!("{:?}", reply.encode()),
        }
    }
}

fn an_edit_is_recorded_during_a_stop(registered: bool) {
    // With a wait, a first Stop reads what is pending before it registers.
    let config = format!(r#"{REQUIRED},"stop":{{"waitMs":500}}"#);
    let c = Case::new(Harness::Codex, &config, GATE);
    if registered {
        c.open("main");
    }
    let h = c.handle();
    assert_eq!(h.request_groups(&["suite"], end()).unwrap(), 1);
    wait(|| h.last().is_ok_and(|o| o.running && !o.pending));
    let (h, file) = (c.handle(), c.f.settings.root.join("x.test.mjs"));
    BEFORE_STORE.set(Some(Box::new(move || {
        let before = h.last().unwrap().revision;
        fs::write(file, format!("{GATE}//edited")).unwrap();
        wait(|| h.last().is_ok_and(|o| o.revision > before));
    })));
    let reply = c.main(false);
    assert!(BEFORE_STORE.take().is_none(), "no read met it");
    let Answer::Block(text) = answer(&c, reply) else {
        panic!("expected a block")
    };
    let text = text.as_str().unwrap();
    assert!(text.contains("sq run suite --wait"), "{text}");
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
    fs::write(c.handle().temp().join("go"), "").unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_that_is_recorded_during_a_first_stop_does_not_cost_the_answer() {
    an_edit_is_recorded_during_a_stop(false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_that_is_recorded_during_a_registered_stop_does_not_cost_the_answer() {
    an_edit_is_recorded_during_a_stop(true);
}
