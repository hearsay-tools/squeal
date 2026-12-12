use squeal_engine::install::DiskInstall;
use squeal_keys::packages::{InstallSource, RunnerPackages, installed_dependencies};
use std::{
    fs, io,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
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
    for target in ["../../../other", "loop", "..", "../.."] {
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
