use super::fixture::Fixture;
use squeal_hosts::container::{ConsentSettings, State};
use squeal_json::{object, to_string};

#[test]
fn no_docker_until_enabled_for_this_target() {
    let f = Fixture::new();
    let mut runner = f.runner();
    for enabled in [None, Some(false)] {
        if let Some(ok) = enabled {
            f.allow(ok)
        }
        let refusal = runner.preflight("tool").unwrap_err();
        assert_eq!(refusal.state, State::Unconsented);
        assert_eq!(
            refusal.note,
            format!(
                "project \"unit\" runs in container target \"backend\", which this machine has not allowed: its files stay unknown. Run `squeal setup --allow-container backend` to allow it in {}/user/squeal/containers.json. Allowing it lets Squeal run docker, and access to the Docker socket is root-equivalent on this host.",
                f.root().display()
            )
        );
    }
    f.write("user/squeal/containers.json", &to_string(&object!{"allow"=>object!{f.root().to_str().unwrap()=>object!{"enabled"=>true,"targets"=>vec!["other"]}}}));
    assert_eq!(
        runner.preflight("tool").unwrap_err().state,
        State::Unconsented
    );
    f.allow(true);
    f.policy("{composeProject}-app", "dev");
    assert_eq!(
        runner.preflight("tool").unwrap_err().note,
        "container backend: image \"{composeProject}-app\" needs \"composeProject\" in containers.json, which this repository's entry does not set"
    );
    f.write("squeal.config.json", "{}");
    assert_eq!(
        runner.preflight("tool").unwrap_err().note,
        "container backend: no longer declared in squeal.config.json"
    );
    assert!(!f.root().join("calls").exists());
}

#[test]
fn remote_allow_with_bad_sibling_then_root_denial_wins() {
    let f = Fixture::new();
    f.write("git/config", "[remote \"origin\"]\n URL = \"repo:url\"\n");
    f.write("user/squeal/containers.json", r#"{"allow":{"invalid":{"typo":true},"repo:url":{"enabled":true,"targets":["backend"],"composeProject":"example","networkOverride":"{composeProject}_default"}}}"#);
    let settings = ConsentSettings::load(&f.env);
    assert_eq!(
        settings.problems,
        ["\"allow[invalid]\" has unknown key \"typo\"; it is left out"]
    );
    f.policy("{composeProject}-app", "dev");
    let mut runner = f.runner();
    runner.preflight("tool").unwrap();
    let calls = f.read("calls");
    assert!(calls.contains("-- example-app") && calls.contains("--network=example_default"));
    f.write("user/squeal/containers.json", &to_string(&object!{"allow"=>object!{"repo:url"=>object!{"enabled"=>true,"targets"=>"all"}, f.root().to_str().unwrap()=>object!{"enabled"=>false,"targets"=>"all"}}}));
    assert_eq!(
        runner.preflight("tool").unwrap_err().state,
        State::Unconsented
    );
    let after = f.read("calls");
    assert!(
        after[calls.len()..]
            .lines()
            .all(|l| l.starts_with("ps ") || l.starts_with("rm "))
    );
    assert!(!f.root().join("live").exists());
}

#[test]
fn malformed_consent_keeps_the_diagnostic_and_never_grants_access() {
    let f = Fixture::new();
    let path = "user/squeal/containers.json";
    for (text, problem) in [
        ("[]", "must be a JSON object, got an array"),
        (
            r#"{"allow":true}"#,
            "\"allow\" must be an object from repository root path or remote URL to a consent, got true",
        ),
        (
            r#"{"allow":{"a":{"enabled":true,"targets":"all","networkOverride":"-v"}}}"#,
            "\"allow[a]\" \"networkOverride\" must be a name with no space, control character or leading \"-\"; it is left out",
        ),
    ] {
        f.write(path, text);
        let error = f.runner().preflight("tool").unwrap_err();
        assert!(
            error.note.ends_with(&format!(
                "({}/{}: {problem}; the defaults apply in their place)",
                f.root().display(),
                path
            )),
            "{}",
            error.note
        );
        assert!(!f.root().join("calls").exists());
    }
}

const STALE: &str = "beef\tother\texited\twork1234\tbackend.process.unit\told\t\told\n";

#[test]
fn revocation_stops_stale_cleanup_at_each_docker_boundary() {
    for (flag, expected) in [
        ("revoke-list", &["ps"][..]),
        ("revoke-id", &["ps", "ps"]),
        ("revoke-rm", &["ps", "ps", "rm"]),
    ] {
        let f = Fixture::new();
        f.allow(true);
        f.write("stale", STALE);
        f.write(flag, "");
        let refusal = f.runner().preflight("tool").unwrap_err();
        assert_eq!(refusal.state, State::Unconsented);
        let calls = f.read("calls");
        let commands: Vec<_> = calls
            .lines()
            .skip_while(|l| !l.starts_with("ps "))
            .map(|l| l.split_whitespace().next().unwrap())
            .collect();
        assert_eq!(commands, expected, "{flag}: {calls}");
        assert_eq!(f.root().join("stale").exists(), flag != "revoke-rm");
    }
}

#[test]
fn revocation_during_listing_tears_down_only_the_owned_container() {
    let f = Fixture::new();
    f.allow(true);
    let mut runner = f.runner();
    let live = runner.preflight("tool").unwrap();
    f.write("stale", STALE);
    f.write("revoke-list", "");
    f.write("calls", "");
    // Only a container that is checked in full is listed again.
    f.write("started", "two\n");
    assert_eq!(
        runner.preflight("tool").unwrap_err().state,
        State::Unconsented
    );
    drop(runner);
    let calls = f.read("calls");
    let cleanup: Vec<_> = calls
        .lines()
        .skip_while(|l| !l.starts_with("ps "))
        .skip(1)
        .collect();
    assert_eq!(cleanup.len(), 2, "{calls}");
    assert!(
        cleanup[0].starts_with("ps ") && cleanup[0].contains(&format!("--filter=id={}", live.id))
    );
    assert_eq!(cleanup[1], format!("rm --force -- {}", live.id));
    assert!(!f.root().join("live").exists());
    assert_eq!(f.read("stale"), STALE);
}

#[test]
fn matching_pid_and_stamp_do_not_grant_teardown_after_revocation() {
    let f = Fixture::new();
    f.allow(true);
    let mut owner = f.runner();
    owner.preflight("tool").unwrap();
    f.write("revoke-list", "");
    f.write("calls", "");
    assert_eq!(
        f.runner().preflight("tool").unwrap_err().state,
        State::Unconsented
    );
    let calls = f.read("calls");
    assert!(!calls.contains("--filter=id=") && !calls.contains("rm "));
    assert!(f.root().join("live").exists());
    owner.close().unwrap();
    assert!(!f.root().join("live").exists());
}
