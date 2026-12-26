use squeal_engine::install::DiskInstall;
use squeal_keys::packages::{
    EntryKind, InstallSource, PackageImport, RunnerPackages, installed_dependencies,
};
use std::{
    fs, io,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

const NPM: &str = "node_modules/.package-lock.json";
const EMPTY: &str = r#"{"packages":{}}"#;

struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Self {
        let base = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("install-{name}-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        fs::create_dir(base.join("root")).unwrap();
        Self(base.join("root"))
    }

    fn write(&self, name: &str, content: &str) {
        let file = self.0.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }

    fn link(&self, name: &str, target: impl AsRef<Path>) {
        let file = self.0.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        symlink(target, file).unwrap();
    }

    fn at(&self, name: &str, seconds: u64) {
        fs::File::open(self.0.join(name))
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(seconds))
            .unwrap();
    }

    fn observe(&self) -> DiskInstall {
        DiskInstall::new(&self.0).unwrap()
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(self.0.parent().unwrap()).unwrap();
    }
}

#[test]
fn reject_dangling_and_live_escapes_and_cycles() {
    let t = Tree::new("escape");
    t.write(NPM, EMPTY);
    let path = "patches/nested/loop";
    for target in [
        "../../../other",
        "missing/../../../../other",
        "loop",
        "..",
        "../..",
    ] {
        t.link(path, target);
        let disk = t.observe();
        let Err(error) = installed_dependencies(&disk, "") else {
            panic!("accepted {target}")
        };
        if matches!(target, ".." | "../..") {
            assert!(error.to_string().contains("cycle in patch directories"));
        } else {
            assert!(disk.finish().is_err());
        }
        fs::remove_file(t.0.join(path)).unwrap();
    }
    t.write("../other/one.patch", "x");
    t.link(path, "../../../other");
    let disk = t.observe();
    assert!(installed_dependencies(&disk, "").is_err());
    assert_eq!(
        disk.finish().unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
}

#[test]
fn patch_aliases_hash_logical_names_from_wave_four() -> io::Result<()> {
    let t = Tree::new("aliases");
    t.write(NPM, EMPTY);
    t.link("patches/linked", "../other");
    t.write("other/test.patch", "y");
    t.link("patches/also", t.0.join("other"));
    t.link("patches/a", "../other/test.patch");
    t.write("patches/😀", "hi");
    t.write("patches/\u{e000}", "E");
    t.write("patches/also-a", "!");
    let disk = t.observe();
    assert_eq!(
        disk.patch_directory_id("patches/linked")?,
        disk.patch_directory_id("patches/also")?
    );
    let deps = installed_dependencies(&disk, "")?;
    assert_eq!(
        deps.patches,
        "66d481c5dcee6f6ab9c4b8c87ffab58b886e8508ba33df34303ebddb18c0ddb9"
    );
    assert_eq!(
        deps.fingerprint,
        "68a34d2f477c9a1f6fbb9d8482f847d506e70b226a6caeb909e65530404e44da"
    );
    let keys = deps.dependency_keys(Some(&RunnerPackages::default()));
    assert_eq!(
        keys.environment,
        "ced81b3f4d4195de23969b59b4bcc9d2bc2e570475cd855e779750999084ed83"
    );
    drop(keys);
    disk.finish()
}

fn segment(t: &Tree, name: &str) -> io::Result<(String, String)> {
    let disk = t.observe();
    let deps = installed_dependencies(&disk, "app/src")?;
    assert_eq!(deps.note, None);
    let mut keys = deps.dependency_keys(Some(&RunnerPackages::default()));
    let imports = RunnerPackages {
        imports: vec![PackageImport {
            from: "app/src".into(),
            name: name.into(),
            manifest: false,
        }],
        ..Default::default()
    };
    let segment = keys.of(Some(&imports));
    let whole = keys.installed.clone();
    drop(keys);
    disk.finish()?;
    Ok((whole, segment))
}

#[test]
fn workspace_links_are_not_a_second_census_and_mtime_is_lstat() -> io::Result<()> {
    let t = Tree::new("workspace");
    t.write("packages/w/node_modules/p/index.js", "1");
    t.link("node_modules/w", "../packages/w");
    t.write(
        NPM,
        r#"{"packages":{
        "node_modules/w":{"link":true,"resolved":"packages/w"},
        "packages/w":{"name":"w"},
        "packages/w/node_modules/p":{"version":"1"}
    }}"#,
    );
    t.at("packages/w", 1);
    let disk = t.observe();
    assert!(
        disk.entries("node_modules")?
            .contains(&("w".into(), EntryKind::Link))
    );
    assert_eq!(disk.read_link("node_modules/w")?, "../packages/w");
    assert_eq!(disk.modified("packages/w")?, Some(1000.0));
    assert_ne!(disk.modified("node_modules/w")?, Some(1000.0));
    assert_eq!(installed_dependencies(&disk, "")?.note, None);
    disk.finish()
}

