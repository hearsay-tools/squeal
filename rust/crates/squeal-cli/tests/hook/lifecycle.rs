use super::*;

#[test]
fn offline_resume_registers_even_when_ensure_fails_and_end_never_launches() {
    let f = Fixture::new();
    f.schema();
    silent(f.run("claude-code", "session-start", event(&f.root, "resume")));
    let (generation, primer) = f.debt("main").unwrap();
    assert!(!primer && f.marker("launched") && !f.marker("probed"));
    silent(f.run(
        "claude-code",
        "session-start",
        event(Path::new("/"), "compact"),
    ));
    assert_eq!(f.debt("main"), Some((generation, false)));
    fs::remove_file(f.file.with_file_name("launched")).unwrap();
    silent(f.run("claude-code", "session-end", event(Path::new("/"), "")));
    assert!(f.debt("main").is_none());
    assert!(!f.marker("launched") && !f.marker("probed"));
}

#[test]
fn zero_store_only_start_ensures() {
    let f = Fixture::new();
    for name in ["user-prompt-submit", "post-tool-use", "stop", "session-end"] {
        silent(f.run("codex", name, event(&f.root, "startup")));
        assert!(!f.marker("launched"));
    }
    silent(f.run("codex", "session-start", event(&f.root, "startup")));
    assert!(f.marker("launched") && !f.marker("probed"));
    assert!(!squeal_daemon::consumers::has_store(&f.scratch).unwrap());
}

#[test]
fn first_prompt_opens_before_a_stalled_ensure_then_does_not_launch_again() {
    let f = Fixture::new();
    f.schema();
    let program = f.file.with_file_name("squeal-dev");
    fs::write(
        program,
        r#"#!/bin/sh
[ "$#" = 2 ] && [ "$1" = serve-inherited ] && [ "$2" = "${0%/*}/main" ] || exit 1
: > "${0%/*}/launched"
i=0
while [ ! -e "${0%/*}/done" ] && [ "$i" -lt 100 ]; do /bin/sleep 0.02; i=$((i+1)); done
exit 1
"#,
    )
    .unwrap();
    let mut child = f.spawn("codex", "user-prompt-submit", event(&f.root, ""));
    let end = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !f.marker("launched") {
        assert!(child.try_wait().unwrap().is_none() && std::time::Instant::now() < end);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let debt = f.debt("main").unwrap();
    assert!(debt.1 && child.try_wait().unwrap().is_none());
    fs::write(f.file.with_file_name("done"), []).unwrap();
    silent(child.wait_with_output().unwrap());
    fs::remove_file(f.file.with_file_name("launched")).unwrap();
    silent(f.run("codex", "user-prompt-submit", event(&f.root, "")));
    assert!(!f.marker("launched"));
    assert_eq!(f.debt("main"), Some(debt));
}

#[test]
fn fork_skips_open_and_real_child_keeps_its_own_linked_root_until_end() {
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
    let other = f.root.with_file_name("other");
    git(
        &f.root,
        &["worktree", "add", "-q", "--detach", other.to_str().unwrap()],
    );
    let main = f.config["roots"][0].clone();
    let linked = with(main.clone(), "root", other.to_str().unwrap());
    f.config = with(f.config, "roots", array![main, linked]);
    f.save();
    f.schema();
    let child = with(event(&other, "startup"), "agent_id", "sub");
    silent(f.run(
        "claude-code",
        "session-start",
        with(child.clone(), "agent_type", ""),
    ));
    assert!(!f.marker("launched"));
    silent(f.run("claude-code", "session-start", event(&f.root, "startup")));
    silent(f.run("claude-code", "session-start", child));
    let main = f.debt("main").unwrap();
    assert!(main.1 && f.debt("sub").is_none());
    let key = Key::new(
        &worktree_id_of_real_path(other.to_str().unwrap()),
        "s",
        "sub",
    )
    .unwrap();
    let present = || {
        writer::snapshot(&f.scratch, StoreKind::Main, |tx| key.resolve(tx))
            .unwrap()
            .is_some()
    };
    assert!(present());
    silent(f.run("claude-code", "session-start", event(&other, "compact")));
    assert_eq!(f.debt("main"), Some(main));
    assert!(present());
    fs::remove_file(f.file.with_file_name("launched")).unwrap();
    silent(f.run("claude-code", "session-end", event(&other, "")));
    assert!(f.debt("main").is_none() && !present() && !f.marker("launched"));
}
