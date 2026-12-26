use super::*;
use squeal_json::JsString;

fn shell(harness: &str, cwd: &str, override_dir: impl Into<JsString>) -> Value {
    if harness == "antigravity" {
        object! {
            "conversationId" => "s",
            "cwd" => cwd,
            "hookEventName" => "PreToolUse",
            "toolCall" => object! {
                "name" => "run_command",
                "args" => object! {
                    "CommandLine" => "node --test",
                    "Cwd" => override_dir.into()
                }
            }
        }
    } else {
        object! {
            "session_id" => "s",
            "cwd" => cwd,
            "hook_event_name" => "PreToolUse",
            "tool_name" => "Bash",
            "tool_input" => object! { "command" => "node --test" }
        }
    }
}

// Observe the decoded request on the desk, not just the silent process exit.
fn wire(f: &Fixture, h: &str, input: Value) -> JsString {
    let root = f.root.clone();
    let (send, received) = std::sync::mpsc::channel();
    serve(
        f,
        2,
        move |n, req, server| match (n, req) {
            (1, Request::Stats) => stats(server, &root),
            (
                2,
                Request::Native {
                    settings,
                    op:
                        Operation::Admit {
                            engine: Some(registration),
                            prior: Prior::Missing,
                        },
                    hook,
                },
            ) => {
                assert_eq!(settings.root.as_os_str(), root.as_os_str());
                assert_eq!(registration, REG);
                let Action::Prepare(p) = hook.action else {
                    panic!()
                };
                let Event::Before {
                    tool, command, cwd, ..
                } = p.event
                else {
                    panic!()
                };
                assert!(tool == hook.harness.traits().shell_tool);
                assert!(command.unwrap() == "node --test");
                send.send((hook.harness.name(), cwd)).unwrap();
                admitted(Response::Miss.encode().unwrap())
            }
            _ => panic!("unexpected call {n}"),
        },
        || silent(f.run(h, "pre-tool-use", input)),
    );
    let (harness, dir) = received.try_recv().unwrap();
    assert_eq!(harness, h);
    dir
}

fn before(f: &Fixture, h: &str, cwd: &str, override_dir: &str, expected: &Path) {
    let dir = wire(f, h, shell(h, cwd, override_dir));
    assert_eq!(dir.as_str(), expected.to_str());
}

#[test]
fn native_before_uses_entry_not_registered_root_or_process_directory() {
    let mut f = Fixture::new();
    f.schema();
    let entry = f.root.join("entry");
    private(&entry);
    f.config = with(f.config, "cwd", entry.to_str().unwrap());
    f.save();
    // Fixture::spawn sets the process cwd to /.
    for h in ["claude-code", "codex", "antigravity"] {
        before(&f, h, "./nested//../", "", &entry);
    }
}

#[test]
fn antigravity_override_is_lexical_and_cannot_retarget_the_session() {
    let mut f = Fixture::new();
    git(
        &f.root,
        &[
            "-c",
            "user.email=x@example.org",
            "-c",
            "user.name=x",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "test",
        ],
    );
    let linked = f.root.with_file_name("linked");
    git(
        &f.root,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            linked.to_str().unwrap(),
        ],
    );
    let main = f.config["roots"][0].clone();
    let other = with(main.clone(), "root", linked.to_str().unwrap());
    f.config = with(f.config, "roots", array![main, other]);
    let entry = linked.join("entry");
    private(&entry);
    std::os::unix::fs::symlink(&f.root, entry.join("alias")).unwrap();
    f.config = with(f.config, "cwd", entry.to_str().unwrap());
    f.save();
    f.schema();

    let h = "antigravity";
    // Route from the outer cwd, not the override. Resolve .. before following
    // symlinks. The later relative outer cwd must keep the original route.
    before(&f, h, f.root.to_str().unwrap(), "alias/../.", &entry);
    before(&f, h, ".", "..", &linked);
    before(&f, h, ".", "alias", &entry.join("alias"));
    let absolute = entry.join("alias/../");
    before(&f, h, ".", absolute.to_str().unwrap(), &absolute);
}

#[test]
fn normalization_cannot_hide_a_nul_or_an_oversized_path() {
    let f = Fixture::new();
    f.schema();
    let h = "antigravity";
    let root = f.root.to_str().unwrap();
    // A lone surrogate followed by /.. must not turn into a valid directory.
    let malformed = JsString::from_utf16(vec![0xd800, b'/' as u16, b'.' as u16, b'.' as u16]);
    assert!(wire(&f, h, shell(h, root, malformed.clone())) == malformed);
    serve(
        &f,
        0,
        |_, _, _| panic!("invalid input reached desk"),
        || {
            for path in ["bad\0/..".to_string(), "./".repeat(2049)] {
                silent(f.run(h, "pre-tool-use", shell(h, root, path)));
            }
        },
    );
}

#[test]
fn expanded_before_must_fit_the_wire_limit_too() {
    let f = Fixture::new();
    f.schema();
    // 178 validates the expanded Hook before provider dispatch, even Stats.
    serve(
        &f,
        0,
        |_, _, _| panic!("expanded invalid input reached desk"),
        || {
            silent(f.run(
                "antigravity",
                "pre-tool-use",
                shell("antigravity", ".", "a".repeat(4096)),
            ))
        },
    );
}
