//! 032-917: the end of a turn asks a busy engine and then reads the store. An
//! edit that is recorded in between makes the store the newer one of the two.
//! 032-918: a result can also arrive between that read and the end's write.
use super::*;
use crate::hook_read::{BEFORE_END, BEFORE_STORE};
use std::rc::Rc;

/// Without a recorded end, no later failure of this turn wakes the agent.
#[test]
#[ignore = "requires paired Node executables"]
fn an_end_reads_again_when_an_edit_is_recorded_during_it() {
    let l = Rc::new(Live::new());
    let s = l.session("pi", Harness::Pi);
    l.edit("import test from 'node:test';test('slow',()=>new Promise(r=>setTimeout(r,1500)));");
    wait(|| l.handle.last().is_ok_and(|o| o.running));
    let live = l.clone();
    BEFORE_STORE.set(Some(Box::new(move || {
        let before = live.handle.last().unwrap().revision;
        live.edit(RED);
        wait(|| live.handle.last().is_ok_and(|o| o.revision > before));
        live.settled(); // Nothing else moves during the next read.
    })));
    let idle = s.end(false);
    assert!(BEFORE_STORE.take().is_none(), "no read met it");
    assert!(idle.owed.contains_key(&FILE.into()) || idle.new_test_files);
    s.wake(s.wait());
}

/// Fails once the test makes `go` in its temporary directory.
const GATED: &str = r#"import test from 'node:test';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {setTimeout} from 'node:timers/promises';
test('first error',async()=>{
 const end=Date.now()+15000;
 while(!existsSync(tmpdir()+'/go')&&Date.now()<end)await setTimeout(10);
 throw Error('broken');
});"#;

#[test]
#[ignore = "requires paired Node executables"]
fn an_end_reads_again_when_a_result_arrives_before_its_write() {
    let l = Rc::new(Live::new());
    let s = l.session("pi", Harness::Pi);
    l.edit(GATED);
    wait(|| l.handle.last().is_ok_and(|o| o.running && !o.pending));
    let live = l.clone();
    BEFORE_END.set(Some(Box::new(move || {
        let before = live.handle.last().unwrap().revision;
        fs::write(live.handle.temp().join("go"), "").unwrap();
        live.settled();
        assert_eq!(live.handle.last().unwrap().revision, before);
    })));
    let idle = s.end(false);
    assert!(BEFORE_END.take().is_none(), "no end was written");
    assert!(idle.owed.contains_key(&FILE.into()));
    s.wake(s.wait());
}
