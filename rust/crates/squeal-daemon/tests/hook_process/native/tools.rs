use super::*;
use std::fs;

fn configure(pair: &Pair<'_>) {
    let path = pair.roots[0].path.join("squeal.config.json");
    let Value::Object(mut config) =
        squeal_json::parse(&fs::read_to_string(&path).unwrap()).unwrap()
    else {
        unreachable!()
    };
    // Command recognition matches the configured executable literally, not .node-version.
    let project = object! {
        "name"=>"app", "node"=>pair.roots[0].node.to_str().unwrap(),
        "include"=>array!["**/*.test.mjs"]
    };
    config.insert("nodeTest", array![project]);
    config.insert("testCommand", object! {"denyWhenCurrent"=>true});
    config.insert("delivery", object! {"uncoveredEdits"=>true});
    fs::write(path, to_string(&config.into())).unwrap();
}

impl Shell {
    fn command(self, pair: &Pair<'_>) -> Value {
        let root = &pair.roots[0];
        let command = format!("{} --test x.test.mjs", root.node.display());
        if self.host == Antigravity {
            let args = object! {
                "CommandLine" => command,
                "Cwd" => root.name()
            };
            object! {
                "conversationId" => self.session,
                "hookEventName" => "PreToolUse",
                "cwd" => root.name(),
                "toolCall" => object! {
                    "name" => "run_command",
                    "args" => args
                }
            }
        } else {
            inputs::bash(self.session, root.name(), &command)
        }
    }

    fn denial(self, reason: &str) -> String {
        let value = if self.host == Antigravity {
            object! {"decision"=>"deny","reason"=>reason}
        } else {
            object! {"hookSpecificOutput"=>object!{
                "hookEventName"=>"PreToolUse", "permissionDecision"=>"deny",
                "permissionDecisionReason"=>reason
            }}
        };
        to_string(&value)
    }
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn paid_command() {
    fixture::with_clone(|pair| {
        configure(pair);
        let d = empty_start(pair);
        for host in [C, X, A] {
            host.start(pair, "startup", &header(0, true));
            let start = host.paid(pair, true, 0);
            assert_eq!(start.denied, None);
            let input = host.command(pair);
            let reason = concat!(
                "The command did not run. Squeal holds current results at revision 0 for the 1 ",
                "test file it runs (x.test.mjs): 2 checks passed, no known failures, none inherited.\n",
                "Squeal does not cover typecheck, build, or test suites it is not configured for. ",
                "Run the command again to run it anyway; it will not be stopped again this session."
            );
            host.check(pair, 0, "pre-tool-use", input.clone(), &host.denial(reason));
            let spent = host.paid(pair, false, 0);
            assert!(spent.pin == start.pin && spent.turn != start.turn);
            assert_eq!(spent.denied, Some(0));
            // Return to idle without resetting the session's command allowance.
            if host.host == Codex {
                let interrupt = inputs::event(host.session, "Interrupt", pair.roots[0].name());
                host.check(pair, 0, "interrupt", interrupt, "");
                assert_eq!(host.paid(pair, true, 0).denied, Some(0));
            }
            for _ in 0..2 {
                host.check(pair, 0, "pre-tool-use", input.clone(), "");
                let allowed = host.paid(pair, false, 0);
                assert!(allowed.pin == start.pin);
                assert_eq!(allowed.denied, Some(0));
            }
            // Replacing a paid registration clears the slot. Losing the next
            // denial still spends it, unlike losing an offered regression.
            host.start(pair, "startup", &header(0, true));
            let new = host.paid(pair, true, 0);
            assert!(new.pin.generation() != start.pin.generation());
            assert_eq!(new.denied, None);
            lost_live(pair, 0, host.host, "pre-tool-use", input.clone());
            assert_eq!(host.paid(pair, false, 0).denied, Some(0));
            host.check(pair, 0, "pre-tool-use", input.clone(), "");
            host.check(pair, 0, "pre-tool-use", input, "");
        }
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn transitions() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        for host in [C, X, A] {
            host.start(pair, "startup", &header(0, true));
        }
        pair.roots[0].edit("broken", "fail");
        pair.produced(&d, 0, 1, 1);
        for host in [C, X, A] {
            transition(pair, host, 1, FAIL);
        }
        pair.roots[0].edit("good", "recover");
        pair.produced(&d, 0, 2, 0);
        for host in [C, X, A] {
            transition(pair, host, 2, PASS);
        }
        pair.shutdown(d);
    });
}

/// 032-919: a worktree's packages are often a link to those of another
/// checkout. The listing never looks behind one.
#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn linked_packages_are_installed() {
    fixture::with_clone(|pair| {
        let root = pair.roots[0].path.clone();
        let packages = root.parent().unwrap().join("packages");
        fs::rename(root.join("node_modules"), &packages).unwrap();
        let lock = r#"{"name":"x","lockfileVersion":3,"requires":true,"packages":{}}"#;
        fs::write(packages.join(".package-lock.json"), lock).unwrap();
        std::os::unix::fs::symlink(&packages, root.join("node_modules")).unwrap();
        crate::git(&root, &["config", "core.excludesFile", "../excludes"]);
        fs::write(root.join("../excludes"), "node_modules\n").unwrap();
        let d = empty_start(pair);
        C.start(pair, "startup", &header(0, true));
        pair.roots[0].edit("broken", "fail");
        pair.produced(&d, 0, 1, 1);
        let without = " No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.";
        assert!(FAIL.contains(without));
        transition(pair, C, 1, &FAIL.replace(without, ""));
        pair.shutdown(d);
    });
}

