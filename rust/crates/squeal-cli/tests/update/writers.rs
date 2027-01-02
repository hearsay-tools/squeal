//! 032-1238: `squeal update` and install.sh write the same Pi and OpenCode
//! folders, and install.sh takes over the ones that the update left.
use super::{
    removed::{has_node, installed},
    *,
};
use std::{collections::BTreeMap, os::unix::fs::PermissionsExt, path::PathBuf};

const VERSION: &str = "0.2.0";
const HARNESSES: [&str; 2] = ["pi", "opencode"];

fn installer(home: &Path, args: &[&str]) -> Command {
    let mut cmd = isolated(home, "sh");
    cmd.arg(root().join("install.sh")).args(args);
    cmd
}

fn install(home: &Path) -> Command {
    let version = ["--native", "--version", VERSION, "--yes"];
    installer(home, &[&version[..], &["--pi", "--opencode"]].concat())
}

/// The installer brings a beta, then the update this version.
fn update(home: &Path) {
    fixture::release(home, "0.2.0-beta.104");
    let first = ["--prerelease", "--yes", "--pi", "--opencode"];
    ok(&mut installer(home, &first));
    update_alone(home);
}

fn update_alone(home: &Path) {
    for harness in HARNESSES {
        fs::create_dir_all(home.join("data/squeal").join(harness)).unwrap();
    }
    fixture::release(home, VERSION);
    ok(isolated(home, BIN).args(["update", "--yes"]));
}

fn folder(home: &Path, harness: &str) -> PathBuf {
    home.join("data/squeal").join(harness).join(VERSION)
}

/// Mode and text of each file, with the home's own path left out.
fn files(home: &Path, harness: &str) -> BTreeMap<PathBuf, (u32, String)> {
    let top = folder(home, harness);
    let (mut all, mut dirs) = (BTreeMap::new(), vec![top.clone()]);
    while let Some(dir) = dirs.pop() {
        for item in fs::read_dir(dir).unwrap() {
            let item = item.unwrap();
            if item.file_type().unwrap().is_dir() {
                dirs.push(item.path());
                continue;
            }
            let mode = item.metadata().unwrap().permissions().mode() & 0o7777;
            let text = fs::read_to_string(item.path()).unwrap();
            let text = text.replace(home.to_str().unwrap(), "HOME");
            let name = item.path().strip_prefix(&top).unwrap().to_owned();
            all.insert(name, (mode, text));
        }
    }
    all
}

#[test]
fn the_updater_and_the_installer_write_the_same_shim_folders() {
    if !has_node() {
        return;
    }
    let (one, two) = (temp(), temp());
    update(one.path());
    fixture::release(two.path(), VERSION);
    ok(&mut install(two.path()));
    for harness in HARNESSES {
        let updated = files(one.path(), harness);
        assert!(updated.contains_key(Path::new("entry.mjs")), "{updated:?}");
        assert_eq!(updated, files(two.path(), harness), "{harness}");
    }
}

#[test]
fn the_installer_of_the_same_version_takes_over_what_the_update_left() {
    if !has_node() {
        return;
    }
    for first in [update, update_alone] {
        takes_over(first);
    }
}

fn takes_over(first: fn(&Path)) {
    let tmp = temp();
    let home = tmp.path();
    first(home);
    let before = HARNESSES.map(|harness| files(home, harness));
    ok(&mut install(home));
    assert_eq!(HARNESSES.map(|harness| files(home, harness)), before);
    // Pi would load Squeal twice from two sources.
    let text = fs::read_to_string(home.join(".pi/agent/settings.json")).unwrap();
    assert_eq!(text.matches("squeal/pi/").count(), 1, "{text}");
    ok(&mut install(home));
    ok(&mut installer(home, &["--uninstall"]));
    for harness in HARNESSES {
        assert!(!folder(home, harness).exists(), "{harness}");
    }
}

/// An update runs the updater of the older version, which can write another
/// text than this installer. A change by anybody else still refuses.
#[test]
fn the_installer_renews_an_older_updaters_text_but_no_users_text() {
    if !has_node() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    update(home);
    let wanted = HARNESSES.map(|harness| files(home, harness));
    for harness in HARNESSES {
        let entry = folder(home, harness).join("entry.mjs");
        let text = fs::read_to_string(&entry).unwrap();
        fs::write(&entry, format!("{text}// other text\n")).unwrap();
    }
    let changed = HARNESSES.map(|harness| files(home, harness));
    let out = install(home).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("modified since installation"), "{stderr}");
    assert_eq!(HARNESSES.map(|harness| files(home, harness)), changed);
    // As if the updater had written that text: its record names it.
    ok(isolated(home, "node").args([
        "-e",
        r#"
const fs = require('node:fs');
const path = `${process.env.SQUEAL_NATIVE_HOME}/previous.json`;
const state = JSON.parse(fs.readFileSync(path, 'utf8'));
let n = 0;
for (const o of state.originals) {
  if (!o.path.endsWith('/entry.mjs')) continue;
  const file = fs.readFileSync(o.path).toString('base64');
  o.installed = require('node:crypto').createHash('sha256')
    .update(JSON.stringify({ file, mode: 0o644 })).digest('hex');
  n++;
}
if (n !== 2) throw Error(`${n} entries`);
fs.writeFileSync(path, JSON.stringify(state));
"#,
    ]));
    ok(&mut install(home));
    assert_eq!(HARNESSES.map(|harness| files(home, harness)), wanted);
}

