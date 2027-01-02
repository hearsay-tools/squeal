//! 032-1152: a second Claude profile and settings another program saved again.
mod lossless;
mod options;
#[cfg(target_os = "linux")]
mod restart;
use super::*;
use squeal_json::{parse, to_string};
use std::os::unix::fs::symlink;

const TS: &str = "#!/bin/sh\n# squeal-launcher format 10\necho old\n";
const PI: &str = ".pi/agent/settings.json";
const OC: &str = ".config/opencode/opencode.json";
const BETA: &str = "0.2.0-beta.268";

fn write(home: &Path, path: &str, text: &str) {
    let path = home.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
fn machine() -> tempfile::TempDir {
    let tmp = tempfile::tempdir_in(fs::canonicalize(std::env::temp_dir()).unwrap()).unwrap();
    let home = tmp.path();
    for name in ["run", "tmp", "bin"] {
        fs::create_dir(home.join(name)).unwrap();
    }
    fixture::release(home, BETA);
    write(home, "bin/squeal", TS);
    write(home, "data/squeal/pi/old/dist/cli/squeal.mjs", "");
    fs::create_dir_all(home.join("data/squeal/opencode")).unwrap();
    write(
        home,
        PI,
        concat!(r#"{"packages":["../../data/squeal/pi/old","other"]}"#, "\n"),
    );
    write(home, OC, r#"{"plugin":["other"]}"#);
    tmp
}
fn cmd(home: &Path, shell: bool) -> Command {
    if shell {
        let mut cmd = isolated(home, "sh");
        cmd.arg(root().join("install.sh"));
        cmd
    } else {
        let mut cmd = isolated(home, BIN);
        cmd.arg("update");
        cmd
    }
}
fn install(home: &Path, shell: bool) {
    switch(home, shell, BETA);
}
fn switch(home: &Path, shell: bool, version: &str) {
    let mut c = cmd(home, shell);
    if shell {
        c.args(["--pi", "--opencode", "--claude"]);
    }
    ok(c.args(["--yes", "--version", version]));
}

#[test]
fn shared_claude_plugin_folder_is_switched_once_and_outside_entries_skipped() {
    for shell in [false, true] {
        let tmp = machine();
        let h = tmp.path();
        write(h, "other/plugins/custom/bin/squeal", TS);
        write(h, "outside/bin/squeal", TS);
        fs::create_dir(h.join("claude")).unwrap();
        symlink("../other/plugins", h.join("claude/plugins")).unwrap();
        let entries = ["other/plugins/custom", "claude/plugins/custom", "outside"]
            .map(|p| squeal_json::object! {"installPath"=>h.join(p).to_str().unwrap()});
        write(
            h,
            "other/plugins/installed_plugins.json",
            &to_string(&squeal_json::object! {
                "plugins"=>squeal_json::object!{"squeal@hearsay"=>entries.to_vec()}
            }),
        );
        install(h, shell);
        let file = h.join("other/plugins/custom/bin/squeal");
        assert!(fs::read_to_string(&file).unwrap().contains("format 11"));
        assert_eq!(
            fs::read_to_string(h.join("outside/bin/squeal")).unwrap(),
            TS
        );
        ok(cmd(h, !shell).args(["--rollback", "--yes"]));
        assert_eq!(fs::read_to_string(file).unwrap(), TS);
    }
}

fn edited(first: bool, upgrade: Option<bool>, last: bool, action: &str) {
    let tmp = machine();
    let h = tmp.path();
    install(h, first);
    let read = |p: &str| fs::read_to_string(h.join(p)).unwrap();
    // Pi saved the same JSON without its trailing newline.
    assert!(read(PI).ends_with('\n'));
    write(h, PI, read(PI).trim_end());
    if let Some(shell) = upgrade {
        fixture::release(h, "0.2.0-beta.105");
        switch(h, shell, "0.2.0-beta.105");
    }
    for p in [PI, OC, "claude/settings.json"] {
        if !h.join(p).exists() {
            continue;
        }
        let text = read(p).replacen('{', "{\"mine\":42,", 1);
        write(h, p, &text);
    }
    ok(cmd(h, last).args([action, "--yes"]));
    for p in [PI, OC, "claude/settings.json"] {
        if p.starts_with("claude") && !first && upgrade != Some(true) {
            continue;
        }
        let doc = parse(&read(p)).unwrap();
        assert_eq!(doc["mine"], 42, "{p}");
        match p {
            PI => assert_eq!(
                doc["packages"],
                squeal_json::array!["../../data/squeal/pi/old", "other"]
            ),
            OC => assert_eq!(doc["plugin"], squeal_json::array!["other"]),
            _ => assert!(doc.get("hooks").is_none()),
        }
    }
}
#[test]
fn rust_rolls_back_after_pi_saves_again() {
    edited(false, None, false, "--rollback");
}
#[test]
fn shell_rolls_back_after_pi_saves_again() {
    edited(true, None, true, "--rollback");
}
#[test]
fn rust_upgrades_shell_then_shell_uninstalls() {
    edited(true, Some(false), true, "--uninstall");
}
#[test]
fn shell_upgrades_rust_then_rust_rolls_back() {
    edited(false, Some(true), false, "--rollback");
}
#[test]
fn user_removal_is_not_undone() {
    for shell in [false, true] {
        let tmp = machine();
        let h = tmp.path();
        install(h, shell);
        for p in [PI, OC, "claude/settings.json"] {
            write(h, p, r#"{"mine":42}"#);
        }
        install(h, shell);
        ok(cmd(h, !shell).args(["--rollback", "--yes"]));
        for p in [PI, OC, "claude/settings.json"] {
            assert_eq!(fs::read_to_string(h.join(p)).unwrap(), r#"{"mine":42}"#);
        }
    }
}
#[test]
fn check_names_an_invalid_config_or_modified_owned_file_without_writing() {
    let tmp = machine();
    let h = tmp.path();
    install(h, false);
    for path in [PI, "bin/squeal"] {
        let before = fs::read(h.join(path)).unwrap();
        write(h, path, "invalid");
        for option in ["--check", "--yes"] {
            let out = cmd(h, false)
                .args([option, "--version", BETA])
                .output()
                .unwrap();
            assert!(
                String::from_utf8_lossy(&out.stderr).contains(path),
                "{out:?}"
            );
            assert_eq!(fs::read_to_string(h.join(path)).unwrap(), "invalid");
        }
        fs::write(h.join(path), before).unwrap();
    }
}

#[test]
fn invalid_settings_block_every_switch_by_name() {
    for first in [false, true] {
        let tmp = machine();
        let h = tmp.path();
        install(h, first);
        write(h, PI, "invalid JSON");
        for shell in [false, true] {
            for args in [
                ["--yes", "--version", BETA].as_slice(),
                &["--yes", "--rollback"],
            ] {
                let out = cmd(h, shell).args(args).output().unwrap();
                assert!(
                    !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(PI),
                    "{out:?}"
                );
                assert!(h.join("native/current").is_symlink());
            }
        }
        assert_eq!(fs::read_to_string(h.join(PI)).unwrap(), "invalid JSON");
    }
}

#[test]
#[cfg(debug_assertions)]
fn changed_settings_survive_an_interrupted_rollback_and_recovery() {
    for shell in [false, true] {
        let tmp = machine();
        let h = tmp.path();
        install(h, false);
        let mine = fs::read_to_string(h.join(OC))
            .unwrap()
            .replacen('{', "{\"mine\":7,", 1);
        write(h, OC, &mine);
        let out = cmd(h, false)
            .env("SQUEAL_TEST_CRASH_AT", "1")
            .args(["--rollback", "--yes"])
            .output()
            .unwrap();
        assert!(
            !out.status.success() && h.join("native/pending.json").exists(),
            "{out:?}"
        );
        let text = fs::read_to_string(h.join(OC)).unwrap().replace("7,", "9,");
        assert!(text.contains("\"mine\":9"));
        write(h, OC, &text);
        ok(cmd(h, shell).args(["--rollback", "--yes"]));
        assert_eq!(fs::read_to_string(h.join(OC)).unwrap(), text);
        assert!(!h.join("native/pending.json").exists());
    }
}
