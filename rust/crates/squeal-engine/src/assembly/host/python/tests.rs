//! What a listing after an edit takes from the one before, and what it reads.
use super::*;
use std::{fs, process::Command, sync::atomic::AtomicUsize};

struct Home(PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Home {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("squeal-listing-{}-{n}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        fs::create_dir(&dir).unwrap();
        let home = Self(dir.canonicalize().unwrap());
        fs::create_dir(home.0.join("tmp")).unwrap();
        home.write("tests/conftest.py", "");
        home.write("tests/test_a.py", "import lib\n");
        home.write("lib.py", "");
        let mut venv = Command::new("python3");
        venv.args(["-m", "venv", "--without-pip", ".venv"]);
        assert!(venv.current_dir(home.root()).status().unwrap().success());
        let lib = fs::read_dir(home.root().join(".venv/lib")).unwrap();
        let version = lib.map(|e| e.unwrap().file_name()).next().unwrap();
        let version = version.to_str().unwrap();
        for file in ["pytest/__init__.py", "pytest-9.0.0.dist-info/METADATA"] {
            home.write(&format!(".venv/lib/{version}/site-packages/{file}"), "");
        }
        home
    }
    fn root(&self) -> PathBuf {
        self.0.join("repo")
    }
    fn write(&self, path: &str, text: &str) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn tree(&self) -> Arc<WorktreeEnv> {
        let base = self.0.clone();
        let vars = [("PATH".into(), "/usr/bin:/bin".into())].into();
        let git = "/usr/bin/git".into();
        let tree = WorktreeEnv::new(self.root(), base.join("tmp"), base, git, None, vars);
        Arc::new(tree.unwrap())
    }
}
fn py() -> Project {
    Project {
        name: "py".into(),
        include: vec!["tests/test_*.py".into()],
        ..Default::default()
    }
}
/// The files of a listing, each with those of `names` that its walk has.
fn listed(d: &Discovery, names: &[&str]) -> Vec<(String, Vec<String>)> {
    let walks = d.closures.iter().map(|c| {
        let has = |name: &&&str| c.paths.iter().any(|p| **p == ***name);
        let found = names.iter().filter(has).map(|n| (*n).to_owned());
        (c.test_file.path.clone(), found.collect())
    });
    walks.collect()
}

/// Each edit's run waited for a start of Python that only gave its version
/// (032-981). Now it is asked again when its program can say something else.
#[test]
fn an_edit_does_not_ask_the_interpreter_again() {
    let (home, p, stop) = (Home::new(), py(), AtomicBool::new(false));
    let tree = home.tree();
    let mut selected = None;
    let list = |changes, selected: &mut Option<_>| {
        discover(&tree, &p, &stop, Some(changes), selected).unwrap();
        let now: &Selected<'_> = selected.as_ref().unwrap();
        now.env.interpreter.version.clone()
    };
    let says = list(1, &mut selected);
    let old = selected.as_mut().unwrap();
    Arc::get_mut(&mut old.env).unwrap().interpreter.version = "kept".into();
    let again = list(2, &mut selected);
    // Without /proc, and with a shared libpython, nothing proves an answer.
    if cfg!(target_os = "linux") && !shared_library() {
        assert_eq!(again, "kept");
    }
    let link = home.root().join(".venv/bin/python");
    let real = fs::canonicalize(&link).unwrap();
    fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(real, &link).unwrap();
    assert_eq!(list(3, &mut selected), says);
}
fn shared_library() -> bool {
    let script = "import sysconfig;print(sysconfig.get_config_var('Py_ENABLE_SHARED'))";
    let out = Command::new("python3").args(["-c", script]).output();
    out.unwrap().stdout.starts_with(b"1")
}

#[test]
fn each_listing_has_what_the_disk_has() {
    let (home, p, stop) = (Home::new(), py(), AtomicBool::new(false));
    let tree = home.tree();
    let (mut selected, mut changes) = (None, 0);
    let names = ["lib.py", "new.py", "tests/conftest.py", "conftest.py"];
    let mut list = || {
        changes += 1;
        let d = discover(&tree, &p, &stop, Some(changes), &mut selected).unwrap();
        listed(&d, &names)
    };
    let row = |file: &str, has: &[&str]| {
        let has = has.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        (format!("tests/{file}"), has)
    };
    // The walk names a conftest.py also where there is none.
    let conf = ["tests/conftest.py", "conftest.py"];
    let with = |more: &[&'static str]| [more, &conf[..]].concat();
    assert_eq!(list(), [row("test_a.py", &with(&["lib.py"]))]);

    home.write("tests/test_b.py", "import new\n");
    let b = row("test_b.py", &with(&["new.py"]));
    assert_eq!(list(), [row("test_a.py", &with(&["lib.py"])), b.clone()]);

    // An import comes and goes in a file, and one that conftest.py has is in
    // each walk.
    home.write("tests/test_a.py", "import new\n");
    assert_eq!(list(), [row("test_a.py", &with(&["new.py"])), b]);
    home.write("tests/conftest.py", "import lib\n");
    let both = with(&["lib.py", "new.py"]);
    assert_eq!(list(), [row("test_a.py", &both), row("test_b.py", &both)]);

    let tests = home.root().join("tests");
    fs::rename(tests.join("test_a.py"), tests.join("test_c.py")).unwrap();
    assert_eq!(list(), [row("test_b.py", &both), row("test_c.py", &both)]);
    fs::remove_file(tests.join("test_b.py")).unwrap();
    assert_eq!(list(), [row("test_c.py", &both)]);
}

/// Listing reads source, not a value: the call can even raise. A computed
/// declaration marks the reaching test, without losing the other imports.
#[test]
fn computed_pytest_plugins_are_learned_not_evaluated() {
    let (home, p, stop) = (Home::new(), py(), AtomicBool::new(false));
    let tree = home.tree();
    let file = TestFileRef::new("py", "tests/test_a.py");
    for value in [
        "make()",
        "names",
        "names + ['other']",
        "[n for n in names]",
        "[name]",
    ] {
        home.write(
            "tests/conftest.py",
            &format!("def make(): raise ValueError()\npytest_plugins = {value}\n"),
        );
        let d = discover(&tree, &p, &stop, None, &mut None).unwrap();
        assert_eq!(
            listed(&d, &["lib.py"]),
            [(file.path.clone(), vec!["lib.py".into()])]
        );
        assert_eq!(
            d.incomplete.get(&file),
            Some(&Gap::Learned(
                "tests/conftest.py:2: computed pytest_plugins".into()
            )),
            "{value}"
        );
    }
    for value in ["'plug,other'", "['plug', 'other']", "('plug','other')"] {
        home.write("tests/conftest.py", &format!("pytest_plugins = {value}\n"));
        let d = discover(&tree, &p, &stop, None, &mut None).unwrap();
        assert!(d.incomplete.is_empty());
        assert_eq!(
            listed(&d, &["plug.py", "other.py"])[0].1,
            ["plug.py", "other.py"]
        );
    }
}
