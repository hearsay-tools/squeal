// Branch-only independent review probe: a named wait arrives after the whole
// publication, before the cut ends. Compare raw B-current times on both sides.
use super::*;
use super::busy::{self, busy, now};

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
#[ignore = "branch-only review probe, GitHub only"]
fn named_wait_during_late_cut() {
    let side = std::env::var("SIDE").unwrap_or_else(|_| "unknown".into());
    let t = Scratch::new("review-manual");
    let mut reg = t.reg();
    let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
    let prefix = squeal_json::Value::from(squeal_wire::MARKER);
    reg.cli = t.0.join("wrap.mjs");
    fs::write(&reg.cli, format!(r#"
const bundle={bundle}, prefix={prefix};
import {{existsSync}} from 'node:fs';
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk,...rest) => {{
 const line = String(chunk);
 if (line.startsWith(prefix) && JSON.parse(line.slice(prefix.length)).r?.completedFiles) {{
  const timer=setInterval(()=>{{if(existsSync('../held-end'))return;clearInterval(timer);write(chunk);}},5);
  return true;
 }}
 return write(chunk,...rest);
}};
await import(bundle);
"#)).unwrap();
    reg.whole_listing = 2;
    reg.long_listing = 0;
    let mut e = busy(&t, reg);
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
    assert_eq!(files.len(), 3);
    e.request_backlog(&files).unwrap();
    wait(&mut e, 10, |_| t.0.join("entered").exists());
    let before = e.control().revision;
    t.write("notes.txt", "list beside the original run");
    wait(&mut e, 10, |e| e.control().ready && e.control().revision > before);
    assert!(e.control().executing);
    fs::write(t.0.join("held-end"), "").unwrap();
    fs::write(t.0.join("edit-gate"), "").unwrap();
    let before = e.control().revision;
    t.write("leaf.mjs", "export default 2;");
    wait(&mut e, 10, |e| e.control().ready && e.control().revision > before);
    assert!(e.control().executing && !e.partial_inventory());
    assert!(!current(&e, "other.test.mjs"));
    let b = files.iter().find(|f| f.path == "other.test.mjs").unwrap();
    e.request(std::slice::from_ref(b), now()+30000).unwrap();
    let started = Instant::now();
    fs::remove_file(t.0.join("held-end")).unwrap();
    let mut b_ms = None;
    let mut a_ms = None;
    let mut partial = false;
    while started.elapsed() < Duration::from_secs(4) {
        tick(&mut e);
        let elapsed = started.elapsed().as_millis();
        if current(&e, "other.test.mjs") && b_ms.is_none() { b_ms = Some(elapsed); }
        if t.0.join("edit-entered").exists() && a_ms.is_none() { a_ms = Some(elapsed); }
        partial |= e.partial_inventory();
        std::thread::sleep(Duration::from_millis(4));
    }
    let b_before_release = current(&e, "other.test.mjs");
    println!("REVIEW_MANUAL side={side} b_before_release={b_before_release} b_ms={b_ms:?} a_ms={a_ms:?} partial={partial} elapsed_ms={}",started.elapsed().as_millis());
    fs::remove_file(t.0.join("edit-gate")).unwrap();
    fs::remove_file(t.0.join("gate")).unwrap();
    wait(&mut e, 12, |e| e.control().ready && !e.control().running && !e.partial_inventory());
    println!("REVIEW_MANUAL_END side={side} b_current={} a_current={} elapsed_ms={}",current(&e,"other.test.mjs"),current(&e,"leaf.test.mjs"),started.elapsed().as_millis());
    e.shutdown().unwrap();
}
