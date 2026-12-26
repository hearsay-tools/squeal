//! A container that passed every check is asked one question from then on.
use super::fixture::Fixture;
use squeal_hosts::{
    container::{Batch, State},
    process::command::HostOutcome,
};

pub(super) fn batch(f: &Fixture) -> Batch {
    let logs = f.root().join("logs");
    Batch::new("tool", logs.join("out"), logs.join("err"), 3000)
}
/// The Docker commands since the last call.
pub(super) fn since(f: &Fixture) -> Vec<String> {
    let calls = f.read("calls");
    f.write("calls", "");
    let first = |l: &str| l.split(' ').next().unwrap_or_default().to_owned();
    // The wrapper of a payload has lines of its own.
    let known = ["version", "image", "inspect", "ps", "run", "rm", "exec"];
    let lines = calls.lines().map(first);
    lines.filter(|c| known.contains(&c.as_str())).collect()
}
const FULL: [&str; 6] = ["version", "image", "ps", "inspect", "exec", "exec"];

#[test]
fn the_second_command_asks_once() {
    let f = Fixture::new();
    f.allow(true);
    let mut r = f.runner();
    let first = r.preflight("tool").unwrap();
    since(&f);
    let second = r.preflight("tool").unwrap();
    // Its first answer opens the shell that the later ones come from.
    assert_eq!(since(&f), ["exec", "inspect"]);
    assert_eq!(first.key.descriptor, second.key.descriptor);
    assert_eq!(first.image, second.image);
    let ran = r.run_batch(&batch(&f), None).unwrap();
    assert_eq!(ran.outcome, HostOutcome::Pass);
    assert_eq!(since(&f), ["inspect", "exec"]);
    // Whether another command exists there is not known.
    r.preflight("other").unwrap();
    assert_eq!(since(&f), FULL);
}

#[test]
fn another_start_state_or_answer_is_checked_in_full() {
    // The last one: the target's image has the name of a container.
    for change in ["started", "paused", "exited", "namesake"] {
        let f = Fixture::new();
        f.allow(true);
        let mut r = f.runner();
        r.preflight("tool").unwrap();
        r.preflight("tool").unwrap();
        since(&f);
        match change {
            "started" | "namesake" => f.write(change, "two\n"),
            state => f.write("live", &f.read("live").replace("running", state)),
        }
        r.preflight("tool").unwrap();
        let calls = since(&f);
        assert_eq!(
            calls[..4],
            ["inspect", "version", "image", "ps"],
            "{change}"
        );
        let made = calls.contains(&"run".to_owned());
        assert_eq!(made, matches!(change, "paused" | "exited"), "{change}");
    }
}

#[test]
fn a_container_that_is_gone_is_made_again() {
    let f = Fixture::new();
    f.allow(true);
    let mut r = f.runner();
    r.preflight("tool").unwrap();
    std::fs::remove_file(f.root().join("live")).unwrap();
    since(&f);
    assert_eq!(
        r.run_batch(&batch(&f), None).unwrap().outcome,
        HostOutcome::Pass
    );
    assert!(since(&f).contains(&"run".to_owned()));
}

/// The container keeps the worktree that it mounted, also when another one
/// takes its place on the host.
#[test]
fn a_worktree_that_was_replaced_is_checked_in_full() {
    let f = Fixture::new();
    f.allow(true);
    let mut r = f.runner();
    r.preflight("tool").unwrap();
    f.write("mismatch", "");
    r.preflight("tool").unwrap();
    let root = f.root().to_owned();
    let aside = root.with_extension("aside");
    std::fs::rename(&root, &aside).unwrap();
    std::fs::create_dir(&root).unwrap();
    for entry in std::fs::read_dir(&aside).unwrap() {
        let entry = entry.unwrap();
        std::fs::rename(entry.path(), root.join(entry.file_name())).unwrap();
    }
    std::fs::remove_dir(&aside).unwrap();
    let e = r.preflight("tool").unwrap_err();
    assert_eq!(e.state, State::MountMismatch, "{e:?}");
}

#[test]
fn an_image_that_moved_is_not_run_in() {
    let f = Fixture::new();
    f.allow(true);
    let mut r = f.runner();
    r.preflight("tool").unwrap();
    f.write("rebuilt", "");
    let e = r.run_batch(&batch(&f), None).unwrap_err();
    assert_eq!(e.state, State::Rekey);
    assert!(!f.root().join("logs/out").exists());
}

/// `docker exec` can install a package in a container that runs (027 D7).
#[test]
fn the_key_is_of_this_moment() {
    let f = Fixture::new();
    f.allow(true);
    f.write(
        "squeal.config.json",
        r#"{"containers":{"backend":{"image":"demo","workdir":"/app","dockerfileInputs":["Dockerfile"]}}}"#,
    );
    f.write("Dockerfile", "one");
    let mut r = f.runner();
    let first = r.preflight("tool").unwrap().key.descriptor;
    since(&f);
    f.write("Dockerfile", "two");
    let second = r.preflight("tool").unwrap().key.descriptor;
    assert_eq!(first["packages"], second["packages"]);
    assert_ne!(first["dockerfileInputs"], second["dockerfileInputs"]);
    f.write("installed", "libpq=16\n");
    let e = r.run_batch(&batch(&f), None).unwrap_err();
    assert_eq!(e.state, State::Rekey);
    let third = r.preflight("tool").unwrap().key.descriptor;
    assert_ne!(second["packages"], third["packages"]);
    // One look each, and one shell for all questions about the packages.
    assert_eq!(since(&f), ["exec", "inspect", "inspect", "inspect"]);
}
