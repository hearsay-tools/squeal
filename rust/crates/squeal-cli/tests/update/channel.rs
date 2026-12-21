//! 032-424: a fixture that stages the real binary selects the channel of its own stamp.
//! Plain `update` means latest stable, so a prerelease stamp opts in with `--prerelease`,
//! as a user would. These refusals run without the packer, so Rust-only CI keeps them.
use super::*;
use std::process::Output;

const STAMP: &str = env!("SQUEAL_VERSION");

/// The flags a user passes to reach a release at this binary's own stamp.
pub(super) fn opt_in() -> &'static [&'static str] {
    if STAMP.contains('-') {
        &["--prerelease"]
    } else {
        &[]
    }
}

/// The other channel: refused for a release at this stamp.
fn wrong() -> &'static [&'static str] {
    if STAMP.contains('-') {
        &[]
    } else {
        &["--prerelease"]
    }
}

// A pipe containing "yes" is deliberately not equivalent to a terminal.
pub(super) fn terminal(mut cmd: Command, flags: &[&str], reply: &str) -> Output {
    let out = cmd
        .args([
            "-c",
            r#"
import os, pty, subprocess, sys
master, slave = pty.openpty()
child = subprocess.Popen([sys.argv[1], 'update', *sys.argv[3:]],stdin=slave)
os.close(slave)
os.write(master,(sys.argv[2]+'\n').encode())
sys.exit(child.wait(timeout=90))
"#,
            BIN,
            reply,
        ])
        .args(flags)
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("[y/N]"),
        "{out:?}"
    );
    out
}

fn refused(home: &Path, out: Output) {
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("channel or version mismatch"),
        "{out:?}"
    );
    assert!(!home.join("native").exists(), "{out:?}");
}

#[test]
fn a_release_at_the_stamp_installs_only_through_its_own_channel() {
    let tmp = temp();
    let home = tmp.path();
    fixture::release(home, STAMP);
    let update = |flags: &[&str]| isolated(home, BIN).args(["update"]).args(flags).output();
    refused(home, update(&[&["--yes"], wrong()].concat()).unwrap());
    refused(home, terminal(isolated(home, "python3"), wrong(), "y"));
    ok(isolated(home, BIN).args(["update", "--yes"]).args(opt_in()));
    assert_eq!(
        home.join("native/current").read_link().unwrap(),
        Path::new("versions").join(STAMP)
    );
}

#[test]
fn another_prerelease_misses_the_pin_on_either_channel() {
    let tmp = temp();
    let home = tmp.path();
    // On a prerelease stamp the pin is the stamp, so its neighbour is not.
    let other = if STAMP.contains('-') {
        format!("{STAMP}.1")
    } else {
        format!("{STAMP}-beta.1")
    };
    fixture::release(home, &other);
    for flags in [&["--prerelease"][..], &[]] {
        refused(
            home,
            isolated(home, BIN)
                .args(["update", "--yes"])
                .args(flags)
                .output()
                .unwrap(),
        );
        refused(home, terminal(isolated(home, "python3"), flags, "y"));
    }
}
