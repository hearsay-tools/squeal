//! Independent temporal fence probe. The clock stands still as in assembly's existing tests.
use super::*;
use super::lanes::{file, hold, release, ran, Watched};
use super::contract::children;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn review1034_edit_between_common_look_and_next_save() {
    let t = Scratch::new("review1034-between");
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    t.write("squeal.config.json", r#"{"vitest":{"exclude":["**/*"]},"nodeTest":[{"name":"p","include":["*.test.mjs"]}],"runner":{"tierSize":4},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
    for n in names { file(&t, &format!("{n}.test.mjs")); }
    hold(&t, &names);
    let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut w = Watched::new(e);
    w.until("four begin", |_| ran(&t).len() == 4);
    let four = ran(&t);
    for n in &four[..3] { release(&t, n); }
    let hosts=w.e.status().hosts;
    until(|| children(&hosts) == 1);
    std::thread::sleep(Duration::from_millis(100));
    let clock=super::discovery::busy::now();
    let mut first=String::new();
    until(|| {
        w.e.step(clock, 1000 + clock as i64).unwrap();
        match w.e.pending() {
            Some((_, Write::Results(r))) => {first=r.files[0].file.path.clone();true},
            Some((token,_)) => {w.e.ack(token).unwrap();false},
            None => false,
        }
    });
    let changed=four[..3].iter().find(|n| format!("{n}.test.mjs") != first).unwrap();
    let path=format!("{changed}.test.mjs");
    let token=w.e.pending().unwrap().0;
    w.e.ack(token).unwrap();
    // This write is AFTER the common look and BEFORE the other small save.
    t.write(&format!("{changed}.mjs"), "export default 2;");
    let mut wrong=false;
    until(|| {
        if let Some(b)=pump(&mut w.e, clock) {
            for f in &b.files {
                if f.file.path==path {
                    wrong=f.decision==Decision::Accepted && f.states.iter().any(|s|s.outcome==Outcome::Pass);
                    eprintln!("REVIEW1034 version={} changed={} decision={:?} states={:?} wrong={}",std::env::var("REVIEW_VERSION").unwrap_or_default(),path,f.decision,f.states,wrong);
                    return true;
                }
            }
        }
        false
    });
    w.e.shutdown().unwrap();
    assert!(!wrong,"old PASS accepted after its imported source changed between common look and save");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn review1034_new_name_between_common_look_and_next_save() {
    let t = Scratch::new("review1034-new-name");
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    t.write("squeal.config.json", r#"{"vitest":{"exclude":["**/*"]},"nodeTest":[{"name":"p","include":["*.test.mjs"]}],"runner":{"tierSize":4},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
    for n in names {
        file(&t, &format!("{n}.test.mjs"));
        fs::create_dir_all(t.0.join(format!("repo/box/{n}"))).unwrap();
        t.write(&format!("box/{n}/keep"), "keep");
        let at=t.0.join(format!("repo/{n}.test.mjs"));
        let source=fs::read_to_string(&at).unwrap().replace("if(n!==1)", &format!("if(n!==1||fs.readdirSync('box/{n}').includes('new'))"));
        fs::write(at,source).unwrap();
    }
    hold(&t, &names);
    let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut w = Watched::new(e);
    w.until("four begin", |_| ran(&t).len() == 4);
    let four = ran(&t);
    for n in &four[..3] { release(&t, n); }
    let hosts=w.e.status().hosts;
    until(|| children(&hosts) == 1);
    std::thread::sleep(Duration::from_millis(100));
    let clock=super::discovery::busy::now();
    let mut first=String::new();
    until(|| {
        w.e.step(clock, 1000 + clock as i64).unwrap();
        match w.e.pending() {
            Some((_, Write::Results(r))) => {first=r.files[0].file.path.clone();true},
            Some((token,_)) => {w.e.ack(token).unwrap();false},
            None => false,
        }
    });
    let changed=four[..3].iter().find(|n| format!("{n}.test.mjs") != first).unwrap();
    let path=format!("{changed}.test.mjs");
    let token=w.e.pending().unwrap().0;
    w.e.ack(token).unwrap();
    // This write is AFTER the common look and BEFORE the other small save.
    t.write(&format!("box/{changed}/new"), "present");
    let mut wrong=false;
    until(|| {
        if let Some(b)=pump(&mut w.e, clock) {
            for f in &b.files {
                if f.file.path==path {
                    wrong=f.decision==Decision::Accepted && f.states.iter().any(|s|s.outcome==Outcome::Pass);
                    eprintln!("REVIEW1034 version={} changed={} decision={:?} states={:?} wrong={}",std::env::var("REVIEW_VERSION").unwrap_or_default(),path,f.decision,f.states,wrong);
                    return true;
                }
            }
        }
        false
    });
    w.e.shutdown().unwrap();
    assert!(!wrong,"old PASS accepted after its directory gained a new name between common look and save");
}
