use super::*;
use squeal_json::{Value, parse};
use std::os::unix::fs::PermissionsExt;

const TS: &str = "#!/bin/sh\n# squeal-launcher format 10\necho 'TS'\n";
const OWNED: &str = "state/squeal/installed";
const PREVIOUS: &str = "native/previous.json";

fn install(home: &Path, ts: bool) {
    if ts {
        let path = home.join("bin/squeal");
        fs::write(&path, TS).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o751)).unwrap();
    }
    fixture::release(home, "0.2.0-beta.104");
    ok(isolated(home, "sh").arg(root().join("install.sh")).args([
        "--prerelease",
        "--yes",
        "--antigravity",
    ]));
}
fn records(home: &Path) -> Vec<Value> {
    fs::read_to_string(home.join(OWNED))
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("native "))
        .map(|json| parse(json).unwrap())
        .collect()
}
fn rollback(home: &Path) {
    let report = ok(isolated(home, BIN).args(["update", "--rollback", "--yes"]));
    assert!(
        report.ends_with("Restart open harness sessions.\n"),
        "{report}"
    );
    let path = home.join("bin/squeal");
    assert_eq!(fs::read_to_string(&path).unwrap(), TS);
    assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o751);
    assert!(!home.join("native/current").is_symlink());
    assert!(!home.join(PREVIOUS).exists());
    assert!(
        records(home)
            .iter()
            .all(|r| r["files"].as_array().is_some())
    );
    assert!(!home.join("native/hooks/antigravity").exists());
}
#[test]
fn restores_shell_install_directly() {
    let tmp = temp();
    install(tmp.path(), true);
    rollback(tmp.path());
}
#[test]
fn upgrades_shell_install_and_preserves_backup() {
    let tmp = temp();
    let home = tmp.path();
    install(home, true);
    fixture::release(home, "0.2.0");
    ok(isolated(home, BIN).args(["update", "--yes"]));
    let owned = records(home);
    let current = owned
        .iter()
        .find(|r| r["path"].as_str() == home.join("native/current").to_str())
        .unwrap();
    assert_eq!(current["value"]["target"], "versions/0.2.0");
    assert_eq!(
        home.join(PREVIOUS).metadata().unwrap().permissions().mode() & 0o777,
        0o600
    );
    let output = ok(isolated(home, BIN).args(["update", "--rollback"]));
    assert!(output.contains("Activated 0.2.0-beta.104"));
    assert_eq!(
        ok(isolated(home, home.join("bin/squeal")).arg("--version")),
        "0.2.0-beta.104\n"
    );
    rollback(home);
}
#[test]
fn migrates_legacy_shell_records_on_upgrade() {
    let tmp = temp();
    let home = tmp.path();
    install(home, true);
    if home.join(PREVIOUS).exists() {
        fs::remove_file(home.join(PREVIOUS)).unwrap();
    }
    fixture::release(home, "0.2.0");
    ok(isolated(home, BIN).args(["update", "--yes"]));
    let output = ok(isolated(home, BIN).args(["update", "--rollback"]));
    assert!(output.contains("Activated 0.2.0-beta.104"));
    assert_eq!(
        ok(isolated(home, home.join("bin/squeal")).arg("--version")),
        "0.2.0-beta.104\n"
    );
    rollback(home);
}
#[test]
fn native_only_shell_install_is_not_a_ts_backup() {
    let tmp = temp();
    let home = tmp.path();
    install(home, false);
    let out = isolated(home, BIN)
        .args(["update", "--rollback", "--yes"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("no TypeScript launcher backup to restore")
    );
    assert!(home.join("native/current").is_symlink());
}

#[test]
fn legacy_records_never_authorize_overwriting_a_later_edit() {
    let tmp = temp();
    let home = tmp.path();
    install(home, true);
    if home.join(PREVIOUS).exists() {
        fs::remove_file(home.join(PREVIOUS)).unwrap();
    }
    let launcher = home.join("bin/squeal");
    let edited = "# squeal-launcher format 11\n# user modification\n";
    fs::write(&launcher, edited).unwrap();
    let state = fs::read(home.join(OWNED)).unwrap();
    fixture::release(home, "0.2.0");
    for args in [&["update", "--yes"][..], &["update", "--rollback", "--yes"]] {
        let out = isolated(home, BIN).args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert_eq!(fs::read_to_string(&launcher).unwrap(), edited);
        assert_eq!(fs::read(home.join(OWNED)).unwrap(), state);
        assert!(!home.join(PREVIOUS).exists());
    }
}

#[test]
fn shell_can_roll_back_a_rust_upgrade() {
    let tmp = temp();
    let home = tmp.path();
    install(home, true);
    fixture::release(home, "0.2.0");
    ok(isolated(home, BIN).args(["update", "--yes"]));
    let report = ok(isolated(home, "sh")
        .arg(root().join("install.sh"))
        .args(["--rollback", "--yes"]));
    assert!(
        report.ends_with("Restart open harness sessions.\n"),
        "{report}"
    );
    assert_eq!(fs::read_to_string(home.join("bin/squeal")).unwrap(), TS);
    assert!(!home.join("native/current").is_symlink());
}

#[test]
fn shell_repair_also_ends_with_the_restart_notice() {
    let tmp = temp();
    let home = tmp.path();
    install(home, true);
    let hook = home.join("interrupt.cjs");
    fs::write(
        &hook,
        r#"
const fs = require('node:fs'), unlink = fs.unlinkSync;
fs.unlinkSync = path => {
  if (path.endsWith('/native/pending.json')) process.exit(75);
  return unlink(path);
};
"#,
    )
    .unwrap();
    let rollback = || {
        let mut cmd = isolated(home, "sh");
        cmd.arg(root().join("install.sh"))
            .args(["--rollback", "--yes"]);
        cmd
    };
    let interrupted = rollback()
        .env("NODE_OPTIONS", format!("--require={}", hook.display()))
        .output()
        .unwrap();
    assert_eq!(interrupted.status.code(), Some(75), "{interrupted:?}");
    assert!(!home.join("native/current").is_symlink());
    let report = ok(&mut rollback());
    assert!(report.contains("Repaired"), "{report}");
    assert!(
        report.ends_with("Restart open harness sessions.\n"),
        "{report}"
    );
}

#[test]
fn a_beta_without_an_inventory_is_not_permission_to_restore_older_launchers() {
    let tmp = temp();
    let home = tmp.path();
    install(home, true);
    fixture::release(home, "0.2.0");
    ok(isolated(home, BIN).args(["update", "--yes"]));
    // Published beta updaters do not write a target. Without the installer's
    // inventory there is no recorded hash for the beta that is still there.
    fs::remove_file(home.join("native/rollback-target")).unwrap();
    fs::remove_file(home.join(OWNED)).unwrap();
    let out = isolated(home, BIN)
        .args(["update", "--rollback", "--check"])
        .output()
        .unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot identify the previous beta"));
    assert_eq!(
        home.join("native/current").read_link().unwrap(),
        Path::new("versions/0.2.0")
    );
}

// A released beta's updater does not know rollback-target and rollback-pin,
// so both stay as the rollback to that beta left them.
#[test]
fn a_beta_that_writes_no_target_is_rolled_back_to_each_time() {
    let tmp = temp();
    let home = tmp.path();
    install(home, false);
    let update = |args: &[&str]| {
        let mut cmd = isolated(home, BIN);
        cmd.arg("update").args(args).output().unwrap()
    };
    let beta_updates_to = |version: &str| {
        let records = ["target", "pin"].map(|n| home.join(format!("native/rollback-{n}")));
        let left = records.each_ref().map(|path| fs::read(path).ok());
        fixture::release(home, version);
        let out = update(&["--yes", "--version", version]);
        assert!(out.status.success(), "{out:?}");
        for (path, bytes) in records.iter().zip(left) {
            match bytes {
                Some(bytes) => fs::write(path, bytes).unwrap(),
                None => drop(fs::remove_file(path)),
            }
        }
    };
    let refused = |why: &str| {
        let before = home.join("native/current").read_link().unwrap();
        let out = update(&["--rollback", "--yes"]);
        assert!(!out.status.success(), "{out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(why),
            "{out:?}"
        );
        assert_eq!(home.join("native/current").read_link().unwrap(), before);
    };
    for round in 1..=3 {
        beta_updates_to("0.2.0");
        let out = update(&["--rollback", "--yes"]);
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            text.contains("Activated 0.2.0-beta.104"),
            "{round}: {out:?}"
        );
        refused("no TypeScript launcher backup");
    }
    beta_updates_to("0.2.0");
    let program = home.join("native/versions/0.2.0-beta.104/bin/squeal");
    let bytes = fs::read(&program).unwrap();
    fs::write(&program, "changed").unwrap();
    refused("");
    fs::write(&program, bytes).unwrap();
    assert!(update(&["--rollback", "--yes"]).status.success());
    // That beta went to another one first: the record names the wrong one.
    beta_updates_to("0.2.0-beta.105");
    beta_updates_to("0.2.0");
    refused(
        "another beta was installed since the last rollback. To go back to one that you choose",
    );
}
