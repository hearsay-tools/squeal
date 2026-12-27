//! 032-138: exercise the native entries, not the service's internal decisions.
#[path = "native/commit.rs"]
mod commit;
use super::*;
use squeal_hooks::Harness::Antigravity;
use squeal_json::{array, to_string};

#[path = "native/many.rs"]
mod many;
#[path = "native/settings.rs"]
mod settings;
#[path = "native/starts.rs"]
mod starts;
#[path = "native/tools.rs"]
mod tools;

const PRIMER: &str = concat!(
    "Squeal runs this repository's checks in the background and tells you with your next tool ",
    "call when one changes; a pass is silent. Read the squeal skill before you run or judge ",
    "tests: it says what to do instead of a hand run, and with a failure you did not cause. ",
    "`squeal checks` lists this repository's checks and when each runs; ",
    "`squeal status` gives the current results."
);

// These paid registrations match the witnessed seed against the published engine cut.
fn header(revision: i64, primer: bool) -> String {
    let changes = match revision {
        0 => "",
        1 => "Revision 1 (changed helper.mjs).\n",
        _ => unreachable!(),
    };
    let mut text = format!(
        "SQUEAL · registered at revision {revision}\n{changes}Known failures: 0; all 1 test file is current (run on the files as they are now)."
    );
    if primer {
        text.push_str("\n\n");
        text.push_str(PRIMER);
    }
    text
}

#[derive(Clone, Copy)]
struct Shell {
    host: Harness,
    session: &'static str,
}
const X: Shell = Shell {
    host: Codex,
    session: "session",
};
const C: Shell = Shell {
    host: ClaudeCode,
    session: "claude",
};
const A: Shell = Shell {
    host: Antigravity,
    session: "gravity",
};

struct State {
    pin: Pin,
    turn: consumers::TurnStamp,
    seen: i64,
    delivered: Option<i64>,
    denied: Option<i64>,
    uncovered: Option<Value>,
    counts_owed: Option<Value>,
}

impl Shell {
    fn paid(self, pair: &Pair<'_>, idle: bool, revision: i64) -> State {
        self.state(pair, &pair.key(0, self.session, "main"), idle, revision)
    }