#[test]
fn npm_reinstall_refreshes_scans_and_newer_folders_fall_back_to_manifests() -> io::Result<()> {
    let t = Tree::new("npm");
    let code = "node_modules/p/index.js";
    let manifest = "node_modules/p/package.json";
    let lock = r#"{"packages":{"node_modules/p":{"version":"1"}}}"#;
    t.write(code, "1");
    t.write(manifest, "{}");
    t.write(NPM, lock);
    t.at("node_modules/p", 100);
    t.at(NPM, 100);
    let first = segment(&t, "p")?;
    assert_eq!(
        first.0,
        "d42ab05e6b1cb11327447c6c8e470727e3aeef5dc0d8d0b355186ef6ab17e99d"
    );
    assert!(!first.1.is_empty() && !first.1.starts_with("whole:"));
    t.write(NPM, lock);
    assert_eq!(first, segment(&t, "p")?);
    t.write(code, "require('node:child_process')");
    assert_eq!(segment(&t, "p")?.1, format!("whole:{}", first.0));
    t.write(code, "1");
    t.write(NPM, &lock.replace('1', "2"));
    let second = segment(&t, "p")?;
    assert_ne!(second.0, first.0);
    assert_ne!(second.1, first.1);
    t.at(NPM, 99);
    let stale = || -> io::Result<String> {
        let disk = t.observe();
        let fingerprint = {
            let deps = installed_dependencies(&disk, "")?;
            assert!(
                deps.note
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .contains("newer than it: node_modules/p")
            );
            deps.fingerprint
        };
        disk.finish()?;
        Ok(fingerprint)
    };
    let old = stale()?;
    t.write(manifest, r#"{"name":"p","version":"3"}"#);
    assert_ne!(old, stale()?);
    Ok(())
}

#[test]
fn pnpm_real_link_reinstall_changes_snapshot_identity_and_scan() -> io::Result<()> {
    let t = Tree::new("pnpm");
    let lock = "node_modules/.pnpm/lock.yaml";
    let text = "lockfileVersion: '9.0'
importers:
  .:
    dependencies:
      bad-�:
        version: 1
packages:
  bad-�@1:
    resolution: {integrity: sha512-bad}
snapshots:
  bad-�@1: {}
";
    let file = "node_modules/.pnpm/bad-�@1/node_modules/bad-�/index.js";
    t.write(
        "node_modules/.modules.yaml",
        r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}"#,
    );
    t.write(file, "1");
    t.link("node_modules/bad-�", ".pnpm/bad-�@1/node_modules/bad-�");
    t.write(lock, text);
    let first = segment(&t, "bad-�")?;
    // Same present-name pin as 032-09 repair B2, now through a real link.
    assert_eq!(
        first.1,
        "0919ed30279032fc53e77638636eb9808cf8a3f4f36878d320f52698c3b1cf08"
    );
    t.write(lock, text);
    assert_eq!(segment(&t, "bad-�")?, first);
    t.write(lock, &text.replace("sha512-bad", "sha512-other"));
    let second = segment(&t, "bad-�")?;
    assert_ne!(first.0, second.0);
    assert_ne!(first.1, second.1);
    t.write(file, "require('worker_threads')");
    assert_eq!(segment(&t, "bad-�")?.1, format!("whole:{}", second.0));
    Ok(())
}

#[test]
fn suppressed_manifest_loop_only_invalidates_one_observation() -> io::Result<()> {
    let t = Tree::new("manifest");
    let other = Tree::new("independent");
    let manifest = "node_modules/q/package.json";
    t.write(NPM, EMPTY);
    t.link(manifest, "package.json");
    let disk = t.observe();
    assert!(installed_dependencies(&disk, "")?.note.is_some());
    let clean = other.observe();
    assert_eq!(installed_dependencies(&clean, "")?.fingerprint, "none");
    clean.finish()?;
    fs::remove_file(t.0.join(manifest))?;
    t.write(manifest, "{}");
    assert!(disk.read(manifest)?.is_some());
    assert!(disk.finish().unwrap_err().to_string().contains(manifest));
    let retry = t.observe();
    assert!(installed_dependencies(&retry, "")?.note.is_some());
    retry.finish()
}

#[test]
fn parent_links_are_checked_before_a_missing_leaf() -> io::Result<()> {
    let t = Tree::new("parents");
    t.link("app/alias", "../jump");
    t.link("jump", "../outside");
    let disk = t.observe();
    for err in [
        disk.entries("app/alias/path").unwrap_err(),
        disk.read("app/alias/path").unwrap_err(),
        disk.modified("app/alias/path").unwrap_err(),
        disk.read_link("app/alias/path").unwrap_err(),
    ] {
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
    }
    assert!(
        disk.finish()
            .unwrap_err()
            .to_string()
            .contains("list app/alias/path")
    );
    Ok(())
}

