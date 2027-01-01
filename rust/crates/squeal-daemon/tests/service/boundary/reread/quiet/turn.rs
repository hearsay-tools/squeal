//! 032-706: a new turn leaves the results that the hooks before it decoded.
use super::*;

impl Pair {
    fn prompts(&self) -> Option<String> {
        let interactive = Event::Prompt { interactive: true };
        let hook = event(Harness::ClaudeCode, "main", None, interactive);
        let reply = call(&self.f, &self.id, hook.clone()).unwrap();
        if let Reply::Answer {
            report: Some(r), ..
        } = &reply
        {
            vote(&self.f, &self.id, &hook, r.clone(), true);
        }
        news(reply)
    }
}

/// Each prompt and each end of a turn dropped them, for every worktree of the
/// clone, so the Stop of every turn read all results again.
#[test]
#[ignore = "requires paired Node executables"]
fn the_stop_of_a_later_turn_decodes_no_result() {
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    p.prompts();
    assert_eq!(p.ends(), Ok(None));
    for turn in 0..3 {
        FETCHED.take();
        assert_eq!(p.prompts(), None);
        assert_eq!(p.ends(), Ok(None));
        assert_eq!(FETCHED.take(), 0, "turn {turn}");
    }
    // What a run stores in the turn is read and told, once.
    p.prompts();
    run(&p.f, &p.id, &again());
    let told = p.ends().unwrap().expect("a failure");
    assert_eq!(told.matches("PASS -> FAIL").count(), 1, "{told}");
    p.silent();
}
