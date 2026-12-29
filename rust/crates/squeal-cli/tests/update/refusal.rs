//! 032-1152: a second Claude profile and settings another program saved again.
use super::*;
use squeal_json::to_string;
use std::os::unix::fs::symlink;

const TS: &str = "#!/bin/sh\n# squeal-launcher format 10\necho old\n";
const PI: &str = ".pi/agent/settings.json";
const OC: &str = ".config/opencode/opencode.json";
const BETA: &str = "0.2.0-beta.104";

fn write(home: &Path, path: &str, text: &str) {
    let path = home.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
fn machine() -> tempfile::TempDir {
    let tmp = temp();
    let home = tmp.path();
    fixture::release(home, BETA);
    write(home, "bin/squeal", TS);
    write(home, "data/squeal/pi/old/dist/cli/squeal.mjs", "");
    fs::create_dir_all(home.join("data/squeal/opencode")).unwrap();
    write(
        home,
        PI,
        r#"{"packages":["../../data/squeal/pi/old","other"]}"#,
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
