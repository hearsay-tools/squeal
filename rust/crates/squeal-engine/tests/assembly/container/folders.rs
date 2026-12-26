//! Which folders of packages count, and what is refused in them. Python uses
//! some. Stable reads one, mostly the same. No other one is read.
use super::*;

const DIGEST: &str = "probe({}, None)[0][1]";

fn refused(out: Output, name: &str) {
    let text = String::from_utf8(out.stderr).unwrap();
    assert!(text.contains("editable outside worktree"), "{name}: {text}");
}

/// A folder with no checkout above it, as a build stage is.
fn stage(name: &str) -> PathBuf {
    let name = format!("squeal-stage-{name}-{}", std::process::id());
    let stage = std::env::temp_dir().join(name);
    fs::create_dir(&stage).unwrap();
    stage
}

fn install(site: &Path, url: &str) {
    let dist = site.join("outside-1.dist-info");
    fs::create_dir_all(&dist).unwrap();
    let text = format!(r#"{{"url":"{url}","dir_info":{{"editable":true}}}}"#);
    fs::write(dist.join("direct_url.json"), text).unwrap();
}

/// What another Python left there: an outside editable, a hook that no parser
/// can follow, and a plugin.
fn leftovers(site: &Path) {
    install(site, "file:///squeal/none");
    fs::write(site.join("setup.pth"), "import retired\n").unwrap();
    fs::write(site.join("retired.py"), "MAPPING = dict()\n").unwrap();
    let entry = site.join("outside-1.dist-info/entry_points.txt");
    fs::write(entry, "[pytest11]\nleft = left_plugin\n").unwrap();
}

#[test]
fn a_folder_that_neither_python_nor_stable_uses_is_not_read() {
    let m = Mounted::new("unused");
    let all = "[probe({}, None)[i] for i in (1, 2, 3)], [i for i in probe({}, None)[0][2] if i[1] != '.venv/lib']";
    for (name, cfg) in [
        ("version", m.version()),
        ("no version", "home = /opt\n".into()),
        ("empty", String::new()),
    ] {
        m.cfg(&cfg);
        let before = (m.digest(), answer(m.ask(all)));
        leftovers(&m.other("python3.0"));
        assert_eq!((m.digest(), answer(m.ask(all))), before, "{name}");
        fs::remove_dir_all(m.env.join("lib/python3.0")).unwrap();
    }
}

/// Without a `pyvenv.cfg` Python uses none of them. Stable reads the only one,
/// of any name, and no test where there are two.
#[test]
fn without_a_pyvenv_cfg_the_only_folder_counts() {
    let m = Mounted::with_pytest_in_the_image("only");
    fs::remove_file(m.env.join("pyvenv.cfg")).unwrap();
    let pypy = m.other("pypy3.10");
    let before = m.digest();
    leftovers(&pypy);
    assert_eq!(m.digest(), before);
    fs::remove_dir_all(m.site.parent().unwrap()).unwrap();
    refused(m.ask(DIGEST), "the only one");
    fs::remove_dir_all(pypy.join("outside-1.dist-info")).unwrap();
    m.differ("package", || {
        fs::create_dir(pypy.join("demo-1.dist-info")).unwrap()
    });
}

/// Stable then reads the folder that the file names, and Python its own.
#[test]
fn a_pyvenv_cfg_of_another_python_makes_both_folders_count() {
    let m = Mounted::new("another");
    let named = m.other("python3.0");
    m.cfg("Version = 3.0.1\n");
    m.differ("the named one", || {
        fs::create_dir(named.join("demo-1.dist-info")).unwrap()
    });
    m.differ("the one in use", || {
        fs::create_dir(m.site.join("demo-1.dist-info")).unwrap()
    });
    install(&named, "file:///squeal/none");
    refused(m.ask(DIGEST), "the named one");
    fs::remove_dir_all(named.join("outside-1.dist-info")).unwrap();
    answer(m.ask(DIGEST));
    install(&m.site, "file:///squeal/none");
    refused(m.ask(DIGEST), "the one in use");
}

/// As stable, which reads the environment only. The release text names it.
#[test]
fn an_editable_install_of_the_system_is_not_refused() {
    let m = Mounted::with_pytest_in_the_image("system");
    m.cfg("include-system-site-packages = true\n");
    let user = m.t.0.join("user/lib").read_dir().unwrap().next().unwrap();
    let user = user.unwrap().path().join("site-packages");
    m.differ("held", || install(&user, "file:///squeal/none"));
}

#[test]
fn only_a_whole_file_url_of_this_machine_is_refused() {
    let m = Mounted::new("url");
    let ask = |text: &str| {
        install(&m.site, "");
        fs::write(m.site.join("outside-1.dist-info/direct_url.json"), text).unwrap();
        m.ask(DIGEST)
    };
    let url = |url: &str| format!(r#"{{"url":"{url}","dir_info":{{"editable":true}}}}"#);
    for text in [
        "",
        "{",
        "null",
        "[]",
        r#"{"url":"file:///none"}"#,
        r#"{"url":"file:///none","dir_info":null}"#,
        r#"{"url":7,"dir_info":{"editable":true}}"#,
        r#"{"url":"file:///none","dir_info":{"editable":1}}"#,
    ] {
        assert!(!answer(ask(text)).is_empty(), "{text}");
    }
    answer(ask(&url("https://example.invalid/none")));
    answer(ask(&url("file://elsewhere/squeal/none")));
    for name in [
        "file:///squeal/none",
        "file:/squeal/none",
        "file:squeal/none",
        "file://localhost/squeal/none",
    ] {
        refused(ask(&url(name)), name);
    }
}

/// Python runs such a hook, or goes on without it. Stable takes what it can
/// read of it.
#[test]
fn a_hook_that_cannot_be_read_keeps_no_test_from_its_run() {
    let m = Mounted::new("hook");
    fs::write(m.site.join("setup.pth"), "import \nimport hook, sys\n").unwrap();
    let of = |code: &str| {
        fs::write(m.site.join("hook.py"), code).unwrap();
        answer(m.ask("probe({}, None)[3]")).trim().to_owned()
    };
    let one = "[['one', '/1']]";
    for (code, known) in [
        ("MAPPING = {'one': '/1'}\n", one),
        (
            "MAPPING: dict[str, str] = {'one': '/1', 'two': str(2), 3: '/3', **{}}\n",
            one,
        ),
        (
            "F.map_module('one', '/1')\nF.map_module(name, '/2')\nF.map_module('three')\n",
            one,
        ),
        ("MAPPING = dict()\n", "[]"),
        ("MAPPING = ['one']\n", "[]"),
        ("MAPPING: dict\n", "[]"),
        ("MAPPING = {\n", "[]"),
        ("\0", "[]"),
    ] {
        assert_eq!(of(code), known, "{code:?}");
    }
    m.differ("text", || {
        fs::write(m.site.join("hook.py"), "MAPPING = {}\n").unwrap()
    });
}

/// No key holds the code of such a package. An empty build stage has none
/// (spec 027 D3).
#[test]
fn an_editable_install_outside_the_worktree_is_refused() {
    let m = Mounted::new("outside");
    let dist = m.site.join("demo-1.dist-info");
    let stage = stage("exception");
    fs::create_dir(&dist).unwrap();
    let of = |dir: &Path, editable: bool| {
        let url = format!(
            r#"{{"url":"file://{}","dir_info":{{"editable":{editable}}}}}"#,
            dir.display()
        );
        fs::write(dist.join("direct_url.json"), url).unwrap();
        m.ask(DIGEST)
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