pub(super) const FAIL: &str = "SQUEAL · 1 check changed (1 test) at revision 1
Revision 1 (changed helper.mjs). No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.

FAIL  [app] x.test.mjs > linked
      PASS -> FAIL, seen by Squeal's run at revision 1
      fixed diagnostic
      at x.test.mjs:26:33
      its imports include files changed here since this session started: helper.mjs

Full output: squeal why '[app] x.test.mjs > linked'";

const PASS: &str = "SQUEAL · 1 check changed (1 test) at revision 2
Revision 2 (changed helper.mjs).

PASS  [app] x.test.mjs > linked
      FAIL -> PASS
      at x.test.mjs:9:1";

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn uncovered() {
    fixture::with_clone(|pair| {
        configure(pair);
        let d = empty_start(pair);
        for host in [C, X, A] {
            host.start(pair, "startup", &header(0, true));
        }
        let root = &pair.roots[0];
        fs::write(root.path.join("other.mjs"), "export default 1;").unwrap();
        current_at_one(pair, &d);
        C.check(
            pair,
            0,
            "post-tool-batch",
            object! {
                "session_id" => C.session,
                "hook_event_name" => "PostToolBatch",
                "cwd" => root.name(),
                "tool_calls" => array![object! {"tool_name" => "Read"}]
            },
            "",
        );
        for host in [C, X, A] {
            let warning = "SQUEAL · No result for other.mjs: no test Squeal runs reads it. Run whatever tests it yourself.";
            host.post(pair, warning);
            // A standalone warning is not a test delta. Do not advance revision-told.
            let seen = host.paid(pair, false, 0);
            assert_eq!(seen.uncovered, Some(array!["other.mjs"]));
            assert_eq!(seen.delivered, None);
            host.post(pair, "");
            host.post(pair, "");
        }
        pair.shutdown(d);
    });
}

fn transition(pair: &Pair<'_>, host: Shell, rev: i64, report: &str) {
    let before = host.paid(pair, rev == 1, rev - 1);
    let (entry, _, input) = host.post_input(pair);
    lost_live(pair, 0, host.host, entry, input);
    let lost = host.paid(pair, rev == 1, rev - 1);
    assert!(lost.pin == before.pin && lost.turn == before.turn);
    assert_eq!((lost.seen, lost.delivered), (before.seen, before.delivered));
    host.post(pair, report);
    let paid = host.paid(pair, false, rev);
    assert!(paid.pin == before.pin);
    assert_eq!(paid.delivered, Some(paid.seen));
    assert!(paid.delivered > before.delivered);
    for _ in 0..2 {
        host.post(pair, "");
        let after = host.paid(pair, false, rev);
        assert!(after.pin == paid.pin && after.turn == paid.turn);
        assert!(after.seen >= paid.seen);
        assert_eq!(after.delivered, paid.delivered);
    }
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn lost_edit_denial() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        for host in [C, X, A] {
            host.start(pair, "startup", &header(0, true));
        }
        let root = &pair.roots[0];
        root.edit("broken", "before-edit");
        pair.produced(&d, 0, 1, 1);
        for (host, tool) in [(C, "Edit"), (X, "apply_patch"), (A, "write_file")] {
            let input = if host.host == Antigravity {
                object! {
                    "conversationId" => host.session,
                    "hookEventName" => "PreToolUse",
                    "cwd" => root.name(),
                    "toolCall" => object! {
                        "name" => tool,
                        "args" => object! {}
                    }
                }
            } else {
                object! {
                    "session_id" => host.session,
                    "hook_event_name" => "PreToolUse",
                    "cwd" => root.name(),
                    "tool_name" => tool,
                    "tool_input" => object! {}
                }
            };
            let before = host.paid(pair, true, 0);
            lost_live(pair, 0, host.host, "pre-tool-use", input.clone());
            let lost = host.paid(pair, true, 0);
            assert!(lost.pin == before.pin && lost.turn == before.turn);
            assert_eq!(lost.seen, before.seen);
            assert_eq!(lost.delivered, None);
            let reason = format!(
                "{FAIL}\n\nSqueal policy interrupt.onRegression denied this {tool} call, so the edit was not applied. The same call can be re-issued; this regression does not deny again."
            );
            host.check(
                pair,
                0,
                "pre-tool-use",
                input.clone(),
                &host.denial(&reason),
            );
            let paid = host.paid(pair, false, 1);
            assert!(paid.pin == before.pin && paid.turn != before.turn);
            assert_eq!(paid.denied, None);
            assert_eq!(paid.delivered, Some(paid.seen));
            host.check(pair, 0, "pre-tool-use", input, "");
            host.post(pair, "");
        }
        pair.shutdown(d);
    });
}