/// The update saves the files that the installer wrote as if they were the
/// user's. The installer's own record says whose they are.
#[test]
fn the_installer_takes_over_an_update_of_what_it_installed() {
    if !has_node() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    let launcher = installed(home);
    let native = fs::read(&launcher).unwrap();
    fixture::release(home, VERSION);
    ok(&mut install(home));
    let before = HARNESSES.map(|harness| files(home, harness));
    for _ in 0..2 {
        update_alone(home);
        let saved = fs::read_to_string(home.join("native/previous.json")).unwrap();
        for harness in HARNESSES {
            let entry = folder(home, harness).join("entry.mjs");
            assert!(saved.contains(entry.to_str().unwrap()), "{harness}");
        }
        ok(&mut install(home));
        assert_eq!(HARNESSES.map(|harness| files(home, harness)), before);
    }
    ok(&mut installer(home, &["--uninstall"]));
    for harness in HARNESSES {
        assert!(!folder(home, harness).exists(), "{harness}");
    }
    let stable = fs::read(&launcher).unwrap();
    assert!(stable != native && !home.join("native/current").exists());
    assert!(String::from_utf8(stable).unwrap().contains("format 10"));
}

/// A file of the user that stood in the folder before the update, alone or
/// among those of the installer. The update keeps it in its rollback state, and
/// the installer's own record could not.
#[test]
fn the_installer_leaves_a_folder_whose_original_file_the_update_keeps() {
    if !has_node() {
        return;
    }
    // One of them, then both: the text names each folder that is in the way.
    let changes = [&HARNESSES[..1], &HARNESSES[1..], &HARNESSES[..]];
    let cases = changes.map(|changed| [(changed, false), (changed, true)]);
    for (changed, by_installer) in cases.into_iter().flatten() {
        let tmp = temp();
        let home = tmp.path();
        installed(home);
        let mine = |harness: &str| {
            let entry = folder(home, harness).join("entry.mjs");
            fs::read_to_string(entry).is_ok_and(|text| text == "// mine\n")
        };
        if by_installer {
            fixture::release(home, VERSION);
            ok(&mut install(home));
        }
        for harness in changed {
            let dir = folder(home, harness);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("entry.mjs"), "// mine\n").unwrap();
        }
        update_alone(home);
        assert!(!changed.iter().any(|h| mine(h)));
        let state = || {
            let history = home.join("native/previous.json");
            (
                fs::read(history).unwrap(),
                HARNESSES.map(|h| files(home, h)),
            )
        };
        let before = state();
        let out = install(home).output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{changed:?}: {stderr}");
        assert!(stderr.contains("unowned directory"), "{stderr}");
        assert!(stderr.contains("update --rollback"), "{stderr}");
        for harness in HARNESSES {
            let named = stderr.contains(folder(home, harness).to_str().unwrap());
            assert_eq!(named, changed.contains(&harness), "{harness}: {stderr}");
        }
        assert!(state() == before, "{changed:?}: something changed");
        // The way out that the text names, step by step.
        // Open sessions keep a folder in which nothing was the user's.
        ok(isolated(home, BIN).args(["update", "--rollback", "--yes"]));
        assert!(changed.iter().all(|h| mine(h)), "{changed:?}");
        for (harness, was) in HARNESSES.iter().zip(&before.1) {
            let same = files(home, harness) == *was;
            assert_eq!(same, !changed.contains(harness), "{harness}");
        }
        // A folder with any file in it is still somebody's.
        let out = install(home).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{changed:?}: {out:?}");
        assert!(changed.iter().all(|h| mine(h)), "{changed:?}");
        for harness in changed {
            let dir = folder(home, harness);
            // Also without the folder itself, which then holds empty ones.
            if changed.len() == 1 && !by_installer {
                fs::create_dir(home.join(harness)).unwrap();
                fs::rename(dir.join("entry.mjs"), home.join(harness).join("entry.mjs")).unwrap();
            } else {
                fs::rename(dir, home.join(harness)).unwrap();
            }
        }
        ok(&mut install(home));
        for harness in HARNESSES {
            assert!(files(home, harness).len() > 3, "{harness}");
        }
        for harness in changed {
            let kept = fs::read_to_string(home.join(harness).join("entry.mjs")).unwrap();
            assert_eq!(kept, "// mine\n");
        }
    }
}
