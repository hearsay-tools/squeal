//! A personal settings file Rust refuses to read (a FIFO, a device) starts no
//! command and leaves no mark or lock; the same command runs once a regular
//! file takes its place.
use super::fixture::{Home, slots, within};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    process::{Command, Stdio},
    time::Duration,
};

#[test]
fn special_settings_start_nothing_and_leave_no_mark_or_lock() {
    for kind in ["fifo", "device"] {
        let home = Home::new();
        if kind == "fifo" {
            assert!(
                Command::new("mkfifo")
                    .arg(home.config())
                    .status()
                    .unwrap()
                    .success()
            );
        } else {
            symlink("/dev/null", home.config()).unwrap();
        }
        for name in ["hold", "exec"] {
            let child = home
                .rust()
                .args([name, "--", "touch", "ran"])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let out = within(child, Duration::from_secs(10))
                .unwrap_or_else(|| panic!("{kind} {name}: still waiting on the settings"));
            assert_eq!(out.status.code(), Some(125), "{kind} {name}: {out:?}");
            let err = String::from_utf8_lossy(&out.stderr);
            // The command is named as given (argv joined), never through a shell.
            let refused = format!(
                "squeal {name}: `touch ran` did not start: personal settings file {} is ",
                home.config().display()
            );
            assert!(
                err.lines().last().unwrap().starts_with(&refused),
                "{kind} {name}: {err}"
            );
            assert!(!home.path().join("ran").exists(), "{kind} {name}");
            assert!(!home.pool().exists(), "{kind} {name}: pool touched");
        }
        // Control: the same commands in the same HOME run once the file is
        // regular, so the checks above see a refusal, not a command that
        // could not run here.
        fs::remove_file(home.config()).unwrap();
        home.write(r#"{"capacity":{"hostSlots":2.0}}"#);
        for name in ["hold", "exec"] {
            let out = home
                .rust()
                .args([name, "--", "touch", name])
                .output()
                .unwrap();
            assert_eq!(out.status.code(), Some(0), "{kind} {name}: {out:?}");
            assert!(home.path().join(name).exists(), "{kind} {name}");
            if name == "exec" {
                assert_eq!(slots(&out), 2.min(super::fixture::cpus()), "{kind}");
            }
        }
        assert!(home.pool().exists(), "{kind}: exec took a permit");
        home.assert_released();
    }
}

/// 032-713: a runner made the deleted folder again with the mode of its umask.
#[test]
fn a_pool_folder_that_only_we_could_write_is_made_private_and_used() {
    let home = Home::new();
    home.write(r#"{"capacity":{"hostSlots":2.0}}"#);
    let pool = home.pool();
    fs::create_dir_all(&pool).unwrap();
    // A new folder gets our group on Linux, and that of its parent on macOS.
    let id = Command::new("id").arg("-g").output().unwrap();
    let group = String::from_utf8(id.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    std::os::unix::fs::chown(&pool, None, Some(group)).unwrap();
    let mode = |bits| fs::set_permissions(&pool, fs::Permissions::from_mode(bits)).unwrap();
    for (bits, code) in [(0o755, 0), (0o775, 0), (0o777, 125)] {
        mode(bits);
        let out = home.rust().args(["exec", "--", "true"]).output().unwrap();
        assert_eq!(out.status.code(), Some(code), "{bits:o}: {out:?}");
        let now = pool.metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(now, if code == 0 { 0o700 } else { bits });
    }
    mode(0o700);
}
