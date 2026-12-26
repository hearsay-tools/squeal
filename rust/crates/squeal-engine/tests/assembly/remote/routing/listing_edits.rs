//! 032-959 on a lane: `assembly/listing_edits.rs` has the reasons.
use super::*;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

const FILES: usize = 14;

fn test(n: usize) -> String {
    format!("w{n:02}.test.mjs")
}

/// A lane that lists everything and has answered all walks but one.
fn listing(name: &str, over: usize) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new(&format!("{name}{over}"));
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    let mut graph = squeal_json::Object::new();
    for n in 0..FILES {
        let source = format!("w{n:02}.mjs");
        t.write(&source, "export default 1;");
        let text = format!("import test from 'node:test';import './{source}';test('x',()=>{{}});");
        t.write(&test(n), &text);
        graph.insert(source, array![test(n)]);
    }
    let files = Value::Array((0..FILES).map(|n| test(n).into()).collect());
    let peer = object! {"files"=>files,"imports"=>true,"trace"=>true,"graph"=>Value::Object(graph)};
    let mut reg = t.reg();
    reg.whole_listing = over;
    fs::write(t.0.join(format!("hold-{}", test(9))), "").unwrap();
    let mut e = configured(&t, lane("box", "not-run"), peer, None, reg);
    e.wake_remote(true).unwrap();
    until(|| {
        pump(&mut e, 0);
        calls(&t).matches("there closure").count() == FILES
    });
    let read = Instant::now() + Duration::from_millis(200);
    until(|| {
        pump(&mut e, 0);
        Instant::now() >= read
    });
    assert!(!e.status().ready);
    (t, e)
}

fn calls(t: &Scratch) -> String {
    fs::read_to_string(t.0.join("calls")).unwrap_or_default()
}

/// Edits of two sources, the first one twice. The lane has no time for an edit
/// while it finds out what the ones before it reach, and no test counts before.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_lane_is_asked_for_the_reach_of_all_edits_when_its_listing_ends() {
    // With a first part for each edit, and without any.
    for over in [3, 99] {
        let (t, mut e) = listing("edits", over);
        let looked = Arc::new(Mutex::new(BTreeSet::new()));
        let seen = looked.clone();
        e.dormant_results(move |files| {
            let files = files.iter().map(|(f, _)| f.path.clone());
            seen.lock().unwrap().extend(files);
            Ok(Default::default())
        });
        fs::write(t.0.join("hold-affected"), "").unwrap();
        let mut own = BTreeSet::new();
        let step = |e: &mut WorktreeEngine, own: &BTreeSet<String>| {
            let ran = pump(e, 0);
            let s = e.status();
            assert!(!s.ready, "{over}");
            let mut current = s.files.iter().filter(|f| f.current);
            assert!(current.all(|f| own.contains(&f.file.path)), "{s:?}");
            assert!(looked.lock().unwrap().is_subset(own), "{over}");
            ran.map(|r| r.files.into_iter().map(|f| f.file.path).collect::<Vec<_>>())
        };
        // An open walk holds the lane until it is answered. So let it go once
        // the engine has seen the edit, and hold another one from then on.
        let hold = |n: usize| t.0.join(format!("hold-{}", test(n)));
        let mut held = 9;
        for (edit, n) in [5, 6, 5].into_iter().enumerate() {
            let revision = e.status().revision;
            let next = if over == 3 { 9 } else { n };
            if next != held {
                fs::write(hold(next), "").unwrap();
            }
            if over == 3 {
                own.insert(test(n));
            }
            let asked = calls(&t).matches("there invalidate").count();
            let text = format!("export default 'e{edit}';");
            t.write(&format!("w{n:02}.mjs"), &text);
            e.reconcile();
            until(|| {
                assert!(step(&mut e, &own).is_none());
                e.status().revision > revision
            });
            fs::remove_file(hold(held)).unwrap();
            let mut ran = None;
            until(|| {
                ran = step(&mut e, &own).or(ran.take());
                calls(&t).matches("there invalidate").count() > asked
            });
            held = next;
            fs::write(hold(held), "").unwrap();
            until(|| {
                ran = step(&mut e, &own).or(ran.take());
                over == 99 || ran.is_some()
            });
            assert_eq!(ran, (over == 3).then(|| vec![test(n)]), "{edit}");
            // The rest goes on meanwhile.
            let some = Instant::now() + Duration::from_millis(200);
            until(|| {
                step(&mut e, &own);
                Instant::now() >= some
            });
        }
        assert!(!calls(&t).contains("held affected"), "{over}");
        fs::remove_file(hold(held)).unwrap();
        until(|| {
            step(&mut e, &own);
            calls(&t).contains("held affected")
        });
        let some = Instant::now() + Duration::from_millis(200);
        until(|| {
            step(&mut e, &own);
            Instant::now() >= some
        });
        fs::remove_file(t.0.join("hold-affected")).unwrap();
        until(|| {
            pump(&mut e, 0);
            let s = e.status();
            s.ready && !s.running && s.files.len() == FILES && s.files.iter().all(|f| f.current)
        });
        assert_eq!(calls(&t).matches("held affected").count(), 1, "{over}");
        e.shutdown().unwrap();
    }
}
