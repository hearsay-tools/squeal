//! 032-584: what a message says of files that have no news. The seam is the
//! time between the hook's last look at the disk and its last snapshot: there a
//! run of another worktree takes away the key of a file that was counted.
use super::settling::tree::*;
use super::*;
use std::sync::mpsc;

const A: &str = "a.test.mjs";
const B: &str = "b.test.mjs";
const COUNTED: &str = "2 of 4 test files are current (run on the files as they are now)";

/// The two edits are one revision or two: "your edits", or "your edits since
/// this session began".
fn all_run(text: &str) -> bool {
    text.contains("the 2 test files your edits") && text.contains(" affect have all run")
}

/// Writes this worktree's row `name` of the store, made from another one.
fn plant(f: &Fixture, t: &Tree, name: &str, value: impl Fn(&str) -> String + Send + 'static) {
    let wt = squeal_store::layout::worktree_id_of_real_path(t.root.to_str().unwrap());
    let (from, to) = (format!("revision-told:{wt}"), format!("{name}{wt}"));
    let job = Job::new("consumer", Priority::Edit, move |tx| {
        let sql = "SELECT value FROM meta WHERE key=?";
        let told: String = tx.query_row(sql, [&from], |r| r.get(0))?;
        let sql = "INSERT OR REPLACE INTO meta VALUES(?,?)";
        tx.execute(sql, [&to, &value(&told)])
    });
    let done = f.service.writers[0].submit(job).unwrap();
    assert!(matches!(
        done.wait_until(end()),
        writer::Completion::Committed(1)
    ));
}

/// The first results have not been counted for `t`'s session, as after a start
/// that no listing had answered.
fn owe(f: &Fixture, t: &Tree) {
    plant(f, t, "counts-owed:", |told| {
        let mut owed = squeal_json::Object::new();
        for (slot, _) in json(told).as_object().unwrap().iter() {
            owed.insert(slot.clone(), true);
        }
        squeal_json::to_string(&owed.into())
    });
}

/// One batch. When it `moves`, `b` loses its key after the last look.
fn batch(f: &Fixture, first: &Tree, t: &Tree, moves: bool) -> Result<Option<String>, Refusal> {
    if !moves {
        return t.batch(f);
    }
    t.hold("testFiles");
    let news = thread::scope(|scope| {
        let (reached, reaches) = mpsc::channel();
        let (go, gone) = mpsc::channel::<()>();
        let hook = scope.spawn(move || {
            crate::hook_read::AFTER_LOOK.set(Some(Box::new(move || {
                reached.send(()).unwrap();
                gone.recv().unwrap();
            })));
            t.held_batch(f)
        });
        reaches.recv().unwrap();
        let before = t.held("testFiles");
        growth::reads(f, first, B, r#"{"paths":["tracked"]}"#);
        wait(|| t.held("testFiles") > before);
        go.send(()).unwrap();
        hook.join().unwrap()
    });
    t.release("testFiles");
    t.settled(f, B, "pass");
    news
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_count_waits_when_a_counted_file_loses_its_key_and_the_news_does_not() {
    for moves in [false, true] {
        let (f, first) = start(peer_config());
        let t = first.second(&f);
        t.request(&f, B);
        t.settled(&f, B, "pass");
        t.edit(&f, A, "broken", "fail");
        owe(&f, &t);
        let text = told(batch(&f, &first, &t, moves), FAILED, A);
        assert_eq!(text.contains(COUNTED), !moves, "{text}");
        assert!(!moves || !text.contains("current"), "{text}");
        t.silent(&f);
        // Owed until a message can say it, and said once.
        t.edit(&f, A, "repaired", "pass");
        let text = told(t.batch(&f), FIXED, A);
        assert_eq!(text.contains(COUNTED), moves, "{text}");
        t.edit(&f, A, "broken again", "fail");
        let text = told(t.batch(&f), FAILED, A);
        assert!(!text.contains(COUNTED), "{text}");
        t.silent(&f);
    }
}

/// "have all run" is a word about `b` too.
#[test]
#[ignore = "requires paired Node executables"]
fn a_word_about_all_edited_tests_waits_when_one_of_them_moves() {
    for moves in [false, true] {
        let (f, first) = start(peer_config());
        let t = first.second(&f);
        told::all(&f, &t, &[A, B], false, "listed");
        t.silent(&f);
        let mut hook = event(
            Harness::ClaudeCode,
            "main",
            None,
            Event::Before {
                tool: "Edit".into(),
                command: None,
                cwd: t.root.to_str().unwrap().into(),
                stays: false,
            },
        );
        hook.session = t.session.as_str().into();
        assert!(matches!(
            t.hook(&f, &hook).unwrap(),
            Reply::Answer { report: None, .. }
        ));
        fs::write(t.home.join("fails"), A).unwrap();
        for name in [A, B] {
            fs::write(t.root.join(name), format!("{PASS}// broken")).unwrap();
        }
        t.settled(&f, A, "fail");
        t.settled(&f, B, "pass");
        // As the stable release records which files an edit gave a new key.
        plant(&f, &t, "rekeyed.", |_| {
            format!(r#"{{"app\u0000{A}":[null,2],"app\u0000{B}":[null,2]}}"#)
        });
        let text = told(batch(&f, &first, &t, moves), FAILED, A);
        assert_eq!(all_run(&text), !moves, "{text}");
        if moves {
            // Its proof is back, and the next hook says it.
            let text = t.batch(&f).unwrap().unwrap();
            assert!(all_run(&text) && !text.contains(FAILED), "{text}");
        }
        t.silent(&f);
    }
}