/// The same disk with the trait's own reader, as CI's export has it.
struct Plain(DiskInstall);
impl InstallSource for Plain {
    fn read(&self, path: &str) -> io::Result<Option<Vec<u8>>> {
        self.0.read(path)
    }
    fn entries(&self, dir: &str) -> io::Result<Vec<(String, EntryKind)>> {
        self.0.entries(dir)
    }
    fn patch_directory_id(&self, path: &str) -> io::Result<Option<String>> {
        self.0.patch_directory_id(path)
    }
    fn modified(&self, path: &str) -> io::Result<Option<f64>> {
        self.0.modified(path)
    }
    fn read_link(&self, path: &str) -> io::Result<String> {
        self.0.read_link(path)
    }
}

/// 032-611: a saved result travels, so every reader makes the same digest.
#[test]
fn a_package_folder_has_one_digest_for_every_reader() -> io::Result<()> {
    let t = Tree::new("folder");
    for name in ["index.js", "😀", "\u{e000}", "a/b/deep.js", "a-b", "empty"] {
        t.write(&format!("p/{name}"), name.trim_end_matches("empty"));
    }
    t.write("p/node_modules/x/index.js", "1");
    t.write("p/a/node_modules/x/index.js", "1");
    t.link("p/a/up", "../..");
    t.link("p/nowhere", "/no/such/file");
    let both = || -> io::Result<String> {
        let digest = t.observe().folder("p")?;
        assert_eq!(digest, Plain(t.observe()).folder("p")?);
        // Asked again, without a read.
        assert_eq!(digest, t.observe().folder("p")?);
        Ok(digest)
    };
    let first = both()?;
    // Its stats are remembered only once they are old enough to be believed.
    std::thread::sleep(Duration::from_millis(3_100));
    assert_eq!(both()?, first);
    t.write("p/node_modules/x/index.js", "2");
    assert_eq!(both()?, first);
    // As many bytes, and the file's old time again.
    let deep = t.0.join("p/a/b/deep.js");
    let time = fs::metadata(&deep)?.modified()?;
    fs::write(&deep, "a/b/DEEP.js")?;
    fs::File::open(&deep)?.set_modified(time)?;
    let second = both()?;
    assert_ne!(second, first);
    fs::remove_file(t.0.join("p/a/up"))?;
    t.link("p/a/up", "..");
    assert_ne!(both()?, second);
    let missing = t.observe().folder("q").unwrap_err();
    assert_eq!(missing.kind(), io::ErrorKind::NotFound);
    Ok(())
}

