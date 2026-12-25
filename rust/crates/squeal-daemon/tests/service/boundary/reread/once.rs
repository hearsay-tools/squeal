//! 032-691: a tool or prompt hook compares the worktree with the disk once,
//! after its read, however fast a comparison is. A change that only this one
//! finds costs no failure its hook.
use super::*;
use crate::hook_read::AFTER_UNANSWERED;

/// `run` for a hook on this thread, with a failure saved and not told, and
/// `change` made at `BEFORE_FRESH`: after the engine gave its last results,
/// and before the hook reads the store.
fn beside(change: impl FnOnce(&Pair) -> Box<dyn FnOnce()>) -> (Option<String>, bool) {
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    run(&p.f, &p.id, FAIL);
    p.compared();
    BEFORE_FRESH.set(Some(change(&p)));
    AFTER_UNANSWERED.set(Some(Box::new(|| ())));
    let hook = after_a_tool(false);
    let reply = p.here(&hook);
    assert!(BEFORE_FRESH.take().is_none());
    let recorded = AFTER_UNANSWERED.take().is_none();
    let reply = reply.unwrap();
    if let Reply::Answer {
        report: Some(r), ..
    } = &reply
    {
        vote(&p.f, &p.id, &hook, r.clone(), true);
        let _ = fs::remove_file(p.file(".stuck"));
        // Told once.
        assert_eq!(news(p.batch()), None);
    }
    (news(reply), recorded)
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_without_an_edit_compares_once() {
    let p = Pair::new();
    fixed(&p);
    p.compared();
    for event in [
        Event::PostToolBatch { edited: false },
        Event::Prompt { interactive: true },
    ] {
        let hook = super::event(Harness::ClaudeCode, "main", None, event);
        let before = p.calls();
        let (reply, _) = p.run(&hook, &[], |_| ());
        let (calls, reply) = (p.calls() - before, reply.unwrap());
        // Not delivered, so the next hook owes it again.
        let Reply::Answer {
            report: Some(r), ..
        } = &reply
        else {
            panic!("no news")
        };
        vote(&p.f, &p.id, &hook, r.clone(), false);
        assert!(news(reply).unwrap().contains("FAIL -> PASS"));
        assert_eq!(calls, READ / 2);
    }
}

/// Two comparisons found such a change before the read, and told the failure
/// as recorded. So does one, also after a read that took half of the time.
#[test]
#[ignore = "requires paired Node executables"]
fn a_change_that_the_one_comparison_finds_costs_no_failure_its_hook() {
    for read in [0, 900].map(Duration::from_millis) {
        let (text, recorded) = beside(|p| {
            let file = p.f.settings.root.join("x.test.mjs");
            Box::new(move || {
                thread::sleep(read);
                fs::write(file, format!("{FAIL}//newer")).unwrap();
            })
        });
        let text = text.expect("the failure");
        assert!(recorded, "{text}");
        assert!(
            text.contains("PASS -> FAIL") && text.contains("Recorded at revision"),
            "{text}"
        );
    }
}

/// A comparison that was fast and now does not end leaves the time to tell the
/// failure as recorded.
#[test]
#[ignore = "requires paired Node executables"]
fn a_comparison_that_hangs_costs_no_failure_its_hook() {
    let (text, recorded) = beside(|p| {
        let file = p.file(".stuck");
        Box::new(move || fs::write(file, "").unwrap())
    });
    let text = text.expect("the failure");
    assert!(recorded && text.contains("PASS -> FAIL"), "{text}");
}

/// A host that is slow for a moment slows the read and the comparison after
/// it. That one then gets more than the usual time, and proves the failure.
#[test]
#[ignore = "requires paired Node executables"]
fn a_slow_read_leaves_the_one_comparison_its_time() {
    let (text, recorded) = beside(|p| {
        let file = p.file(".slow");
        Box::new(move || {
            thread::sleep(Duration::from_millis(400));
            fs::write(file, "").unwrap();
        })
    });
    let text = text.expect("the failure");
    assert!(!recorded && text.contains("PASS -> FAIL"), "{text}");
    assert!(!text.contains("Recorded at revision"), "{text}");
}

/// A commit changes no file, so only the comparison of a hook finds it
/// (spec 019). The one after the read does too.
#[test]
#[ignore = "requires paired Node executables"]
fn a_commit_that_only_a_hook_can_find_is_reported() {
    let p = Pair::new();
    fixed(&p);
    p.compared();
    let root = &p.f.settings.root;
    let who = ["-c", "user.name=t", "-c", "user.email=t@t"];
    let commit = ["commit", "-q", "--allow-empty", "-m", "outside"];
    repo::git(root, &[&who[..], &commit].concat());
    let head = squeal_presence::read_git_head(root).unwrap().unwrap();
    let ask = Event::Prompt { interactive: true };
    let hook = super::event(Harness::ClaudeCode, "main", None, ask);
    let _ = call(&p.f, &p.id, hook);
    wait(|| {
        let sql = "SELECT EXISTS(SELECT 1 FROM meta WHERE key LIKE 'commit-reports:%'
            AND json_extract(value,'$.seen')=?)";
        writer::snapshot(&p.f.service.scratch, StoreKind::Main, |tx| {
            tx.query_row(sql, [&head], |r| r.get::<_, bool>(0))
        })
        .unwrap()
    });
}
