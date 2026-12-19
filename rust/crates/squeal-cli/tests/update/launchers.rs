use super::*;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

fn round_trip(entry: &str, relative: bool) {
    let tmp = temp();
    let home = tmp.path();
    let plugin = root().join("plugins/claude-code");
    let launcher = home.join(".local/bin/squeal");
    fs::create_dir_all(launcher.parent().unwrap()).unwrap();
    // The shell wrapper locates ../dist relative to $0, not its real path.
    ok(isolated(home, "cp")
        .arg("-R")
        .arg(plugin.join("dist"))
        .arg(home.join("dist")));
    symlink("../dist", home.join(".local/dist")).unwrap();
    fs::copy(plugin.join("bin/squeal"), home.join("bin/squeal")).unwrap();
    let target = if relative {
        PathBuf::from(format!("../../{entry}"))
    } else {
        home.join(entry)
    };
    symlink(&target, &launcher).unwrap();
    fixture::release(home, "0.2.0");
    let update = |args: &[&str]| {
        ok(isolated(home, BIN)
            .env_remove("SQUEAL_BIN_DIR")
            .arg("update")
            .args(args))
    };
    let check = update(&["--check"]);
    assert!(check.contains("Current: TypeScript"), "{check}");
    let version = || ok(isolated(home, &launcher).arg("--version"));
    let original = version();
    assert!(!original.trim().is_empty());
    update(&["--yes"]);
    assert_eq!(version(), "0.2.0\n");
    assert!(home.join("native/current").is_symlink());
    update(&["--rollback", "--yes"]);
    assert_eq!(launcher.read_link().unwrap(), target);
    assert_eq!(version(), original);
}

#[test]
fn restores_shipped_plugin_wrapper_link() {
    round_trip("bin/squeal", false);
}

#[test]
fn restores_shipped_plugin_wrapper_relative_link() {
    round_trip("bin/squeal", true);
}

#[test]
fn restores_shipped_cli_bundle_link() {
    round_trip("dist/cli/squeal.mjs", false);
}

#[test]
fn another_shipped_node_entry_is_not_the_cli() {
    let tmp = temp();
    let home = tmp.path();
    let ps = root().join("plugins/claude-code/dist/cli/ps.mjs");
    let launcher = home.join("bin/squeal");
    let check = || ok(isolated(home, BIN).args(["update", "--check"]));
    fs::copy(&ps, &launcher).unwrap();
    assert!(check().contains("Current: unrecognized"));
    fs::remove_file(&launcher).unwrap();
    symlink(ps, &launcher).unwrap();
    assert!(check().contains("Current: unrecognized"));
}

#[test]
fn regular_launchers_and_links_require_complete_signatures_inside_the_prefix() {
    let tmp = temp();
    let home = tmp.path();
    let launcher = home.join("bin/squeal");
    let target = home.join("squeal.mjs");
    let check = || ok(isolated(home, BIN).args(["update", "--check"]));
    let wrapper = fs::read_to_string(root().join("plugins/claude-code/bin/squeal")).unwrap();
    for path in [&launcher, &target] {
        if path == &target {
            fs::remove_file(&launcher).unwrap();
            symlink(&target, &launcher).unwrap();
        }
        for script in [
            wrapper.replace("cli=squeal", "cli=ps"),
            wrapper.replace("#!/bin/sh", "#!/bin/bash"),
            wrapper.replace("$cli.mjs", "other.mjs"),
            format!("{}\n# squeal-launcher format 10\n", " ".repeat(16 * 1024)),
        ] {
            fs::write(path, script).unwrap();
            assert!(check().contains("Current: unrecognized"));
        }
        for entry in ["bin/squeal", "dist/cli/squeal.mjs"] {
            fs::copy(root().join("plugins/claude-code").join(entry), path).unwrap();
            assert!(check().contains("Current: TypeScript"), "{path:?}: {entry}");
        }
    }
}
