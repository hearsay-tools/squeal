use super::*;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

pub(super) const DIRECT: &str = r#"#!/bin/sh
# The Squeal CLI on the Bash tool's PATH (spec 001 D9): the bundle beside this plugin.
exec node --disable-warning=ExperimentalWarning "$(dirname "$0")/../dist/cli/squeal.mjs" "$@"
"#;
pub(super) const SPLIT: &str = r#"#!/bin/sh
# The Squeal CLI on the Bash tool's PATH (spec 001 D9): the bundle beside this plugin. `ps` runs
# its own bundle, which loads only its code (spec 014 goal 6).
cli=squeal
[ "${1-}" = ps ] && cli=ps
exec node --disable-warning=ExperimentalWarning "$(dirname "$0")/../dist/cli/$cli.mjs" "$@"
"#;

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
fn shipped_cli_bundles_round_trip_as_copies_and_renamed_links() {
    for plugin in ["claude-code", "codex/seed"] {
        let source = root()
            .join("plugins")
            .join(plugin)
            .join("dist/cli/squeal.mjs");
        let original = fs::read(&source).unwrap();
        for linked in [false, true] {
            let tmp = temp();
            let home = tmp.path();
            let launcher = home.join("bin/squeal");
            let target = home.join("renamed.mjs");
            if linked {
                fs::copy(&source, &target).unwrap();
                symlink(&target, &launcher).unwrap();
            } else {
                fs::copy(&source, &launcher).unwrap();
            }
            fixture::release(home, "0.2.0");
            let update = |args: &[&str]| ok(isolated(home, BIN).arg("update").args(args));
            let check = update(&["--check"]);
            assert!(
                check.contains("Current: TypeScript"),
                "{plugin} {linked}: {check}"
            );
            update(&["--yes"]);
            assert_eq!(ok(isolated(home, &launcher).arg("--version")), "0.2.0\n");
            update(&["--rollback", "--yes"]);
            assert_eq!(launcher.is_symlink(), linked);
            if linked {
                assert_eq!(launcher.read_link().unwrap(), target);
            }
            assert!(fs::read(&launcher).unwrap() == original);
        }
    }
}

