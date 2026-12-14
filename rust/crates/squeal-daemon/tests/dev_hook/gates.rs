use super::*;

fn refused(f: &Fixture, cwd: &Path) {
    silent(f.run("codex", "session-start", event(cwd, "startup")));
    assert!(!f.marker("launched") && !f.marker("probed"));
    assert!(!squeal_daemon::consumers::has_store(&f.scratch).unwrap());
}

#[test]
fn no_untrusted_fixture_or_unlisted_git_root_can_start_an_owner() {
    let mut f = Fixture::new();
    let root = f.root.clone();
    let foreign = root.with_file_name("foreign");
    private(&foreign);
    git(&foreign, &["init", "-q"]);
    Scratch::initialize(&foreign).unwrap();
    refused(&f, &foreign);
    let outside = root.with_file_name("uninitialized");
    private(&outside);
    git(&outside, &["init", "-q"]);
    let settings = f.config["roots"][0].clone();
    let config = f.config.clone();
    for invalid in [
        with(config.clone(), "dev", "relative"),
        with(config.clone(), "version", "wrong"),
        with(
            config.clone(),
            "roots",
            array![settings.clone(), settings.clone()],
        ),
        with(
            config.clone(),
            "roots",
            array![with(settings.clone(), "anchor", foreign.to_str().unwrap())],
        ),
        with(
            config.clone(),
            "roots",
            array![with(settings, "anchor", outside.to_str().unwrap())],
        ),
        with(config.clone(), "sessions", root.to_str().unwrap()),
        with(config.clone(), "process", array![0]),
    ] {
        f.config = invalid;
        f.save();
        refused(&f, &root);
    }
    assert!(!outside.join(".git/squeal-dev").exists());
    f.config = config;
    f.save();
    fs::set_permissions(&f.file, fs::Permissions::from_mode(0o644)).unwrap();
    refused(&f, &root);
    f.save();
    let real = f.file.with_file_name("real");
    fs::rename(&f.file, &real).unwrap();
    std::os::unix::fs::symlink(&real, &f.file).unwrap();
    refused(&f, &root);
    fs::remove_file(&f.file).unwrap();
    fs::hard_link(&real, &f.file).unwrap();
    refused(&f, &root);
    fs::remove_file(&real).unwrap();
    fs::OpenOptions::new()
        .append(true)
        .open(&f.file)
        .unwrap()
        .write_all(&vec![b' '; 128 * 1024])
        .unwrap();
    refused(&f, &root);
    f.save();
    silent(f.run("codex", "session-start", event(&root, "startup")));
    assert!(f.marker("launched"));
}

#[test]
fn gate_precedes_retained_route_and_uses_only_fixture_pwd_and_project() {
    let mut f = Fixture::new();
    f.schema();
    f.config = with(f.config, "cwd", "/");
    f.save();
    silent(f.run("claude-code", "session-start", event(&f.root, "startup")));
    fs::remove_file(f.file.with_file_name("launched")).unwrap();
    // Even an eligible preflight cannot launch after a cross-harness
    // Open refusal. Use a distinct session for the successful Codex start.
    let debt = f.debt("main").unwrap();
    silent(f.run("codex", "session-start", event(&f.root, "startup")));
    assert!(!f.marker("launched") && f.debt("main") == Some(debt));
    let codex = |source| with(event(&f.root, source), "session_id", "x");
    silent(f.run("codex", "session-start", codex("startup")));
    fs::remove_file(f.file.with_file_name("launched")).unwrap();
    f.config = with(
        f.config,
        "env",
        object! {"CLAUDE_PROJECT_DIR"=>f.root.to_str().unwrap()},
    );
    f.save();
    silent(f.run("codex", "post-tool-use", codex("")));
    assert!(!f.marker("launched"));
    silent(f.run("claude-code", "post-tool-batch", event(Path::new("/"), "")));
    assert!(f.marker("launched"));
}