    fn state(self, pair: &Pair<'_>, key: &Key, idle: bool, revision: i64) -> State {
        writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
            let row = consumers::candidates(tx, &key.identity().worktree_id)?
                .into_iter()
                .find(|r| r.pin.key() == key)
                .expect("missing consumer");
            let pin = row.pin;
            assert_eq!(pin.harness(tx)?, self.host);
            assert!(context::owed(tx, &pin)?.is_none());
            assert!(pin.read(tx, Slot::RegistrationOwed)?.stored().is_none());
            assert_eq!(pin.turn(tx)?.idle.is_some(), idle);
            assert_eq!(
                pin.read(tx, Slot::Revision)?.stored(),
                Some(&Value::from(revision))
            );
            assert!(row.last_seen_at >= pin.registered_at());
            Ok(State {
                turn: pin.turn_stamp(tx)?,
                seen: row.last_seen_at,
                delivered: row.last_delivered_at,
                denied: pin
                    .read(tx, Slot::TestCommandDenied)?
                    .stored()
                    .map(|n| n.as_i64().unwrap()),
                counts_owed: pin.read(tx, Slot::CountsOwed)?.stored().cloned(),
                uncovered: pin.read(tx, Slot::Uncovered)?.stored().cloned(),
                pin,
            })
        })
        .unwrap()
    }

    #[track_caller]
    fn check(self, pair: &Pair<'_>, i: usize, entry: &str, payload: Value, expected: &str) {
        let output = pair.native(i, self.host, entry, payload, Capture).finish();
        assert_eq!(output.code, 0);
        assert_eq!(output.err, "");
        assert_eq!(output.out.unwrap(), expected, "{} {entry}", self.session);
    }

    fn context(self, name: &str, text: &str) -> String {
        if text.is_empty() {
            return String::new();
        }
        let answer = if self.host == Antigravity {
            object! {"injectSteps"=>array![object!{"systemMessage"=>object!{"systemMessage"=>text}}]}
        } else {
            object! {"hookSpecificOutput"=>object!{"hookEventName"=>name, "additionalContext"=>text}}
        };
        to_string(&answer)
    }

    fn start(self, pair: &Pair<'_>, source: &str, text: &str) {
        let cwd = pair.roots[0].name();
        let input = if self.host == Antigravity {
            object! {
                "conversationId" => self.session,
                "hookEventName" => "SessionStart",
                "cwd" => cwd
            }
        } else {
            inputs::session_start(self.session, cwd, source)
        };
        self.check(
            pair,
            0,
            "session-start",
            input,
            &self.context("SessionStart", text),
        );
    }

    fn prompt(self, pair: &Pair<'_>, text: &str) {
        let cwd = pair.roots[0].name();
        if self.host == Antigravity {
            let first = object! {
                "conversationId" => self.session,
                "hookEventName" => "PreInvocation",
                "cwd" => cwd,
                "invocationNum" => 0
            };
            self.check(
                pair,
                0,
                "pre-invocation",
                first,
                &self.context("PreInvocation", text),
            );
        } else {
            self.check(
                pair,
                0,
                "user-prompt-submit",
                inputs::event(self.session, "UserPromptSubmit", cwd),
                &self.context("UserPromptSubmit", text),
            );
        }
    }

    fn post_input(self, pair: &Pair<'_>) -> (&'static str, &'static str, Value) {
        let cwd = pair.roots[0].name();
        match self.host {
            ClaudeCode => (
                "post-tool-batch",
                "PostToolBatch",
                object! {
                    "session_id" => self.session,
                    "hook_event_name" => "PostToolBatch",
                    "cwd" => cwd,
                    "tool_calls" => array![object! {"tool_name" => "Edit"}]
                },
            ),
            Codex => (
                "post-tool-use",
                "PostToolUse",
                object! {
                    "session_id" => self.session,
                    "hook_event_name" => "PostToolUse",
                    "cwd" => cwd,
                    "tool_name" => "apply_patch"
                },
            ),
            Antigravity => (
                "pre-invocation",
                "PreInvocation",
                object! {
                    "conversationId" => self.session,
                    "hookEventName" => "PreInvocation",
                    "cwd" => cwd,
                    "invocationNum" => 1
                },
            ),
            _ => unreachable!(),
        }
    }

    fn post(self, pair: &Pair<'_>, text: &str) {
        let (entry, name, input) = self.post_input(pair);
        self.check(pair, 0, entry, input, &self.context(name, text));
    }
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn late_prompt() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        for host in [X, C, A] {
            host.prompt(pair, &header(0, true));
            let first = host.paid(pair, false, 0);
            assert_eq!(first.delivered, None);
            assert_eq!(first.denied, None);
            assert_eq!(first.uncovered, None);
            host.prompt(pair, "");
            let next = host.paid(pair, false, 0);
            assert!(next.pin == first.pin && next.turn != first.turn);
            assert!(next.seen >= first.seen);
            host.post(pair, "");
            let last = host.paid(pair, false, 0);
            assert!(last.pin == first.pin && last.turn == next.turn);
            assert_eq!(last.delivered, None);
        }
        pair.shutdown(d);
    });
}

// A current observation, not a claim that the engine produced a new result.
// Restarts may restore one. An uncovered edit need not trigger a new run.
fn current_at_one(pair: &Pair<'_>, d: &Live) {
    pair.roots[0].until(&d.server, |v| {
        v["observation"]["revision"] == 1 && v["files"][0]["current"].as_bool() == Some(true)
    });
}

#[path = "native/analysis.rs"]
mod analysis;
