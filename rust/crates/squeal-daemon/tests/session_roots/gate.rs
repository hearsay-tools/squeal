use super::{Fixture, dir, fs, git, js};
use squeal_daemon::session_roots::fast_gate;
use squeal_hooks::Harness::{Antigravity, ClaudeCode, Codex};
use squeal_hooks::shell::Roots;
use std::os::unix::fs::symlink;

#[test]
fn only_the_gated_entries_use_project_then_pwd_for_claude_and_pwd_alone_for_codex() {
    let f = Fixture::new();
    let plain = dir(f.sessions.with_file_name("plain"));
    let project = js(&f.linked);
    for name in ["pre-tool-use", "post-tool-batch"] {
        assert!(!fast_gate(ClaudeCode, name, &plain, None, b""));
        assert!(fast_gate(ClaudeCode, name, &plain, Some(&project), b""));
        assert!(fast_gate(ClaudeCode, name, &f.root, Some(&js(&plain)), b""));
    }
    for name in ["pre-tool-use", "post-tool-use"] {
        assert!(!fast_gate(Codex, name, &plain, Some(&project), b""));
        assert!(fast_gate(Codex, name, &f.linked, None, b""));
    }
    for h in [ClaudeCode, Codex] {
        for name in [
            "session-start",
            "stop",
            "stop-slow",
            "user-prompt-submit",
            "session-end",
        ] {
            assert!(fast_gate(h, name, &plain, None, b""));
        }
    }
    assert_eq!(fs::read_dir(f.sessions).unwrap().count(), 0);
}

#[test]
fn config_only_at_start_or_nearest_git_root_and_no_live_marker_or_link_following() {
    let f = Fixture::new();
    let nested = dir(f.root.join("nested"));
    let mid = dir(nested.join("mid"));
    let start = dir(mid.join("start"));
    let gate = || fast_gate(Codex, "pre-tool-use", &start, None, b"");
    assert!(gate());
    git(&nested, &["init", "-q"]);
    dir(nested.join(".git/squeal"));
    fs::write(mid.join("squeal.config.json"), "{}").unwrap();
    assert!(!gate());
    let config = start.join("squeal.config.json");
    symlink(mid.join("squeal.config.json"), &config).unwrap();
    assert!(!gate());
    fs::remove_file(&config).unwrap();
    fs::write(&config, "{}").unwrap();
    assert!(gate());
    fs::rename(config, nested.join("squeal.config.json")).unwrap();
    assert!(gate());
    assert!(f.open(&start).locate(&js(&start)).is_none());
}

#[test]
fn antigravity_uses_first_literal_cwd_before_byte_4096_not_plugin_cwd_or_project() {
    let f = Fixture::new();
    let plain = dir(f.sessions.with_file_name("plain"));
    let absent = format!(r#""cwd":"{}""#, plain.display());
    let present = format!(r#""cwd":"{}""#, f.linked.display());
    assert!(fast_gate(
        Antigravity,
        "session-start",
        &f.root,
        None,
        absent.as_bytes()
    ));
    for name in ["pre-invocation", "pre-tool-use", "stop", "stop-slow"] {
        let gate = |input: &str| {
            fast_gate(
                Antigravity,
                name,
                &f.root,
                Some(&js(&f.root)),
                input.as_bytes(),
            )
        };
        assert!(!gate(&format!("{{{absent},{present}}}\n\n")));
        assert!(gate(&format!("{{{present},{absent}}}")));
        assert!(!gate(&format!(r#"{{"note":"\"cwd\":\"x\"",{absent}}}"#)));
        for unclear in [
            "",
            "{}",
            r#"{"cwd":""}"#,
            r#"{"cwd":"x\\y"}"#,
            r#"{"cwd": "x"}"#,
        ] {
            assert!(gate(unclear));
        }
        let prefix = format!(r#"{{"a":"{}","#, "é".repeat(2044));
        assert_eq!(prefix.len(), 4096);
        assert!(gate(&format!("{prefix}{absent}}}")));
        assert!(!gate(&format!("{}{absent}}}", " ".repeat(4095))));
    }
}

#[test]
fn a_gate_hit_on_nonstandard_git_layout_does_not_authorize_a_route() {
    let f = Fixture::new();
    let other = dir(f.sessions.with_file_name("other"));
    let target = dir(other.join("target"));
    fs::write(other.join(".git"), "gitdir:   target").unwrap();
    fs::write(
        target.join("commondir"),
        f.root.join(".git").to_str().unwrap(),
    )
    .unwrap();
    assert!(fast_gate(Codex, "pre-tool-use", &other, None, b""));
    assert!(f.open(&other).locate(&js(&other)).is_none());
    fs::rename(&target, other.join("hidden")).unwrap();
    symlink(other.join("hidden"), target).unwrap();
    assert!(!fast_gate(Codex, "pre-tool-use", &other, None, b""));
}

#[test]
fn missing_subdirectory_can_still_reach_the_nearest_root() {
    let f = Fixture::new();
    let missing = f.linked.join("gone/child");
    let payload = format!(r#"{{"cwd":"{}"}}"#, missing.display());
    assert!(fast_gate(
        Antigravity,
        "stop",
        &f.sessions,
        None,
        payload.as_bytes()
    ));
    assert_eq!(
        f.open(&f.root).locate(&js(&missing)).unwrap().root,
        f.linked.to_str().unwrap()
    );
}