/// One package `p` in a folder outside the worktree, as npm leaves it.
fn outside(t: &Tree, version: &str) {
    let shared = "../shared/node_modules";
    t.write(&format!("{shared}/p/index.js"), "1");
    t.write(
        &format!("{shared}/p/package.json"),
        &format!(r#"{{"name":"p","version":"{version}"}}"#),
    );
    t.write(
        &format!("{shared}/.package-lock.json"),
        &format!(r#"{{"packages":{{"node_modules/p":{{"version":"{version}"}}}}}}"#),
    );
    t.at(&format!("{shared}/p"), 1);
}

fn whole(t: &Tree, project: &str) -> io::Result<String> {
    let disk = t.observe();
    let deps = installed_dependencies(&disk, project)?;
    assert_eq!(deps.note, None);
    let found = deps.fingerprint.clone();
    drop(deps);
    disk.finish()?;
    Ok(found)
}

#[test]
fn a_linked_install_keys_by_what_it_leads_to() -> io::Result<()> {
    let real = Tree::new("linked-real");
    outside(&real, "1");
    fs::rename(
        real.0.join("../shared/node_modules"),
        real.0.join("node_modules"),
    )?;
    let expected = whole(&real, "")?;
    assert_ne!(expected, "none");
    let t = Tree::new("linked");
    outside(&t, "1");
    let shared = t.0.parent().unwrap().join("shared/node_modules");
    symlink(&shared, t.0.parent().unwrap().join("hop"))?;
    for target in [
        shared.clone(),
        "../shared/node_modules".into(),
        "../hop".into(),
        "../root/../shared/node_modules".into(),
    ] {
        t.link("node_modules", &target);
        assert_eq!(whole(&t, "")?, expected, "{target:?}");
        // A lazy scan of the package goes the same way.
        let disk = t.observe();
        assert_eq!(disk.read("node_modules/p/index.js")?, Some(b"1".to_vec()));
        disk.finish()?;
        fs::remove_file(t.0.join("node_modules"))?;
    }
    // An install there is news here, and in every worktree that links to it.
    t.link("node_modules", &shared);
    t.link("../second/node_modules", &shared);
    let second = Tree(t.0.parent().unwrap().join("second"));
    outside(&t, "2");
    let moved = whole(&t, "")?;
    assert_ne!(moved, expected);
    assert_eq!(whole(&second, "")?, moved);
    std::mem::forget(second);
    Ok(())
}

#[test]
fn only_a_package_of_a_workspace_is_linked() -> io::Result<()> {
    let t = Tree::new("linked-package");
    t.write("node_modules/.pnpm/lock.yaml", "lockfileVersion: '9.0'\n");
    outside(&t, "1");
    let root = whole(&t, "packages/a")?;
    t.link("packages/a/node_modules", "../../../shared/node_modules");
    let own = whole(&t, "packages/a")?;
    assert_ne!(own, root);
    assert_eq!(whole(&t, "")?, root);
    outside(&t, "2");
    assert_ne!(whole(&t, "packages/a")?, own);
    Ok(())
}

#[test]
fn a_package_linked_from_outside_does_not_end_the_observation() -> io::Result<()> {
    let t = Tree::new("npm-link");
    outside(&t, "1");
    t.write("packages/w/index.js", "1");
    t.link("node_modules/w", "../packages/w");
    t.link("node_modules/p", "../../shared/node_modules/p");
    t.link("node_modules/gone", "../../nowhere/gone");
    let packages = r#"{"packages":{"packages/w":{},"node_modules/w":{"link":true,"resolved":"packages/w"},"node_modules/p":{"link":true,"resolved":"../shared/node_modules/p"},"node_modules/gone":{"version":"1"}}}"#;
    // Links are as new as this test, and an older lock file would be stale.
    t.write(NPM, packages);
    t.at(NPM, 1 << 33);
    let (_, w) = segment(&t, "w")?;
    let (_, p) = segment(&t, "p")?;
    let (_, gone) = segment(&t, "gone")?;
    assert!(w != p && p != gone);
    let disk = t.observe();
    assert_eq!(disk.read("node_modules/p/index.js")?, Some(b"1".to_vec()));
    assert_eq!(disk.read("node_modules/gone/index.js")?, None);
    disk.finish()
}

#[test]
fn a_link_that_leads_nowhere_is_no_install() -> io::Result<()> {
    let t = Tree::new("nowhere");
    for target in ["/no/such/folder", "../nowhere/node_modules", "missing"] {
        t.link("node_modules", target);
        assert_eq!(whole(&t, "")?, "none", "{target}");
        fs::remove_file(t.0.join("node_modules"))?;
    }
    // Nothing can be read through a loop, which is no missing install.
    t.link("node_modules", "node_modules");
    let disk = t.observe();
    assert!(installed_dependencies(&disk, "").is_err());
    assert!(disk.finish().is_err());
    Ok(())
}

/// 032-613: what a link leads to, of a folder that also holds the worktree.
#[test]
fn a_linked_folder_is_read_unless_it_holds_the_worktree() -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let t = Tree::new("around");
    let app = t.0.join("lib/examples/app");
    fs::create_dir_all(app.join("node_modules"))?;
    fs::create_dir_all(app.join("packages/own"))?;
    t.write("lib/index.js", "1");
    t.write("dep/index.js", "1");
    t.write("dep/secret", "1");
    let home = std::env::home_dir().expect("a home folder");
    t.link("lib/examples/app/node_modules/lib", "../../..");
    t.link("lib/examples/app/node_modules/root", "/");
    t.link("lib/examples/app/node_modules/home", home.to_str().unwrap());
    t.link("lib/examples/app/node_modules/dep", "../../../../dep");
    t.link("lib/examples/app/node_modules/own", "../packages/own");
    t.link("lib/examples/app/node_modules/gone", "../../../../gone");
    let digest = |name: &str| -> io::Result<Option<String>> {
        let source = DiskInstall::new(&app)?;
        let mut digest = None;
        source.linked(&format!("node_modules/{name}"), &mut |dir, outside| {
            digest = Some(outside.folder(dir)?);
            Ok(())
        })?;
        source.finish()?;
        Ok(digest)
    };
    for name in ["own", "gone", "lib", "root", "home"] {
        assert_eq!(digest(name)?, None, "{name}");
    }
    let first = digest("dep")?.expect("a link out of the worktree");
    t.write("dep/.git/index", "1");
    assert_eq!(digest("dep")?.as_ref(), Some(&first));
    // A file that nobody may read is no reason to stop.
    fs::set_permissions(t.0.join("dep/secret"), fs::Permissions::from_mode(0o000))?;
    assert!(digest("dep")?.is_some());
    t.write("dep/index.js", "2");
    assert_ne!(digest("dep")?.as_ref(), Some(&first));
    Ok(())
}

#[path = "install/shared.rs"]
mod shared;
