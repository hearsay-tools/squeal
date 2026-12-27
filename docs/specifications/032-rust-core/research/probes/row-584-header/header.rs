//! Reviewer-only row 584 red proof: a counted file loses its key after the look.
use super::settling::tree::*;
use super::*;
use std::sync::mpsc;
const A: &str = "a.test.mjs";
const B: &str = "b.test.mjs";
#[test]
#[ignore = "requires paired Node executables"]
fn reviewer_count_header_refuses_withdrawal_after_last_look() {
    let (f, first) = start(peer_config());
    let t = first.second(&f);
    t.request(&f, B);
    t.settled(&f, B, "pass");
    t.edit(&f, A, "broken", "fail");
    told(t.batch(&f), FAILED, A);
    t.edit(&f, A, "fixed", "pass");
    // The pending first-results slot of a session opened before listing.
    let wt = squeal_store::layout::worktree_id_of_real_path(t.root.to_str().unwrap());
    let count = squeal_json::to_string(&squeal_json::object! {format!("{}\nmain", t.session)=>true});
    let key = format!("counts-owed:{wt}");
    let mut ticket = f.service.writers[0].submit(Job::new(wt.clone(), Priority::Edit, move |tx| {
        tx.execute("INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)", (&key, &count))?;
        Ok(())
    })).unwrap();
    wait(|| ticket.poll().is_some());
    t.hold("testFiles");
    let before = t.held("testFiles");
    let (news, withdrawn) = thread::scope(|scope| {
        let (reached, reaches) = mpsc::channel();
        let (go, gone) = mpsc::channel();
        let hook = scope.spawn(|| {
            crate::hook_read::REVIEW_AFTER_LOOK.set(Some(Box::new(move || {
                reached.send(()).unwrap();
                gone.recv().unwrap();
            })));
            let answer = t.batch(&f);
            crate::hook_read::REVIEW_AFTER_LOOK.take();
            answer
        });
        reaches.recv_timeout(Duration::from_secs(5)).unwrap();
        fs::write(first.home.join("reads"), r#"{"b.test.mjs":{"paths":["tracked"]}}"#).unwrap();
        first.force(&f, B);
        wait(|| t.held("testFiles") > before);
        let withdrawn = writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
            tx.query_row("SELECT count(*) FROM test_file_keys WHERE worktree_id=? AND path='b.test.mjs' AND key IS NULL", [&wt], |r| r.get::<_, i64>(0))
        }).unwrap();
        go.send(()).unwrap();
        (hook.join().unwrap(), withdrawn)
    });
    eprintln!("REVIEW584 after-look withdrawn={withdrawn} answer={news:?}");
    assert_eq!(withdrawn, 1);
    assert!(!news.ok().flatten().is_some_and(|s| s.contains("2 of 4 test files are current")), "header confirmed the withdrawn file");
}
