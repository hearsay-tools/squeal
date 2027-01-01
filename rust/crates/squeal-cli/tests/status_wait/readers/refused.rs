//! 032-1405. Tests that run move keys, and the daemon cannot say for a moment
//! which tests read a source. A wait that names one goes on meanwhile.
use super::super::relay::{CHECKPOINT, Instead};
use super::*;
use squeal_daemon::socket::Refusal;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{sync::Arc, time::Instant};

#[test]
#[ignore = "requires pnpm install"]
fn a_source_wait_outlasts_refused_questions_while_its_tests_run() {
    let r = Repo::new();
    readers(&r, 1, 0);
    let slow = "import {it} from 'vitest';import {x} from './lib.mjs';it('x',async()=>{await new Promise(r=>setTimeout(r,9000));if(x!==1)throw Error('x')},20000);\n";
    fs::write(r.root.join("lib.test.mjs"), slow).unwrap();
    fs::write(r.root.join("lib.mjs"), "export const x = 1; // edited\n").unwrap();
    let refused = Arc::new(AtomicUsize::new(0));
    let (count, began) = (refused.clone(), Instant::now());
    let relay = Relay::replying(&r, move |c, _| {
        let readers = c.tag == CHECKPOINT && !c.plain_checkpoint();
        (readers && began.elapsed() < Duration::from_secs(7)).then(|| {
            count.fetch_add(1, Ordering::Relaxed);
            Instead::Refuse(Refusal::Busy)
        })
    });
    let (child, _) = spawn_via(&r, &relay, &["--wait=60000", "lib.mjs"]);
    let (code, v, stderr) = finish(child);
    relay.drain();
    let why = format!("calls:{}\n{stderr}", relay.timeline());
    assert!(refused.load(Ordering::Relaxed) > 1, "{why}");
    assert_eq!(code, Some(0), "{why}\n{v}");
    assert_all_current(&v, 2);
}
