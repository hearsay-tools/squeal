use super::*;
use launchers::{DIRECT, SPLIT};

const CACHE: &str = ".claude/plugins/cache/hearsay/squeal/0.1.261/bin/squeal";
const TS: &str = include_str!("../../../../../../plugins/claude-code/bin/squeal-launcher");
const MODIFIED: &str = "#!/bin/sh\necho mine\n";

fn write(home: &Path, path: &str, script: impl AsRef<[u8]>) {
    let path = home.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, script).unwrap();
}

fn update(home: &Path) -> Command {
    let mut cmd = isolated(home, BIN);
    cmd.env_remove("CLAUDE_CONFIG_DIR").arg("update");
    cmd
}

fn refuse(repo: &Repo<'_>, path: &str, script: impl AsRef<[u8]>, reason: &str) {
    let home = repo.home;
    write(home, path, &script);
    let check = || ok(update(home).arg("--check"));
    let pointer = home.join("native/current");
    let history = home.join("native/previous.json");
    let current = pointer.read_link().ok();
    let previous = fs::read(&history).ok();
    let before = check();
    if has_packer() {
        assert!(before.contains("TS daemon PID"), "{before}");
        assert!(before.contains("TS store process PID"), "{before}");
    }
    let output = update(home).arg("--yes").output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(reason) && stderr.contains(path), "{stderr}");
    assert_eq!(check(), before);
    assert_eq!(pointer.read_link().ok(), current);
    assert_eq!(fs::read(history).ok(), previous);
    assert_eq!(fs::read(home.join(path)).unwrap(), script.as_ref());
}

#[test]
fn modified_cache_is_refused_before_first_drain() {
    let tmp = temp();
    let home = tmp.path();
    write(home, "bin/squeal", TS);
    fixture::release(home, "0.2.0");
    let repo = start_writers(home);
    for path in [
        CACHE,
        &format!("{CACHE}-launcher"),
        "data/squeal/pi/0.2.0/bin/squeal",
        "data/squeal/opencode/0.2.0/bin/squeal",
    ] {
        refuse(&repo, path, MODIFIED, "unrecognized launcher");
        fs::remove_file(home.join(path)).unwrap();
    }
    assert!(!home.join("native/current").exists());
}

#[test]
fn newly_discovered_cache_is_refused_before_upgrade_drain() {
    let tmp = temp();
    let home = tmp.path();
    write(home, "bin/squeal", TS);
    fixture::release(home, "0.2.0");
    ok(update(home).arg("--yes"));
    fixture::release(home, "0.2.1");
    let repo = start_writers(home);
    refuse(&repo, CACHE, MODIFIED, "unrecognized launcher");
    assert!(!home.join("native/versions/0.2.1").exists());
}

#[test]
fn recorded_cache_requires_its_installed_fingerprint_before_drain() {
    let tmp = temp();
    let home = tmp.path();
    write(home, "bin/squeal", TS);
    write(home, CACHE, TS);
    fixture::release(home, "0.2.0");
    ok(update(home).arg("--yes"));
    fixture::release(home, "0.2.1");
    // Recognizable, but neither the installed wrapper nor its original,
    // which the harness can put back (032-987).
    refuse(
        &start_writers(home),
        CACHE,
        SPLIT,
        "changed since installation",
    );
}

fn padded_direct(size: usize) -> String {
    DIRECT.replace(
        "# The",
        &format!("#{} The", " ".repeat(size - DIRECT.len())),
    )
}

#[test]
fn invalid_legacy_bytes_and_misplaced_markers_are_refused_before_drain() {
    let tmp = temp();
    let home = tmp.path();
    fixture::release(home, "0.2.0");
    let repo = start_writers(home);
    let mut invalid = DIRECT.as_bytes().to_vec();
    invalid[DIRECT.find("The").unwrap()] = 0xff;
    for script in [
        invalid,
        padded_direct(8193).into_bytes(),
        DIRECT
            .replace("# The", &format!("# {}", "é".repeat(4100)))
            .into_bytes(),
        DIRECT.replace("# The", "# \0").into_bytes(),
        format!("{SPLIT}echo mine\n# squeal-launcher format 10\n").into_bytes(),
        b"#!/bin/bash\n# squeal-launcher format 10\necho mine\n".to_vec(),
    ] {
        write(home, "bin/squeal", TS);
        refuse(&repo, CACHE, &script, "unrecognized launcher");
        fs::remove_file(home.join(CACHE)).unwrap();
        refuse(&repo, "bin/squeal", &script, "unrecognized launcher");
    }
}

#[test]
fn historical_cache_launchers_round_trip_including_newly_discovered_versions() {
    let tmp = temp();
    let home = tmp.path();
    let originals = [
        ("bin/squeal", TS),
        (
            ".claude/plugins/cache/hearsay/squeal/0.1.250/bin/squeal",
            DIRECT,
        ),
        (CACHE, SPLIT),
        (
            ".claude/plugins/cache/hearsay/squeal/0.1.630/bin/squeal",
            include_str!("../../../../../../plugins/claude-code/bin/squeal"),
        ),
        (
            "codex/plugins/cache/hearsay/squeal/0.1.250/bin/squeal",
            &padded_direct(8192),
        ),
    ];
    for (path, script) in &originals[..2] {
        write(home, path, script);
    }
    fixture::release(home, "0.2.0");
    ok(update(home).arg("--yes"));
    for (path, script) in &originals[2..] {
        write(home, path, script);
    }
    fixture::release(home, "0.2.1");
    ok(update(home).arg("--yes"));
    for (path, _) in originals {
        assert_eq!(
            ok(isolated(home, home.join(path)).arg("--version")),
            "0.2.1\n"
        );
    }
    ok(update(home).args(["--rollback", "--yes"]));
    assert_eq!(
        ok(isolated(home, home.join("bin/squeal")).arg("--version")),
        "0.2.0\n"
    );
    let repeated = update(home).args(["--rollback", "--yes"]).output().unwrap();
    assert!(!repeated.status.success(), "{repeated:?}");
    assert!(String::from_utf8_lossy(&repeated.stderr).contains("no retained previous"));
    // The originals must stay available for uninstall, not a second rollback.
    let history = fs::read_to_string(home.join("native/previous.json")).unwrap();
    let record = squeal_json::parse(&history).unwrap();
    for (path, script) in originals {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let original = record["originals"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["path"].as_str() == home.join(path).to_str())
            .unwrap();
        assert_eq!(
            STANDARD
                .decode(original["original"]["file"].as_str().unwrap())
                .unwrap(),
            script.as_bytes(),
            "{path}"
        );
    }
}
