//! What the digest of a Python environment says of its worktree (032-736).
use super::*;
use crate::python;
use std::{
    collections::BTreeSet,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Output,
};

const PROBE: &str = include_str!("../../../src/assembly/host/container/probe.py");

/// What `last` prints after the probe `source`, under the Python of `image`.
fn print(source: &str, image: &Path, root: &Path, path: &str, last: &str) -> Output {
    Command::new(image.join(".venv/bin/python"))
        .args(["-I", "-S", "-c"])
        .arg(format!("{source}\nprint({last})"))
        .current_dir(root)
        .env("PYTHONPATH", path)
        .env("PYTHONUSERBASE", root.parent().unwrap().join("user"))
        .output()
        .unwrap()
}

fn answer(out: Output) -> String {
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// The digest that a container of `image` gives at `root`.
fn digest(image: &Path, root: &Path, path: &str) -> String {
    answer(print(PROBE, image, root, path, "probe({}, None)[0][1]"))
}

/// Two builds of an image can name the worktree that each is for, and differ in
/// more than any key holds. Stable keys the variable as it is.
#[test]
fn a_variable_that_names_its_worktree_tells_two_apart() {
    let t = Scratch::new("digest");
    python::python(&t);
    let image = t.0.join("repo");
    let roots = ["one", "two"].map(|name| {
        let root = t.0.join(name);
        fs::create_dir(&root).unwrap();
        root.canonicalize().unwrap()
    });
    let [one, two] = roots
        .each_ref()
        .map(|r| digest(&image, r, &format!("{}/src", r.display())));
    assert_ne!(one, two);
    let [one, two] = roots.each_ref().map(|r| digest(&image, r, "/image/src"));
    assert_eq!(one, two);
    // So with the text of the configuration.
    let of = |r: &PathBuf, text: &str| {
        fs::write(r.join("pytest.ini"), text).unwrap();
        let last = "probe({}, 'pytest.ini')[0][1]";
        answer(print(PROBE, &image, r, "", last))
    };
    let [one, two] = roots.each_ref().map(|r| {
        let text = format!("[pytest]\ncache_dir = {}/cache\n", r.display());
        of(r, &text)
    });
    assert_ne!(one, two);
    let [one, two] = roots.each_ref().map(|r| of(r, "[pytest]\n"));
    assert_eq!(one, two);
}

/// One environment, mounted at one path.
struct Mounted {
    t: Scratch,
    root: PathBuf,
    env: PathBuf,
    site: PathBuf,
}

impl Mounted {
    fn new(name: &str) -> Self {
        let t = Scratch::new(name);
        python::python(&t);
        let root = t.0.join("repo").canonicalize().unwrap();
        let (env, site) = (root.join(".venv"), python::site(&t).canonicalize().unwrap());
        Self { t, root, env, site }
    }

    fn digest(&self) -> String {
        digest(&self.root, &self.root, "")
    }

    /// An image whose Python has pytest itself, in its user site.
    fn with_pytest_in_the_image(name: &str) -> Self {
        let m = Self::new(name);
        let ask = [
            "-I",
            "-S",
            "-c",
            "import site;print(site.getusersitepackages())",
        ];
        let out = Command::new(m.env.join("bin/python"))
            .args(ask)
            .env("PYTHONUSERBASE", m.t.0.join("user"))
            .output()
            .unwrap();
        let user = PathBuf::from(answer(out).trim());
        fs::create_dir_all(user.join("pytest-1.dist-info")).unwrap();
        fs::create_dir(user.join("pytest")).unwrap();
        fs::write(user.join("pytest/__init__.py"), "").unwrap();
        m
    }

    /// The digests before and after a change.
    fn differ(&self, name: &str, change: impl FnOnce()) {
        let before = self.digest();
        assert_eq!(self.digest(), before, "{name}");
        change();
        assert_ne!(self.digest(), before, "{name}");
    }
}

/// Stable keys these files as they are (review of 736, B1).
#[test]
fn the_digest_tells_line_ends_apart() {
    let m = Mounted::new("line-ends");
    let dist = m.site.join("demo-1.dist-info");
    fs::create_dir(&dist).unwrap();
    let url = r#"{"url":"file:///opt/pkg","dir_info":{}}"#;
    for (file, line) in [
        (
            m.env.join("pyvenv.cfg"),
            "include-system-site-packages = false",
        ),
        (m.site.join("demo.pth"), "# installed"),
        (dist.join("direct_url.json"), url),
        (dist.join("entry_points.txt"), "[pytest11]"),
    ] {
        for end in ["\r\n", "\r"] {
            fs::write(&file, format!("{line}\n")).unwrap();
            m.differ(&format!("{} {end:?}", file.display()), || {
                fs::write(&file, format!("{line}{end}")).unwrap();
            });
        }
    }
}

#[test]
fn the_digest_tells_line_ends_of_the_configuration_apart() {
    let m = Mounted::new("config-ends");
    let of = |text: &str| {
        fs::write(m.root.join("pytest.ini"), text).unwrap();
        let last = "probe({}, 'pytest.ini')[0][1]";
        answer(print(PROBE, &m.root, &m.root, "", last))
    };
    let known = ["[pytest]\n", "[pytest]\r\n", "[pytest]\r"].map(of);
    assert_eq!(BTreeSet::from(known).len(), 3);
}

/// Python takes an empty `pyvenv.cfg` as one of a venv, with the packages of
/// the system in reach as well (review of 736, B2).
#[test]
fn an_empty_pyvenv_cfg_is_one_of_a_venv() {
    for in_image in [true, false] {
        let m = if in_image {
            Mounted::with_pytest_in_the_image("empty-cfg-image")
        } else {
            Mounted::new("empty-cfg-mount")
        };
        if in_image {
            fs::remove_dir_all(m.site.join("pytest")).unwrap();
        }
        fs::write(m.env.join("pyvenv.cfg"), "").unwrap();
        m.differ(&format!("package, pytest in the image: {in_image}"), || {
            fs::create_dir(m.site.join("demo-1.dist-info")).unwrap();
        });
    }
}

/// So does one without the setting.
#[test]
fn a_pyvenv_cfg_without_the_setting_leaves_the_system_in_reach() {
    let m = Mounted::with_pytest_in_the_image("no-setting");
    let user = m.t.0.join("user/lib").read_dir().unwrap().next().unwrap();
    let package = user.unwrap().path().join("site-packages/demo-1.dist-info");
    fs::write(m.env.join("pyvenv.cfg"), "home = /opt\n").unwrap();
    m.differ("package of the system", || {
        fs::create_dir(package).unwrap();
    });
}

#[test]
fn the_digest_tells_missing_empty_and_broken_apart() {
    let m = Mounted::with_pytest_in_the_image("missing");
    let cfg = m.env.join("pyvenv.cfg");
    fs::write(&cfg, "").unwrap();
    m.differ("pyvenv.cfg", || fs::remove_file(&cfg).unwrap());
    // Stable holds the packages beside the interpreter also without the file.
    m.differ("package without a pyvenv.cfg", || {
        fs::create_dir(m.site.join("demo-1.dist-info")).unwrap();
    });
    let pth = m.site.join("demo.pth");
    fs::write(&pth, "").unwrap();
    m.differ("link to nothing", || {
        fs::remove_file(&pth).unwrap();
        symlink("nowhere", &pth).unwrap();
    });
    fs::remove_file(&pth).unwrap();
    fs::write(&pth, b"# \xe9\n").unwrap();
    m.differ("bytes that are not UTF-8", || {
        fs::write(&pth, b"# \xe8\n").unwrap();
    });
}

/// Also where the file is all that differs: no other folder has packages.
#[test]
fn a_missing_pyvenv_cfg_is_not_an_empty_one() {
    let m = Mounted::new("missing-alone");
    let none = "site.getsitepackages = lambda *_: []\nsite.getusersitepackages = lambda: '/none'";
    let source = format!("{PROBE}\n{none}");
    let of = || {
        answer(print(
            &source,
            &m.root,
            &m.root,
            "",
            "probe({}, None)[0][1]",
        ))
    };
    fs::write(m.env.join("pyvenv.cfg"), "").unwrap();
    let empty = of();
    fs::remove_file(m.env.join("pyvenv.cfg")).unwrap();
    assert_ne!(of(), empty);
}

/// Two names that differ in case are two plugins, and a name can come twice.
#[test]
fn each_entry_point_is_a_plugin_of_the_graph() {
    let m = Mounted::new("plugins");
    let dist = m.site.join("demo-1.dist-info");
    fs::create_dir(&dist).unwrap();
    let text = "[other]\nx = no\n[pytest11]\r\nDemo = one\ndemo = two:hook\na:b = three\n# c = no\ndemo = four\n";
    fs::write(dist.join("entry_points.txt"), text).unwrap();
    let plugins = answer(print(PROBE, &m.root, &m.root, "", "*probe({}, None)[2]"));
    let mut plugins = plugins.split_whitespace().collect::<Vec<_>>();
    plugins.retain(|p| ["one", "two", "three", "four", "no"].contains(p));
    assert_eq!(plugins, ["one", "two", "three", "four"]);
}

/// No key holds the code of such a package. An empty build stage has none
/// (spec 027 D3).
#[test]
fn an_editable_install_outside_the_worktree_is_refused() {
    let m = Mounted::new("outside");
    let dist = m.site.join("demo-1.dist-info");
    // Not below this checkout: a stage lies in none.
    let stage = std::env::temp_dir().join(format!("squeal-stage-{}", std::process::id()));
    fs::create_dir(&dist).unwrap();
    fs::create_dir(&stage).unwrap();
    let of = |dir: &Path, editable: bool| {
        let url = format!(
            r#"{{"url":"file://{}","dir_info":{{"editable":{editable}}}}}"#,
            dir.display()
        );
        fs::write(dist.join("direct_url.json"), url).unwrap();
        print(PROBE, &m.root, &m.root, "", "probe({}, None)[0][1]")
    };
    let refused = |out: Output, name: &str| {
        let text = String::from_utf8(out.stderr).unwrap();
        assert!(text.contains("editable outside worktree"), "{name}: {text}");
    };
    answer(of(&m.root, true));
    answer(of(&stage, false));
    refused(of(&stage, true), "without a RECORD");
    fs::write(dist.join("RECORD"), "demo.pth,,\n").unwrap();
    fs::write(m.site.join("demo.pth"), format!("{}\n", stage.display())).unwrap();
    fs::write(stage.join("README"), "").unwrap();
    answer(of(&stage, true));
    fs::write(m.site.join("demo.pth"), "# none\n").unwrap();
    fs::write(stage.join("demo.py"), "").unwrap();
    refused(of(&stage, true), "with code");
    fs::remove_file(stage.join("demo.py")).unwrap();
    fs::write(m.site.join("demo.pth"), format!("{}\n", m.root.display())).unwrap();
    refused(of(&stage, true), "with the path of code");
    fs::write(m.site.join("demo.pth"), format!("{}\n", stage.display())).unwrap();
    fs::create_dir(stage.join(".git")).unwrap();
    refused(of(&stage, true), "a checkout");
    fs::remove_dir(stage.join(".git")).unwrap();
    let finder = "__editable___demo_1_finder";
    fs::write(
        m.site.join("demo.pth"),
        format!("import {finder}; {finder}.install()\n"),
    )
    .unwrap();
    let code = |map: &str| {
        let text = format!("MAPPING: dict[str, str] = {map}\nNAMESPACES = {{}}\n");
        fs::write(m.site.join(format!("{finder}.py")), text).unwrap();
    };
    code("{}");
    answer(of(&stage, true));
    code("{'demo': '/opt/demo'}");
    refused(of(&stage, true), "a finder with a module");
    fs::remove_dir_all(stage).unwrap();
}

/// A result under a digest of beta.81 or before can be one of the other file.
#[test]
fn every_digest_changed_once() {
    let m = Mounted::new("mark");
    let mark = PROBE.lines().find(|l| l.starts_with("MARK = ")).unwrap();
    let before = PROBE.replacen(mark, "MARK = ''", 1);
    let before = answer(print(
        &before,
        &m.root,
        &m.root,
        "",
        "probe({}, None)[0][1]",
    ));
    assert_ne!(m.digest(), before);
}
