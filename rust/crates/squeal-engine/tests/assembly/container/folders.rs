//! Which folders of packages count, and what is refused in them. Python uses
//! some. Stable reads one, mostly the same. Of any other one the names count.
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

/// A `.pth` file can put such a folder on the path, so its names count.
#[test]
fn of_a_folder_that_neither_python_nor_stable_uses_only_the_names_count() {
    let m = Mounted::new("unused");
    let read = "[probe({}, None)[i] for i in (1, 2, 3)]";
    let held =
        "[i[2] for i in probe({}, None)[0][2] if i[1] == '.venv/lib/python3.0/site-packages']";
    for (name, cfg) in [
        ("version", m.version()),
        ("no version", "home = /opt\n".into()),
        ("empty", String::new()),
    ] {
        m.cfg(&cfg);
        let before = answer(m.ask(read));
        let other = m.other("python3.0");
        m.differ(name, || leftovers(&other));
        assert_eq!(answer(m.ask(read)), before, "{name}");
        let names = "[['outside-1.dist-info', 'retired.py', 'setup.pth']]";
        assert_eq!(answer(m.ask(held)).trim(), names, "{name}");
        let known = m.digest();
        fs::write(other.join("retired.py"), "MAPPING = {}\n").unwrap();
        assert_eq!(m.digest(), known, "{name}");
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
    leftovers(&pypy);
    answer(m.ask(DIGEST));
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
    answer(ask(&url("file:///squeal%2Fnone")));
    for name in [
        "file://LOCALHOST/squeal/none",
        "file:///squeal/none",
        "file:/squeal/none",
        "file:squeal/none",
        "file://localhost/squeal/none",
    ] {
        refused(ask(&url(name)), name);
    }
}

/// What Node's `fileURLToPath` makes of a URL, without a slash at its end.
/// Stable asks it.
const URLS: [(&str, Option<&str>); 35] = [
    ("file:///opt/x", Some("/opt/x")),
    ("file:/opt/x", Some("/opt/x")),
    ("file:opt/x", Some("/opt/x")),
    ("file:", Some("/")),
    ("file://localhost", Some("/")),
    ("file://localhost/opt/x", Some("/opt/x")),
    ("file://LOCALHOST/opt/x", Some("/opt/x")),
    ("file://l%6Fcalhost/opt/x", Some("/opt/x")),
    ("file://\u{ff4c}ocalhost/opt/x", Some("/opt/x")),
    ("file://localhost:80/opt/x", None),
    ("file://user@localhost/opt/x", None),
    ("file://localhost./opt/x", None),
    ("file://elsewhere/opt/x", None),
    ("file://127.0.0.1/opt/x", None),
    ("file:///opt%2Fx", None),
    ("file:///opt%2fx", None),
    ("file:///opt%5Cx", Some("/opt\\x")),
    ("file:///opt\\x", Some("/opt/x")),
    ("file:\\\\localhost\\opt\\x", Some("/opt/x")),
    ("file:///opt/a%20b", Some("/opt/a b")),
    ("file:///opt/a b", Some("/opt/a b")),
    ("file:///opt/%zz", None),
    ("file:///opt/%", None),
    ("file:///opt/%ff", None),
    ("file:///opt/%C3%A9", Some("/opt/\u{e9}")),
    ("file:///opt/\u{e9}", Some("/opt/\u{e9}")),
    ("file:///opt/x?q=%2F", Some("/opt/x")),
    ("file:///opt/x#f", Some("/opt/x")),
    ("file:///opt/x%3Fq", Some("/opt/x?q")),
    ("file:///opt/a/%2e%2e/x", Some("/opt/x")),
    ("file:///../x/", Some("/x")),
    ("file:///op\tt/x \n", Some("/opt/x")),
    ("file:///opt/a//x", Some("/opt/a/x")),
    ("file://C:/x", Some("/C:/x")),
    ("file:///C|/x", Some("/C:/x")),
];

/// The answers of `out`, a line of JSON for each URL.
fn known(out: Output) {
    let text = answer(out);
    let paths = text
        .lines()
        .map(|l| squeal_json::parse(l).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(paths.len(), URLS.len());
    for (path, (url, known)) in paths.iter().zip(URLS) {
        assert_eq!(path.as_str(), known, "{url:?}");
    }
}

fn urls() -> String {
    let urls = URLS.map(|(url, _)| squeal_json::Value::from(url));
    squeal_json::to_string(&squeal_json::Value::Array(urls.into()))
}

#[test]
fn a_file_url_is_read_as_node_reads_it() {
    let m = Mounted::new("node-url");
    let source = format!(
        "{PROBE}\ndef path(url):\n    try: return file_path(url)\n    except ValueError: return None"
    );
    let last = "*[json.dumps(path(u)) for u in json.loads(sys.argv[1])], sep='\\n'";
    let out = Command::new(m.env.join("bin/python"))
        .args([
            "-I",
            "-S",
            "-c",
            &format!("{source}\nprint({last})"),
            &urls(),
        ])
        .output()
        .unwrap();
    known(out);
}

#[test]
#[ignore = "requires paired Node executables"]
fn node_reads_each_file_url_as_the_table_says() {
    let script = "import {fileURLToPath} from 'node:url';import {resolve} from 'node:path';
        for(const u of JSON.parse(process.argv[1])){let p=null;try{p=resolve(fileURLToPath(u))}catch{}
        console.log(JSON.stringify(p))}";
    let out = Command::new(std::env::var_os("SQUEAL_NODE").unwrap())
        .args(["--input-type=module", "-e", script, &urls()])
        .output()
        .unwrap();
    known(out);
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
