//! What stays from one question to the next in a container (032-888).
use super::*;
use std::path::Path;

fn calls(t: &Scratch) -> Vec<String> {
    let all = fs::read_to_string(t.0.join("calls")).unwrap_or_default();
    all.lines().map(str::to_owned).collect()
}
fn count(t: &Scratch, call: &str) -> usize {
    calls(t).iter().filter(|c| *c == call).count()
}
fn forget(t: &Scratch) {
    fs::write(t.0.join("calls"), "").unwrap();
}
fn engine(t: &Scratch) -> WorktreeEngine {
    let reg = fixture(t);
    allow(t, true);
    WorktreeEngine::start(reg, Seed::default(), 0).unwrap()
}
/// Until the engine has listed again.
fn relist(e: &mut WorktreeEngine, now: u64) {
    e.reconcile();
    until(|| {
        assert!(pump(e, now).is_none());
        e.control().ready
    });
}

/// Each run is followed by the question whether anything moved, and so is a
/// reader. That read the whole graph again, and each time after five checks.
#[test]
fn an_edit_is_listed_once_and_its_container_checked_once() {
    let t = Scratch::new("kept");
    let mut e = engine(&t);
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    relist(&mut e, 0);
    forget(&t);
    t.write("test_sample.py", "def test_sample(): assert False\n");
    e.reconcile();
    let fail = result(&mut e, 1);
    assert_eq!(fail.files[0].states[0].outcome, Outcome::Fail, "{fail:?}");
    relist(&mut e, 1);
    assert_eq!(count(&t, "listed"), 1, "{:?}", calls(&t));
    assert_eq!(count(&t, "payload"), 1, "{:?}", calls(&t));
    // One look before each command, and none of the five checks.
    for call in ["version", "ps", "run", "image"] {
        assert_eq!(count(&t, call), 0, "{call}: {:?}", calls(&t));
    }
    assert!(count(&t, "asked") > 0, "{:?}", calls(&t));
    e.shutdown().unwrap();
}

/// Git ignores the packages, so no change is counted when they move. Only the
/// probe can tell, also of a folder that was closed before (032-736).
#[test]
fn packages_that_moved_without_a_counted_change_are_listed_again() {
    let t = Scratch::new("kept-packages");
    let mut e = engine(&t);
    let pass = result(&mut e, 0);
    relist(&mut e, 0);
    let counted = e.status_view().withdrawals();
    forget(&t);
    let hook = crate::python::site(&t).join("extra.pth");
    fs::write(&hook, "import os; os.environ['PTH_888']='1'\n").unwrap();
    e.reconcile();
    let again = result(&mut e, 1);
    assert_eq!(e.status_view().withdrawals(), counted);
    assert_ne!(again.files[0].key, pass.files[0].key);
    assert!(count(&t, "listed") > 0, "{:?}", calls(&t));
    e.shutdown().unwrap();
}

/// A test in the container writes on the mount. That is a change like any other.
#[test]
fn a_file_that_a_test_writes_on_the_mount_is_listed() {
    written_on_the_mount("");
}
/// Git does not name this one. The run does: it imported it.
#[test]
fn an_ignored_file_that_a_test_writes_on_the_mount_is_listed() {
    written_on_the_mount("made.py\n");
}
fn written_on_the_mount(ignored: &str) {
    let t = Scratch::new("kept-written");
    let reg = fixture(&t);
    allow(&t, true);
    let known = fs::read_to_string(t.0.join("repo/.gitignore")).unwrap();
    t.write(".gitignore", &format!("{known}{ignored}"));
    t.write(
        "test_sample.py",
        "import pathlib\ntry:\n    import made\nexcept ImportError:\n    made = None\n\
         def test_sample():\n    if not made: pathlib.Path('made.py').write_text('V = 1\\n')\n",
    );
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let first = result(&mut e, 0);
    until(|| {
        pump(&mut e, 1);
        e.control().ready && e.status().files[0].current
    });
    assert!(count(&t, "listed") > 1, "{:?}", calls(&t));
    assert!(count(&t, "payload") > 1, "{:?}", calls(&t));
    assert_ne!(e.status().files[0].key, first.files[0].key);
    e.shutdown().unwrap();
}

/// `docker restart` keeps the ID. Nothing that was seen before it counts.
#[test]
fn a_restarted_container_is_checked_in_full() {
    let t = Scratch::new("kept-restarted");
    let mut e = engine(&t);
    result(&mut e, 0);
    relist(&mut e, 0);
    fs::write(t.0.join("restarted"), "").unwrap();
    forget(&t);
    relist(&mut e, 1);
    assert_eq!(count(&t, "version"), 1, "{:?}", calls(&t));
    assert_eq!(count(&t, "run"), 0, "{:?}", calls(&t));
    e.shutdown().unwrap();
}