pub(super) fn impostors() -> [(&'static str, String); 4] {
    let plugin = root().join("plugins/claude-code");
    let cli = plugin.join("dist/cli");
    let bundle = fs::read_to_string(cli.join("squeal.mjs")).unwrap();
    let header: String = bundle.split_inclusive('\n').take(3).collect();
    let wrapper = fs::read_to_string(plugin.join("bin/squeal")).unwrap();
    [
        (
            "version stub",
            format!("{header}function squealVersion() {{\n  return \"mine\";\n}}\n"),
        ),
        ("bundle header", header),
        (
            "renamed ps",
            fs::read_to_string(cli.join("ps.mjs")).unwrap(),
        ),
        (
            "wrapper prefix",
            wrapper.split_inclusive('\n').take(11).collect(),
        ),
    ]
}

pub(super) fn put_launcher(home: &Path, script: &str, linked: bool) -> PathBuf {
    let launcher = home.join(".local/bin/squeal");
    fs::create_dir_all(launcher.parent().unwrap()).unwrap();
    let target = home.join("squeal.mjs");
    fs::write(&target, script).unwrap();
    if linked {
        symlink(target, &launcher).unwrap();
    } else {
        fs::copy(target, &launcher).unwrap();
    }
    launcher
}

#[test]
fn launcher_impostors_are_not_the_cli() {
    let mut accepted = Vec::new();
    for (name, script) in impostors() {
        for linked in [false, true] {
            let tmp = temp();
            let home = tmp.path();
            put_launcher(home, &script, linked);
            let report = ok(isolated(home, BIN)
                .env_remove("SQUEAL_BIN_DIR")
                .args(["update", "--check"]));
            if !report.contains("Current: unrecognized") {
                accepted.push((name, linked, report));
            }
        }
    }
    assert!(accepted.is_empty(), "{accepted:?}");
}

#[test]
fn regular_launchers_and_links_require_complete_signatures_in_bounded_windows() {
    let tmp = temp();
    let home = tmp.path();
    let launcher = home.join("bin/squeal");
    let target = home.join("squeal.mjs");
    let check = || ok(isolated(home, BIN).args(["update", "--check"]));
    let wrapper = fs::read_to_string(root().join("plugins/claude-code/bin/squeal")).unwrap();
    let (direct, split) = (DIRECT, SPLIT);
    for path in [&launcher, &target] {
        if path == &target {
            fs::remove_file(&launcher).unwrap();
            symlink(&target, &launcher).unwrap();
        }
        for script in [
            "#!/bin/sh\necho mine\nexec node /dist/cli/squeal.mjs \"$@\"".to_owned(),
            "exec node /dist/cli/squeal.mjs ; echo mine".to_owned(),
            direct.replace("exec node", "echo mine\nexec node"),
            direct.replace("#!/bin/sh", "#!/bin/bash"),
            direct.replace("squeal.mjs", "other.mjs"),
            split.replace("&& cli=ps", "&& cli=other"),
            split.replace("cli=squeal", "cli=squeal\necho mine"),
            format!("{split}echo mine\n"),
            wrapper.replace(r#"exec "$@""#, "echo mine\nexec \"$@\""),
            wrapper.replace("cli=squeal", "cli=ps"),
            wrapper.replace("#!/bin/sh", "#!/bin/bash"),
            wrapper.replace("$cli.mjs", "other.mjs"),
            wrapper.replace("&& cli=ps", "&& cli=other"),
            format!("{wrapper}echo mine\n"),
            format!("# squeal-launcher format 10\n{}\0", " ".repeat(20 * 1024)),
            format!("{}\n# squeal-launcher format 10\n", " ".repeat(16 * 1024)),
        ] {
            fs::write(path, &script).unwrap();
            assert!(check().contains("Current: unrecognized"), "{script:?}");
        }
        for script in [direct, split] {
            fs::write(path, script).unwrap();
            assert!(check().contains("Current: TypeScript"), "{script}");
        }
        for entry in ["bin/squeal", "dist/cli/squeal.mjs"] {
            fs::copy(root().join("plugins/claude-code").join(entry), path).unwrap();
            assert!(check().contains("Current: TypeScript"), "{path:?}: {entry}");
        }
    }
}

#[test]
fn a_bundle_needs_both_exact_entrypoint_lines_in_its_tail() {
    let tmp = temp();
    let home = tmp.path();
    let launcher = home.join("bin/squeal");
    let cli = fs::read_to_string(root().join("plugins/claude-code/dist/cli/squeal.mjs")).unwrap();
    let start = cli.rfind("// src/cli/index.ts\n").unwrap();
    let tail = &cli[start..];
    // Cut the head and tail inside UTF-8 characters.
    let mut head = cli.split_inclusive('\n').take(3).collect::<String>();
    head.push_str(&" ".repeat(16 * 1024 - 1 - head.len()));
    head.push_str("é\n");
    let prefix = format!("{head}é{}\n", " ".repeat(4 * 1024 - 2 - tail.len()));
    let check = |script: &str| {
        fs::write(&launcher, script).unwrap();
        ok(isolated(home, BIN).args(["update", "--check"]))
    };
    assert!(check(&format!("{prefix}{tail}")).contains("Current: TypeScript"));
    for script in [
        format!("{prefix}x{tail}"),
        format!("{prefix}{}", tail.trim_end_matches("});\n")),
        format!("{prefix}{}", tail.replace("await main", "await other")),
        format!("{prefix}{}", tail.replace("cwd:", "\0cwd:")),
        format!("{prefix}{tail}{}", " ".repeat(4096)),
    ] {
        assert!(check(&script).contains("Current: unrecognized"));
    }
}
