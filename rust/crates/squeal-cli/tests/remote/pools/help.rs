use super::User;

// The TypeScript help literal has no escapes or substitutions. Compare the
// binary's bytes directly, including indentation and the trailing newline.
fn help() -> &'static str {
    include_str!("../../../../../../src/cli/main.ts")
        .split_once("const HELP = `")
        .unwrap()
        .1
        .split_once('`')
        .unwrap()
        .0
}

#[test]
fn top_level_names_pools_but_not_the_hidden_alias_or_tunnel() {
    let user = User::new();
    // 032-346: only the native cutover replaces a TS help entry. Pin its
    // exact bytes independently; everything around it must still match TS.
    let ts = help();
    let start = ts.find("  squeal update ").unwrap();
    let end = ts.find("  squeal codex-runtime ensure ").unwrap();
    let native = "  squeal update [--yes] [--version <tag>] [--prerelease] [--check] [--rollback]
                [--source <url-or-dir>]
                                List and stop all Squeal daemons, then switch to a
                                verified native bundle, or restore TypeScript.
                                --check reports only; scripts must pass --yes.
";
    let expected = [&ts[..start], native, &ts[end..]].concat();
    for args in [&["--help"][..], &["-h"], &["help"], &[]] {
        let (out, err) = user.run(args, 0);
        assert_eq!(out, expected);
        assert!(out.contains("squeal pools list [--json]"));
        assert!(!out.contains("squeal remote"));
        assert!(err.is_empty());
    }
}

fn assert_pools_help(name: &str) {
    let user = User::new();
    let full = help();
    let entries =
        &full[full.find("  squeal pools list").unwrap()..full.find("  squeal remove").unwrap()];
    for args in [
        &[name, "--help"][..],
        &[name, "-h"],
        &[name, "list", "--json", "--help"],
        &[name, "sleep", "--help"],
        &[name, "sleep", "-h"],
        &[name, "sleep", "-h", "--"],
        &[name, "prune", "--dry-run", "--help"],
        &[name, "bad", "--help"],
    ] {
        // WorktreeEnv rejects a relative HOME. Help must return before registration.
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_squeal"))
            .env_clear()
            .current_dir(&user.home)
            .env("HOME", "relative")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        assert_eq!(output.stdout, format!("Usage:\n{entries}").as_bytes());
        assert!(output.stderr.is_empty(), "{args:?}: {output:?}");
    }
}

#[test]
fn pools_help_precedes_subcommand_parsing() {
    assert_pools_help("pools");
}

#[test]
fn remote_help_precedes_the_deprecation_notice() {
    assert_pools_help("remote");
}

#[test]
fn hidden_tunnel_has_no_entries_and_opens_no_stream_for_help() {
    let user = User::new();
    for args in [
        &["remote-tunnel", "--help"][..],
        &["remote-tunnel", "agent37", "example", "--host", "-h"],
    ] {
        assert_eq!(user.run(args, 0), ("Usage:\n\n".into(), String::new()));
    }
}

#[test]
fn help_after_double_dash_is_not_a_help_request() {
    let user = User::new();
    let usage = "usage: squeal pools list [--json] | sleep [<worktree>] | prune [--dry-run]\n";
    for args in [
        &["pools", "list", "--", "--help"][..],
        &["remote", "--json", "--", "-h"],
    ] {
        assert_eq!(user.run(args, 2), (String::new(), usage.into()));
    }
    let (out, err) = user.run(&["remote-tunnel", "--", "--help"], 2);
    assert!(out.is_empty());
    assert_eq!(
        err,
        "usage: squeal remote-tunnel agent37 <instance-id> [--api-key-env <NAME>] [--host <host>] [--port <port>] [--proxy <url> | --proxy-env <NAME> | --no-proxy]\n"
    );
}
