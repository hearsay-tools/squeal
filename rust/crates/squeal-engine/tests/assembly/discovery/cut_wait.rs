//! 032-1076. A listing ran beside the background run, on a session of its own.
//! Then an edit cuts the run. Its end begins the listing anew, so the listing
//! of the edit waits for it, but not for long.
use super::busy::{self, backlog, busy, file, now, starts};
use super::*;

/// Holds back the end of each run while `../held-end` is there.
const HOLD: &str = r"
import {existsSync} from 'node:fs';
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk, ...rest) => {
    const line = String(chunk);
    if (line.startsWith(prefix) && JSON.parse(line.slice(prefix.length)).r?.completedFiles) {
        const timer = setInterval(() => {
            if (existsSync('../held-end')) return;
            clearInterval(timer);
            write(chunk);
        }, 5);
        return true;
    }
    return write(chunk, ...rest);
};
await import(bundle);
";

/// Three tests, which is a long list here. The edits end the walks of two, so
/// none of them gets a first part.
fn engine(t: &Scratch) -> WorktreeEngine {
    busy(t, wrapped(t))
}

#[path = "cut_wait/late.rs"]
mod late;

fn wrapped(t: &Scratch) -> Registration {
    let mut reg = t.reg();
    let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
    let prefix = squeal_json::Value::from(squeal_wire::MARKER);
    reg.cli = t.0.join("wrap.mjs");
    let wrap = format!("const bundle={bundle}, prefix={prefix};\n{HOLD}");
    fs::write(&reg.cli, wrap).unwrap();
    reg.whole_listing = 2;
    reg
}

/// No test reads this file, so the run goes on beside its listing.
fn listed_beside(t: &Scratch, e: &mut WorktreeEngine) {
    let before = e.control().revision;
    t.write("notes.txt", "no test reads this");
    busy::settle(e, before);
    assert_eq!(starts(t).len(), 2, "a session of its own");
    assert!(e.control().executing);
    fs::write(t.0.join("held-end"), "").unwrap();
}

/// Steps, and counts the lists that were published.
fn lists(e: &mut WorktreeEngine, mut done: impl FnMut(&WorktreeEngine) -> bool) -> usize {
    let mut lists = 0;
    until(|| {
        let at = now();
        let wake = e.step(at, 1_000 + at as i64).unwrap();
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        // Nobody who asks meanwhile waits for more than a moment.
        assert!(!e.control().executing || wake <= at + 250, "{at} {wake}");
        if let Some((token, write)) = e.pending() {
            lists += usize::from(matches!(write, Write::Inventory(_)));
            e.ack(token).unwrap();
        }
        done(e)
    });
    lists
}

fn edit(t: &Scratch, e: &mut WorktreeEngine, path: &str, text: &str) {
    let before = e.control().revision;
    t.write(path, text);
    assert_eq!(lists(e, |e| e.control().revision > before), 0);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_edits_beside_a_cut_run_are_listed_once() {
    let t = Scratch::new("cut-wait");
    let mut e = engine(&t);
    backlog(&t, &mut e);
    listed_beside(&t, &mut e);
    edit(&t, &mut e, "leaf.mjs", "export default 2;");
    // The first look after the edit is over, and the run has not ended.
    let end = now() + 500;
    assert_eq!(lists(&mut e, |_| now() >= end), 0);
    let other = "import {it} from 'vitest'; it('other',()=>{}); // edited";
    edit(&t, &mut e, "other.test.mjs", other);
    fs::remove_file(t.0.join("held-end")).unwrap();
    let both = |e: &WorktreeEngine| {
        ["leaf.test.mjs", "other.test.mjs"]
            .iter()
            .all(|f| file(e, f).current)
    };
    assert_eq!(lists(&mut e, both), 1);
    assert!(t.0.join("gate").exists());
    kept_walks::assert_true(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_cut_run_that_does_not_end_holds_up_the_listing_for_two_seconds() {
    let t = Scratch::new("cut-wait-limit");
    let mut e = engine(&t);
    backlog(&t, &mut e);
    listed_beside(&t, &mut e);
    let saved = now();
    edit(&t, &mut e, "leaf.mjs", "export default 2;");
    let cut = now();
    assert_eq!(lists(&mut e, |e| e.control().ready), 1);
    let listed = now();
    assert!(listed >= saved + 2_000, "{saved} {listed}");
    assert!(listed < cut + 4_000, "{cut} {listed}");
    assert!(e.control().executing);
    fs::remove_file(t.0.join("held-end")).unwrap();
    e.shutdown().unwrap();
}

/// An edit does not cut a run that somebody asked for, so its listing waits
/// for none, and the run goes on.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_beside_a_run_that_was_asked_for_is_listed_at_once() {
    let t = Scratch::new("cut-wait-asked");
    let mut e = engine(&t);
    busy::ready(&mut e);
    let files: Vec<_> = e.status().files.into_iter().map(|f| f.file).collect();
    e.request(&files, now() + 60_000).unwrap();
    until(|| {
        pump(&mut e, now());
        e.active_tier().is_some() && t.0.join("entered").exists()
    });
    let run = e.active_tier().unwrap().id;
    listed_beside(&t, &mut e);
    edit(&t, &mut e, "leaf.mjs", "export default 2;");
    let seen = now();
    assert_eq!(lists(&mut e, |e| e.control().ready), 1);
    assert!(now() < seen + 1_500);
    assert_eq!(e.active_tiers().next().map(|t| t.id), Some(run));
    fs::remove_file(t.0.join("held-end")).unwrap();
    e.shutdown().unwrap();
}

/// The cut run gave its session away and finished no file. The walks of the
/// listing beside it are as true as before, so the edit asks for its own only.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_cut_run_that_finished_nothing_leaves_the_walks_of_the_other_files() {
    let t = Scratch::new("cut-wait-walks");
    let mut reg = t.reg();
    reg.whole_listing = 30;
    let mut e = start_with(&t, reg);
    t.write("m.mjs", "export default 1;");
    let own = "import {it} from 'vitest';import './m.mjs';it('own',()=>{});";
    t.write("b1.test.mjs", own);
    busy::ready(&mut e);
    fs::write(t.0.join("gate"), "").unwrap();
    let files = e.status().files.into_iter().map(|f| f.file);
    let slow: Vec<_> = files.filter(|f| f.path == "a.test.mjs").collect();
    e.request_backlog(&slow).unwrap();
    until(|| {
        pump(&mut e, now());
        t.0.join("entered").exists()
    });
    let host = e.status().hosts[0];
    let before = e.control().revision;
    t.write("notes.txt", "no test reads this");
    busy::settle(&mut e, before);
    assert_ne!(e.status().hosts[0], host, "a session of its own");
    assert!(e.control().executing);
    calls(&t);
    let before = e.control().revision;
    t.write("m.mjs", "export default 2;");
    busy::settle(&mut e, before);
    until(|| {
        pump(&mut e, now());
        file(&e, "b1.test.mjs").current && e.control().ready
    });
    let calls = calls(&t);
    assert!(calls.contains(&"b1.test.mjs".into()), "{calls:?}");
    assert!(calls.iter().all(|c| c == "b1.test.mjs"), "{calls:?}");
    fs::remove_file(t.0.join("gate")).unwrap();
    kept_walks::assert_true(&t, e);
}