/// The bytecode kept for the next run.
fn kept(t: &Scratch) -> Vec<PathBuf> {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).into_iter().flatten() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                walk(&entry.path(), found);
            } else if entry.path().extension().is_some_and(|e| e == "pyc") {
                found.push(entry.path());
            }
        }
    }
    let mut found = vec![];
    for run in fs::read_dir(t.0.join("tmp")).unwrap() {
        walk(&run.unwrap().path().join("cache/bytecode/abcd"), &mut found);
    }
    found
}

/// Python takes a `.pyc` by the size and the second of its source.
#[test]
fn an_edit_within_a_second_and_of_the_same_size_never_runs_old_bytecode() {
    let t = Scratch::new("kept-bytecode");
    let reg = fixture(&t);
    allow(&t, true);
    let module = t.0.join("repo/app.py");
    let write = |value: &str| {
        fs::write(&module, format!("V = {value}\n")).unwrap();
        let second = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        fs::File::options()
            .append(true)
            .open(&module)
            .unwrap()
            .set_modified(second)
            .unwrap();
    };
    write("1");
    t.write(
        "test_sample.py",
        "import app\ndef test_sample(): assert app.V == 1\n",
    );
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    for (now, value, expected) in [(0, "1", Outcome::Pass), (1, "2", Outcome::Fail)] {
        write(value);
        e.reconcile();
        let ran = result(&mut e, now);
        assert_eq!(ran.files[0].states[0].outcome, expected, "{ran:?}");
    }
    // The interpreter's own modules are kept. The venv here lies on the mount.
    let kept = kept(&t);
    let on_mount = t.0.canonicalize().unwrap().join("repo");
    let on_mount = on_mount.to_str().unwrap();
    assert!(!kept.is_empty());
    assert!(
        kept.iter().all(|p| !p.to_str().unwrap().contains(on_mount)),
        "{kept:?}"
    );
    e.shutdown().unwrap();
}

/// What `start.py` keeps of a folder of packages in the image.
#[test]
fn packages_that_lead_to_the_mount_keep_no_bytecode() {
    let t = Scratch::new("kept-links");
    let start = include_str!("../../../src/assembly/host/container/start.py");
    let (functions, _) = start.split_once("\nroot = os.getcwd()").unwrap();
    let (mount, image) = (t.0.join("mount"), t.0.join("image"));
    fs::create_dir_all(mount.join("pkg")).unwrap();
    fs::write(mount.join("pkg/x.py"), "").unwrap();
    let own = |name: &str, link: &dyn Fn(&Path)| {
        let folder = image.join(name);
        fs::create_dir_all(folder.join("real/deep")).unwrap();
        link(&folder);
        let out = Command::new("python3")
            .args(["-I", "-S", "-c"])
            .arg(format!(
                "import json,os,site,sys\n{functions}\nprint(own(*sys.argv[1:]))"
            ))
            .args([&folder, &mount])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap().trim() == "True"
    };
    use std::os::unix::fs::symlink;
    assert!(own("plain", &|_| ()));
    assert!(own("inside", &|f| symlink("deep", f.join("real/alias"))
        .unwrap()));
    let pkg = mount.join("pkg");
    assert!(!own("folder", &|f| symlink(&pkg, f.join("pkg")).unwrap()));
    assert!(!own("deep", &|f| symlink(&pkg, f.join("real/deep/pkg")).unwrap()));
    assert!(!own("file", &|f| symlink(pkg.join("x.py"), f.join("x.py"))
        .unwrap()));
    // A folder elsewhere can lead to the mount in turn.
    let other = t.0.join("other");
    fs::create_dir(&other).unwrap();
    assert!(!own("elsewhere", &|f| symlink(&other, f.join("o")).unwrap()));
    let there = mount.join("site");
    fs::create_dir(&there).unwrap();
    symlink(&there, image.join("itself")).unwrap();
    assert!(!own("itself", &|_| ()));
}

/// The same for a JS host, whose packages lie on the mount.
#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn a_js_listing_is_kept_until_its_install_moves() {
    let t = Scratch::new("kept-js");
    let reg = docker(&t);
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"],"container":"backend"}],"containers":{"backend":{"image":"demo","keyMode":"image-id"}},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    allow(&t, true);
    let js = t.reg();
    let node = js.env.session_node().unwrap();
    fs::write(
        t.0.join("js"),
        format!("{}\n", node.parent().unwrap().display()),
    )
    .unwrap();
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    relist(&mut e, 0);
    forget(&t);
    relist(&mut e, 1);
    assert_eq!(calls(&t), ["inspect"]);
    let modules = t.0.join("repo/node_modules");
    fs::create_dir_all(&modules).unwrap();
    let lock = r#"{"packages":{"node_modules/x":{"version":"1.0.0"}}}"#;
    fs::write(modules.join(".package-lock.json"), lock).unwrap();
    forget(&t);
    e.reconcile();
    until(|| {
        pump(&mut e, 2);
        count(&t, "payload") > 0
    });
    e.shutdown().unwrap();
}
