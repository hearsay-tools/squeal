//! What a key step remembers of packages and bytes (032-600).
use super::*;
use squeal_engine::keying::Keying;
use squeal_keys::{
    digest::sha1_hex,
    packages::{PackageImport, RunnerPackages},
};
use std::{fs, os::unix::fs::symlink, time::Duration};

const LOCK: &str = "node_modules/.package-lock.json";

fn install(t: &Fixture, p: &str, w: &str) {
    t.write(
        LOCK,
        &format!(
            r#"{{"packages":{{"node_modules/p":{{"version":"{p}"}},"node_modules/q":{{"version":"1"}},"node_modules/w":{{"link":true,"resolved":"{w}"}}}}}}"#
        ),
    );
}
fn loads(names: &[&str]) -> Option<RunnerPackages> {
    let imports = names.iter().map(|&name| PackageImport {
        from: "".into(),
        name: name.into(),
        manifest: false,
    });
    Some(RunnerPackages {
        imports: imports.collect(),
        ..Default::default()
    })
}

/// After every change of the install the keys are those of a daemon that has
/// just started, and a test whose packages stayed keeps its key.
#[test]
fn nothing_about_the_packages_outlives_a_change_of_the_install() {
    let mut t = Fixture::new();
    t.write(".gitignore", "node_modules\n");
    for name in ["p", "q"] {
        t.write(&format!("node_modules/{name}/index.js"), "1");
    }
    for name in ["packages/one", "packages/two"] {
        t.write(&format!("{name}/index.js"), name);
    }
    symlink("../packages/one", t.env.root().join("node_modules/w")).unwrap();
    install(&t, "1", "packages/one");
    t.environments[0].packages = loads(&[]);
    for (name, packages) in [
        ("p1", loads(&["p"])),
        ("p2", loads(&["p"])),
        ("q", loads(&["q"])),
        ("w1", loads(&["w"])),
        ("w2", loads(&["w"])),
    ] {
        t.add(name, &[]);
        t.closures.last_mut().unwrap().packages = packages;
    }
    t.pass();
    let keys = |t: &mut Fixture| {
        t.pass();
        let warm = t.index();
        let kept = std::mem::take(&mut t.keying);
        let cold = t.index();
        t.keying = kept;
        ["p1", "p2", "q", "w1", "w2"].map(|name| {
            assert_eq!(t.key(&warm, name), t.key(&cold, name), "{name}");
            t.key(&warm, name).to_owned()
        })
    };
    let moves = |t: &mut Fixture, before: &[String; 5]| {
        let after = keys(t);
        let moved: Vec<_> = before.iter().zip(&after).map(|(a, b)| a != b).collect();
        (after, moved)
    };
    let first = moves(&mut t, &Default::default()).0;
    assert_eq!(moves(&mut t, &first).1, [false; 5]);
    // Another version of one package.
    install(&t, "2", "packages/one");
    let (second, moved) = moves(&mut t, &first);
    assert_eq!(moved, [true, true, false, false, false]);
    // A link to another folder.
    fs::remove_file(t.env.root().join("node_modules/w")).unwrap();
    symlink("../packages/two", t.env.root().join("node_modules/w")).unwrap();
    install(&t, "2", "packages/two");
    let (third, moved) = moves(&mut t, &second);
    assert_eq!(moved, [false, false, false, true, true]);
    // The same version, whose code can now load any package.
    t.write("node_modules/p/index.js", "require('module')");
    let (fourth, moved) = moves(&mut t, &third);
    assert_eq!(moved, [true, true, false, false, false]);
    // And back, by the same install as at first.
    t.write("node_modules/p/index.js", "1");
    install(&t, "1", "packages/one");
    assert_eq!(moves(&mut t, &fourth).0, first);
}

/// The same through the whole key step, with the times of a real clock.
#[test]
fn a_key_step_notices_bytes_that_no_look_has_seen() {
    let mut t = Fixture::new();
    for name in ["edit", "put-back", "renamed"] {
        t.add(name, &[]);
        t.write(name, "old");
        t.closures.last_mut().unwrap().imports = Some(vec![std::sync::Arc::new(FileImports {
            path: name.into(),
            sha1: sha1_hex(&[b"old"]),
            static_paths: vec![],
            dynamic: vec![],
        })]);
    }
    t.pass();
    t.index();
    std::thread::sleep(Duration::from_millis(2_100));
    let old = t.index();
    for name in ["edit", "put-back", "renamed"] {
        let path = t.env.root().join(name);
        let mtime = path.metadata().unwrap().modified().unwrap();
        let from = t.env.root().join(".git/other");
        let to = if name == "renamed" { &from } else { &path };
        fs::write(to, "new").unwrap();
        if name != "edit" {
            let file = fs::File::options().write(true).open(to).unwrap();
            file.set_modified(mtime).unwrap();
        }
        if name == "renamed" {
            fs::rename(from, path).unwrap();
        }
        let Err(error) = t.refresh() else {
            panic!("{name} kept the old key");
        };
        assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock, "{error}");
        t.pass();
        let row = t.closures.iter_mut().find(|c| c.test_file.path == name);
        let module = &mut row.unwrap().imports.as_mut().unwrap()[0];
        std::sync::Arc::get_mut(module).unwrap().sha1 = sha1_hex(&[b"new"]);
        let new = t.index();
        assert_ne!(t.key(&new, name), t.key(&old, name));
    }
    // A daemon that knows nothing makes the same keys.
    let (warm, _) = (t.index(), std::mem::take::<Keying>(&mut t.keying));
    let cold = t.index();
    for name in ["edit", "put-back", "renamed"] {
        assert_eq!(t.key(&warm, name), t.key(&cold, name));
    }
}
