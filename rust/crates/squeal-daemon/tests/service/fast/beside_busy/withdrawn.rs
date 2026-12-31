//! 032-1066: an engine that takes an edit in withdraws the keys of all files
//! first. The Stop looked for untold failures just then, once, and ended
//! without the one that no edit had touched.
use super::*;
use crate::hook_read::BEFORE_LOOK;

#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_whose_key_comes_back_during_the_stop_is_told() {
    for who in [Harness::ClaudeCode, Harness::Codex, Harness::Pi] {
        let b = Rc::new(red(who));
        b.hold();
        b.store(
            "CREATE TEMP TABLE kept AS SELECT * FROM test_file_keys;
             UPDATE main.test_file_keys SET key=NULL",
        );
        let back = b.clone();
        BEFORE_LOOK.set(Some(Box::new(move || {
            back.store(
                "UPDATE main.test_file_keys SET key=(SELECT key FROM kept
                 WHERE kept.project=test_file_keys.project AND kept.path=test_file_keys.path)",
            );
        })));
        let text = b.told(true);
        assert!(BEFORE_LOOK.take().is_none());
        assert!(text.contains("red") && text.contains(UNCONFIRMED), "{text}");
        b.untold();
    }
}
