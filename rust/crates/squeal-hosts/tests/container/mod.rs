use squeal_hosts::container::{MANAGED_LABEL, guarded};

#[test]
fn docker_options_are_not_the_payload() {
    assert_eq!(MANAGED_LABEL, "org.squeal.managed");
    for subcommand in [
        "build", "pull", "push", "compose", "builder", "buildx", "system",
    ] {
        assert!(guarded(subcommand, &[], &[]).is_err());
    }
    for flag in [
        "--privileged",
        "-v",
        "-v/a:/b",
        "--volume=x",
        "--volumes-from=x",
        "--mount=type=volume",
        "--pull=always",
        "compose",
    ] {
        assert!(guarded("exec", &[flag], &["id", "ls"]).is_err(), "{flag}");
    }
    assert_eq!(
        guarded("exec", &["--interactive"], &["id", "tool", "-v"]).unwrap(),
        ["exec", "--interactive", "id", "tool", "-v"]
    );
}

#[test]
fn only_pinned_unprivileged_bind_runs() {
    let opts = [
        "--init",
        "--pull=never",
        "--user=42:6",
        "--mount=type=bind,source=/a,target=/a",
        "--label=org.squeal.managed=true",
    ];
    for (command, args) in [
        ("version", vec![]),
        ("image inspect", vec!["--", "tag"]),
        ("ps", vec![]),
        ("inspect", vec!["--", "id", "tag"]),
        ("rm", vec!["--", "id"]),
    ] {
        guarded(command, &[], &args).unwrap();
    }
    for args in [vec!["--", "id"], vec!["id", "tag"], vec!["--", "", "tag"]] {
        assert!(guarded("inspect", &[], &args).is_err(), "{args:?}");
    }
    let run = |options: &[&str]| guarded("run", options, &["sha256:abc", "infinity"]);
    run(&opts).unwrap();
    for i in 0..opts.len() {
        let mut missing = opts.to_vec();
        missing.remove(i);
        assert!(run(&missing).is_err());
    }
    for extra in [
        "--init=false",
        "--user=root",
        "-vhost",
        "--label=org.squeal.managed=false",
        "--privileged=true",
        "--pull=always",
    ] {
        let mut bad = opts.to_vec();
        bad.push(extra);
        assert!(run(&bad).is_err());
    }
    assert!(guarded("exec", &[], &["--privileged", "id"]).is_err());
}

mod consent;
mod execution;
mod fixture;
mod key;
mod lifecycle;
mod open;
mod shell;
mod verified;
