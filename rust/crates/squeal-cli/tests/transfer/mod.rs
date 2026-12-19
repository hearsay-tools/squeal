use std::path::Path;
use std::process::Command;

fn run(root: &Path, args: &[&str], code: i32) -> (String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .env_clear()
        .env("HOME", root)
        .env("PATH", std::env::var_os("PATH").unwrap())
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn command_help_precedes_parsing_and_names_only_its_command() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let help = run(dir, &[], 0).0;
    for entry in help
        .lines()
        .filter_map(|line| line.strip_prefix("  squeal "))
    {
        let cmd = entry.split_whitespace().next().unwrap();
        if !cmd.starts_with(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        let (usage, err) = run(dir, &[cmd, "--bad", "--help"], 0);
        assert_eq!(run(dir, &[cmd, "-h"], 0), (usage.clone(), String::new()));
        assert!(err.is_empty() && usage.starts_with("Usage:\n"));
        assert!(usage.contains(&format!("  squeal {entry}\n")), "{usage}");
        if cmd == "setup" {
            let more = include_str!("../../../../../src/cli/setup/command.ts")
                .split_once("const SETUP_USAGE = `")
                .unwrap()
                .1
                .split_once('`')
                .unwrap()
                .0;
            assert!(usage.ends_with(&format!("\n{more}")));
        }
    }
    assert_eq!(
        run(dir, &["reach", "-h"], 0),
        run(dir, &["impact", "--help"], 0)
    );
    assert_eq!(
        run(dir, &["unknown", "-h"], 2),
        (
            String::new(),
            format!("squeal: unknown command \"unknown\"\n\n{help}")
        )
    );
    assert!(run(dir, &["ps", "--", "--help"], 2).0.is_empty());
}
