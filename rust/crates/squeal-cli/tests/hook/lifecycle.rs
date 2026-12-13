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
