//! 032-577: a tool hook with nothing to tell asks the store and no one else,
//! and what it could not know yet is told by the next hook.
use super::*;

impl Pair {
    fn asked(&self, edited: bool) -> (Option<String>, usize) {
        let hook = event(
            Harness::ClaudeCode,
            "main",
            None,
            Event::PostToolBatch { edited },
        );
        let before = self.calls();
        let (reply, took) = self.run(&hook, &[], |_| ());
        let reply = reply.unwrap_or_else(|e| panic!("{e:?} after {took:?}"));
        if let Reply::Answer {
            report: Some(r), ..
        } = &reply
        {
            vote(&self.f, &self.id, &hook, r.clone(), true);
        }
        (news(reply), self.calls() - before)
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_with_nothing_to_tell_looks_at_no_file_and_counts_nothing() {
    use crate::{context::STATUS_QUERIES, test_news::cache::BUILT};
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    for edited in [false, true, false] {
        assert_eq!(p.asked(edited), (None, 0), "edited: {edited}");
    }
    STATUS_QUERIES.take();
    BUILT.take();
    assert!(news(p.batch()).is_none());
    assert_eq!((STATUS_QUERIES.take(), BUILT.take()), (0, 0));
    run(&p.f, &p.id, FAIL);
    assert!(news(p.batch()).unwrap().contains("PASS -> FAIL"));
    p.silent();
}

/// An edit that the engine reads after the hook of that edit. Only a hook
/// after an edit says that no test reads the file.
#[test]
#[ignore = "requires paired Node executables"]
fn a_file_that_no_test_reads_is_named_by_the_hook_after_its_edit_is_known() {
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    let write = |name: &str| {
        fs::write(p.f.settings.root.join(name), "export default 1;").unwrap();
        let request = Request::Refresh {
            root: p.f.settings.root.clone(),
            registration: p.id.clone(),
            files: true,
        };
        p.f.service.dispatch(request, end()).unwrap();
    };
    assert_eq!(p.asked(true).0, None);
    write("other.mjs");
    let told = p.asked(false).0.unwrap();
    assert!(told.contains("No result for other.mjs"), "{told}");
    assert_eq!(p.asked(false).0, None);
    // Without an edit of this agent it is not asked, as before.
    write("third.mjs");
    assert_eq!(p.asked(false).0, None);
    let told = p.asked(true).0.unwrap();
    assert!(told.contains("No result for third.mjs"), "{told}");
    p.silent();
}
