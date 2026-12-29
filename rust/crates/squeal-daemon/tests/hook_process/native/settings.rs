//! 032-908: settings that stop loading, and their repair, by hooks one after another. No engine
//! runs with such settings, so the hook of the repair is often the one that starts an engine.
use super::*;
use std::{fs, path::PathBuf};

const BROKEN: [&str; 2] = [
    "SQUEAL · validation on hold at",
    "squeal.config.json does not load",
];
const LOADS: [&str; 2] = ["SQUEAL · validating again at", "squeal.config.json loads"];
/// A text that ends too early, and an unreadable key input.
const BAD: [&str; 2] = [r#"{"nodeTest":"#, r#"{"inputs":true}"#];

fn file(pair: &Pair<'_>) -> PathBuf {
    pair.roots[0].path.join("squeal.config.json")
}

impl Shell {
    /// The next tool hook's text, or the message of a start.
    fn says(self, pair: &Pair<'_>, starts: bool) -> String {
        let (entry, _, input) = if starts {
            let cwd = pair.roots[0].name();
            let input = inputs::session_start(self.session, cwd, "startup");
            ("session-start", "", input)
        } else {
            self.post_input(pair)
        };
        let output = pair.native(0, self.host, entry, input, Capture).finish();
        assert_eq!((output.code, output.err.as_str()), (0, ""));
        let out = output.out.unwrap();
        if out.is_empty() {
            return out;
        }
        let out = squeal_json::parse(&out).unwrap();
        let text = &out["hookSpecificOutput"]["additionalContext"];
        text.as_str().unwrap().into()
    }

    fn silent(self, pair: &Pair<'_>) {
        for _ in 0..3 {
            assert_eq!(self.says(pair, false), "", "{}", self.session);
        }
    }

    fn told(self, pair: &Pair<'_>, line: [&str; 2]) {
        let text = self.says(pair, false);
        for part in line {
            assert_eq!(text.matches(part).count(), 1, "{}: {text:?}", self.session);
        }
        self.silent(pair);
    }
}

/// An engine that starts with such settings soon ends.
fn ended(pair: &Pair<'_>, d: &Live) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !pair.stats(d)["roots"].as_array().unwrap().is_empty() {
        assert!(std::time::Instant::now() < end, "the engine did not end");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn repaired(host: Shell) {
    fixture::with_clone(|pair| {
        let mut d = empty_start(pair);
        let good = fs::read_to_string(file(pair)).unwrap();
        pair.unregister(&d, 0);
        d.engines_fail = true;
        for (bad, waits) in BAD.into_iter().zip([true, false]) {
            fs::write(file(pair), bad).unwrap();
            // A start that the end of the engine cut short is told by the next hook.
            let said = [true, false, false, false].map(|starts| host.says(pair, starts));
            let said = said.concat();
            assert_eq!(said.matches(BROKEN[1]).count(), 1, "{said}");
            if waits {
                ended(pair, &d);
            }
            fs::write(file(pair), &good).unwrap();
            host.told(pair, LOADS);
            pair.bind(&d, 0);
            pair.unregister(&d, 0);
        }
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn the_first_claude_hook_after_the_repair_says_that_the_settings_load() {
    repaired(C);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn the_first_codex_hook_after_the_repair_says_that_the_settings_load() {
    repaired(X);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn the_hook_after_a_bad_edit_never_claims_the_running_engine_is_held() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let good = fs::read_to_string(file(pair)).unwrap();
        for host in [X, C] {
            host.says(pair, true);
            host.silent(pair);
        }
        for bad in BAD {
            for text in [bad, &good] {
                fs::write(file(pair), text).unwrap();
                for host in [X, C] {
                    let message = host.says(pair, false);
                    assert!(
                        !message.contains(BROKEN[1]) && !message.contains(LOADS[1]),
                        "{message}"
                    );
                }
            }
        }
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn broken_json_does_not_hide_a_failure_or_its_recovery() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        C.says(pair, true);
        fs::write(file(pair), "{\n").unwrap();
        for (value, failed, notice) in [("broken", 1, "PASS -> FAIL"), ("good", 0, "FAIL -> PASS")]
        {
            pair.roots[0].edit(value, "during a bad edit");
            pair.roots[0].until(&d.server, |v| {
                let file = &v["files"][0];
                v["observation"]["ready"].as_bool() == Some(true)
                    && file["current"].as_bool() == Some(true)
                    && file["known"]["fail"] == failed
                    && file["looksAgain"].as_bool().is_none()
            });
            let message = C.says(pair, false);
            assert!(message.contains(notice), "expected {notice}: {message:?}");
            C.silent(pair);
        }
        pair.shutdown(d);
    });
}
