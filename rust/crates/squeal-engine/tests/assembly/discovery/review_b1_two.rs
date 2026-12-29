//! Independent, branch-only second-round named-demand comparisons.
use super::busy::{self, busy_with, now};
use super::*;

fn current(e: &WorktreeEngine, name: &str) -> bool {
    e.status().files.iter().any(|f| f.file.path == name && f.current)
}
fn tick(e: &mut WorktreeEngine) {
    pump(e, now());
    assert!(e.status().problem.is_none(), "{:?}", e.status());
}
fn wait(e: &mut WorktreeEngine, seconds: u64, mut done: impl FnMut(&WorktreeEngine) -> bool) {
    let end = Instant::now() + Duration::from_secs(seconds);
    while !done(e) {
        tick(e);
        assert!(Instant::now() < end, "{:?}", e.status());
        std::thread::sleep(Duration::from_millis(4));
    }
}

#[test]
#[ignore = "branch-only real Vitest probe, GitHub only"]
fn requests_beside_one_delayed_cut() {
    let side = std::env::var("SIDE").unwrap_or_else(|_| "unknown".into());
    let mode = std::env::var("CASE").unwrap_or_else(|_| "after".into());
    for round in 0..10 {
        one(&side, &mode, round);
    }
}

fn one(side: &str, mode: &str, round: usize) {
    let t = Scratch::new(&format!("review-two-{mode}-{round}"));
    let mut reg = t.reg();
    let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
    let prefix = squeal_json::Value::from(squeal_wire::MARKER);
    reg.cli = t.0.join("wrap.mjs");
    fs::write(&reg.cli, format!(r#"
const bundle={bundle}, prefix={prefix};
import {{existsSync,writeFileSync}} from 'node:fs';
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk,...rest) => {{
 const line = String(chunk);
 if (line.startsWith(prefix) && JSON.parse(line.slice(prefix.length)).r?.completedFiles && existsSync('../held-end')) {{
  writeFileSync('../held-frame','');
  const timer=setInterval(()=>{{if(existsSync('../held-end'))return;clearInterval(timer);write(chunk);}},5);
  return true;
 }}
 return write(chunk,...rest);
}};
await import(bundle);
"#)).unwrap();
    reg.whole_listing = 2;
    reg.long_listing = 0;
    let config = if matches!(mode,"before"|"answered") {
        r#"{"runner":{"backlogTierSize":2},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#
    } else if mode == "group" {
        r#"{"runner":{"backlogTierSize":4},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"checks":[{"name":"suite","runner":"vitest","tests":["**/other.test.mjs"],"at":"manual"}]}"#
    } else {
        r#"{"runner":{"backlogTierSize":4},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#
    };
    let mut e = busy_with(&t, reg, config);
    e.hold_until(Some(u64::MAX));
    let answered = mode=="answered";
    e.clone_times(move |files| Ok(files.iter().map(|f| (f.clone(), if answered && matches!(f.path.as_str(),"other.test.mjs"|"extra.test.mjs") {0} else if f.path=="other.test.mjs" {9} else if f.path=="extra.test.mjs" {3} else {1})).collect()));
    t.write("extra.test.mjs", "import {it} from 'vitest';it('extra',()=>{});");
    t.write("leaf.test.mjs", r#"
import {it,expect} from 'vitest';
import {existsSync,writeFileSync} from 'node:fs';
import n from './leaf.mjs';
it('leaf',{timeout:20000},async()=>{
 if(n===2){writeFileSync('../edit-entered','');while(existsSync('../edit-gate'))await new Promise(r=>setTimeout(r,10));}
 expect(n).toBe(1);
});
"#);
    busy::ready(&mut e);
    let files: Vec<_> = e.status().files.into_iter().map(|f| f.file).collect();
    assert_eq!(files.len(), 4);
    let b = files.iter().find(|f| f.path == "other.test.mjs").unwrap().clone();
    let c = files.iter().find(|f| f.path == "extra.test.mjs").unwrap().clone();
    if mode == "answered" {
        e.request_again(std::slice::from_ref(&b), false).unwrap();
        
    }
    e.hold_until(None);
    wait(&mut e, 10, |_| t.0.join("entered").exists());
    if mode == "answered" { wait(&mut e,10,|e|current(e,"other.test.mjs")); }
    let old = e.active_tier().unwrap().id;
    let before = e.control().revision;
    t.write("notes.txt", "list beside the original run");
    wait(&mut e, 10, |e| e.control().ready && e.control().revision > before);
    assert!(e.control().executing && e.active_tiers().any(|r| r.id == old));
    fs::write(t.0.join("held-end"), "").unwrap();
    fs::write(t.0.join("edit-gate"), "").unwrap();
    if matches!(mode, "again_before"|"timeout") {
        if mode == "timeout" { e.request(std::slice::from_ref(&b), now()+1).unwrap(); } else { e.request_again(std::slice::from_ref(&b), false).unwrap(); }
    }
    if mode == "background_join_before" {
        e.request_backlog(std::slice::from_ref(&b)).unwrap();
    }
    if mode == "before" {
        e.request(std::slice::from_ref(&b), now() + 30000).unwrap();
        let file = e.status().files.into_iter().find(|f| f.file.path == b.path).unwrap();
        assert_eq!(file.phase, Some(squeal_scheduler::Phase::Queued));
    }
    let before = e.control().revision;
    let edit_at = Instant::now();
    t.write("leaf.mjs", "export default 2;");
    while edit_at.elapsed() < Duration::from_millis(2100) {
        tick(&mut e);
        assert!(e.active_tiers().any(|r| r.id == old), "the exact cut flight ended before two seconds");
        assert!(e.control().executing, "no active cut flight at two seconds");
        std::thread::sleep(Duration::from_millis(4));
    }
    assert!(t.0.join("held-frame").exists(), "no completion frame was held");
    wait(&mut e, 10, |e| e.control().ready && e.control().revision > before);
    assert!(edit_at.elapsed() >= Duration::from_millis(2000));
    assert!(e.control().executing && !e.partial_inventory());
    if mode != "answered" { assert!(!current(&e, "other.test.mjs")); }
    match mode {
        "after" => e.request(std::slice::from_ref(&b), now()+30000).unwrap(),
        "forced" => e.request_live_forced(std::slice::from_ref(&b)).unwrap(),
        "all" => e.request_live_forced(&files).unwrap(),
        "sessions" => { e.request(std::slice::from_ref(&b), now()+30000).unwrap(); e.request(std::slice::from_ref(&b), now()+30000).unwrap(); },
        "edited" => { let a=files.iter().find(|f| f.path=="leaf.test.mjs").unwrap(); e.request(std::slice::from_ref(a),now()+30000).unwrap(); },
        "second" => { e.request(std::slice::from_ref(&b),now()+30000).unwrap(); let rev=e.control().revision; t.write("leaf.mjs","export default 2; // second"); wait(&mut e,10,|e|e.control().ready&&e.control().revision>rev); },
        "two" => {e.request(std::slice::from_ref(&b), now()+30000).unwrap(); e.request(std::slice::from_ref(&c), now()+30000).unwrap();},
        "background_join" => e.request_backlog(std::slice::from_ref(&b)).unwrap(),
        "answered" => e.request(std::slice::from_ref(&b), now()+30000).unwrap(),
        "again" => e.request_again(std::slice::from_ref(&b),false).unwrap(),
        "group" => { assert!(e.request_groups(&["suite".into()]).unwrap() > 0); },
        "awaited" => { let f=e.status().files.into_iter().find(|f|f.file.path==b.path).unwrap(); e.await_files(&[(f.file,f.key)]); },
        "before"|"background"|"again_before"|"background_join_before"|"timeout" => (),
        _ => panic!("unknown case {mode}"),
    }
    let released_at = Instant::now();
    fs::remove_file(t.0.join("held-end")).unwrap();
    let mut b_ms = None;
    let mut c_ms = None;
    let mut a_ms = None;
    let mut partial = false;
    while released_at.elapsed() < Duration::from_millis(1000) {
        tick(&mut e);
        let elapsed = released_at.elapsed().as_millis();
        if current(&e, "other.test.mjs") && b_ms.is_none() { b_ms = Some(elapsed); }
        if current(&e, "extra.test.mjs") && c_ms.is_none() { c_ms = Some(elapsed); }
        if t.0.join("edit-entered").exists() && a_ms.is_none() { a_ms = Some(elapsed); }
        partial |= e.partial_inventory();
        std::thread::sleep(Duration::from_millis(4));
    }
    let b_at_gate_end = current(&e, "other.test.mjs");
    println!("REVIEW_B1 side={side} case={mode} round={round} exact_cut_ms={} b_at_gate_end={b_at_gate_end} b_ms={b_ms:?} c_ms={c_ms:?} a_ms={a_ms:?} partial={partial} held_ms={}", edit_at.elapsed().as_millis()-released_at.elapsed().as_millis(), released_at.elapsed().as_millis());
    fs::remove_file(t.0.join("edit-gate")).unwrap();
    fs::remove_file(t.0.join("gate")).unwrap();
    e.commit_moment();
    wait(&mut e, 20, |e| e.control().ready && !e.control().running && !e.partial_inventory() && e.status().files.iter().all(|f|f.current));
    let a = e.status().files.into_iter().find(|f|f.file.path=="leaf.test.mjs").unwrap();
    assert_eq!(a.known.unwrap().states[0].outcome, Outcome::Fail);
    println!("REVIEW_B1_END side={side} case={mode} round={round} all_current=true elapsed_ms={}", released_at.elapsed().as_millis());
    e.shutdown().unwrap();
}
