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
    let request = Request::Hook {
        registration: p.id.clone(),
        root: p.f.settings.root.clone(),
        hook: hook.clone(),
    };
    let reply = p.f.service.dispatch(request, Instant::now() + BUDGET);
    assert!(BEFORE_FRESH.take().is_none());
    let recorded = AFTER_UNANSWERED.take().is_none();
    let reply = Reply::decode(&reply.unwrap()).unwrap();
    if let Reply::Answer {
        report: Some(r), ..
    } = &reply
    {
        vote(&p.f, &p.id, &hook, r.clone(), true);
        let _ = fs::remove_file(p.file(".stuck"));
        // Told once.
        assert_eq!(p.batch_text(), None);
    }
    (news(reply), recorded)
}

impl Pair {
    fn batch_text(&self) -> Option<String> {
        news(self.batch())
    }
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
/// as recorded. So does one.
#[test]
#[ignore = "requires paired Node executables"]
fn a_change_that_the_one_comparison_finds_costs_no_failure_its_hook() {
    let (text, recorded) = beside(|p| {
        let file = p.f.settings.root.join("x.test.mjs");
        Box::new(move || fs::write(file, format!("{FAIL}//newer")).unwrap())
    });
    let text = text.expect("the failure");
    assert!(recorded, "{text}");
    assert!(
        text.contains("PASS -> FAIL") && text.contains("Recorded at revision"),
        "{text}"
    );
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
