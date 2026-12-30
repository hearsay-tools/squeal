//! Each way that a new file can change where an import leads, and files beside
//! them that cannot.
use super::super::print::tests::Repo;
use super::*;
use squeal_keys::packages::{PackageImport, RunnerPackages};

const SETTINGS: &str = r#"[{"alias":[["@","src"]]}]"#;

fn edit(path: &str, kind: Change) -> InvalidatedPath {
    let path = path.into();
    InvalidatedPath { path, kind }
}

/// Of a test that imports `src/a.ts`, a folder by its index, one by its
/// manifest, a package and files that are not there.
fn walk() -> Closure {
    let paths = [
        "a.test.ts",
        "src/a.ts",
        "src/dir/index.ts",
        "src/late.js.jsx",
        "packages/p/main.js",
        "packages/p/package.json",
        "tools/package.json",
        "src/nowhere",
        "src/nowhere.ts",
        "src/nowhere/index.ts",
        "linked/gone.ts",
    ];
    let package = |name: &str| PackageImport {
        from: "src".into(),
        name: name.into(),
        manifest: false,
    };
    Closure {
        test_file: TestFileRef::new("app", "a.test.ts"),
        paths: paths.map(Into::into).into(),
        packages: Some(RunnerPackages {
            imports: vec![package("installed"), package("not-there")],
            ..RunnerPackages::default()
        }),
        imports: Some(vec![]),
        globs: None,
        own_walk: false,
    }
}

fn repo(name: &str) -> Repo {
    let r = Repo::new(&format!("came-{name}"));
    r.write("src/dir/index.ts", "");
    r.write("src/dir/other.ts", "");
    r.write("lib/x.ts", "");
    r.write("lone.ts", "");
    r.link("to-lone.ts", "lone.ts");
    let exports = r#"{"name":"tools","exports":{"./*":{"node":"./n/*.js","default":"./d/*.js"},"./one/*":"./one/*.js"},
        "browser":{"./x.js":"./shim.js"}}"#;
    r.write("tools/package.json", exports);
    r
}

fn environment(targets: &[&str], folders: &[&str]) -> Environment {
    let list = |all: &[&str]| all.iter().map(|&s| s.to_owned()).collect::<Vec<_>>();
    let text = squeal_json::object! {
        "project"=>"app","runnerName"=>"vitest","runnerVersion"=>"4","adapterVersion"=>"1",
        "resolvedConfig"=>"{}","files"=>squeal_json::array![],
        "walks"=>squeal_json::object!{"settings"=>SETTINGS,"targets"=>list(targets),"folders"=>list(folders)}
    };
    squeal_wire::runner::environment_entry(&text, &Default::default()).unwrap()
}

/// Whether these new files end the walk. None: any walk.
fn ends(r: &Repo, changes: &[InvalidatedPath], walk: &Closure) -> Option<bool> {
    let e = environment(&["alias", "fresh", "src/named.ts"], &["public"]);
    let mut came = Came::of(&r.0, changes)?;
    let ended = came.ends([walk].into_iter(), &[e]);
    Some(ended.contains(&walk.test_file))
}

#[test]
fn a_new_file_ends_the_walks_that_it_can_lead_elsewhere() {
    let cases: &[(&str, Option<bool>)] = &[
        // Nothing that the walk asked for.
        ("src/other.ts", Some(false)),
        ("src/a.test.ts", Some(false)),
        ("src/new/deep/a.ts", Some(false)),
        ("docs/a.md", Some(false)),
        ("b.test.ts", Some(false)),
        ("packages/p/extra.js", Some(false)),
        // A folder does not win over the file of its name.
        ("src/a/x.ts", Some(false)),
        ("src/a/index.ts", Some(false)),
        // The same name with another ending, or in other letters.
        ("src/a.js", Some(true)),
        ("src/a", Some(true)),
        ("src/A.tsx", Some(true)),
        // The source of a script that another ending had answered for.
        ("src/late.ts", Some(true)),
        ("src/dir/index.js", Some(true)),
        // Beside a folder of the name: it can hold links.
        ("src/dir.ts", None),
        // What an import that led nowhere looked for.
        ("src/nowhere.ts", Some(true)),
        ("src/nowhere.mjs", Some(true)),
        ("src/nowhere/index.ts", Some(true)),
        // The name is a folder now.
        ("src/nowhere/x.ts", Some(true)),
        // A target of a manifest above the walk, there or not.
        ("packages/p/es.js", Some(true)),
        ("tools/shim.js", Some(true)),
        // The first of several targets of a pattern.
        ("tools/n/any.js", Some(true)),
        // A pattern with one target: the walk names what it led to.
        ("tools/one/any.js", Some(false)),
        // What an alias names, and what the server gives.
        ("alias.ts", None),
        ("alias/index.js", Some(true)),
        ("alias/x.ts", Some(false)),
        ("fresh.ts", Some(true)),
        ("fresh/x.ts", Some(true)),
        ("src/named.js", Some(true)),
        ("src/named/x.ts", Some(true)),
        ("public/a.js", Some(true)),
        // A manifest, a setting and a package.
        ("src/package.json", None),
        ("src/tsconfig.json", None),
        ("vite.config.ts", None),
        ("docs/base.json", None),
        ("node_modules/not-there/index.js", None),
        // A walk names what a link leads to, and not the link.
        ("to-lone.js", None),
    ];
    for (at, (path, expected)) in cases.iter().enumerate() {
        let r = repo(&format!("case{at}"));
        let _ = fs::remove_file(r.0.join(path));
        r.write(path, "");
        let came = [edit(path, Change::Add)];
        assert_eq!(ends(&r, &came, &walk()), *expected, "{path}");
        // Beside another one, and beside an edit.
        r.write("src/other.ts", "");
        let [came] = came;
        let all = [
            edit("src/a.ts", Change::Change),
            edit("src/other.ts", Change::Add),
            came,
        ];
        assert_eq!(ends(&r, &all, &walk()), *expected, "{path} beside others");
    }
}

/// `src/x` may lead to a file that the runner told us of by its real name only.
#[test]
fn a_name_behind_a_link_is_never_kept() {
    let r = repo("behind");
    r.write("lib/other.ts", "");
    let came = [edit("lib/other.ts", Change::Add)];
    assert_eq!(ends(&r, &came, &walk()), Some(false));
    r.link("linked", "lib");
    assert_eq!(ends(&r, &came, &walk()), Some(true));
}

#[test]
fn a_package_that_a_new_file_can_be_in_ends_the_walk() {
    let r = repo("packages");
    r.write("src/other.ts", "");
    r.write("src/package.json", r#"{"name":"own"}"#);
    let came = [edit("src/other.ts", Change::Add)];
    let from = |dir: &str, name: &str| {
        let mut walk = walk();
        let all = walk.packages.as_mut().unwrap();
        all.imports[0].from = dir.into();
        all.imports[0].name = name.into();
        ends(&r, &came, &walk)
    };
    assert_eq!(from("src", "installed"), Some(false));
    assert_eq!(from("packages/p", "dep"), Some(false));
    // An alias to a file that was not there.
    assert_eq!(from("src", "@"), Some(true));
    // A link to a folder of the project, and the importer's own name.
    assert_eq!(from("src", "p"), Some(true));
    assert_eq!(from("src", "own"), Some(true));
    assert_eq!(from("lib", "own"), Some(false));
}

#[test]
fn a_walk_that_does_not_say_what_led_it_is_never_kept() {
    let r = repo("unknown");
    r.write("src/other.ts", "");
    let came = [edit("src/other.ts", Change::Add)];
    let with = |edit: fn(&mut Closure)| {
        let mut walk = walk();
        edit(&mut walk);
        ends(&r, &came, &walk)
    };
    assert_eq!(with(|_| ()), Some(false));
    assert_eq!(with(|w| w.own_walk = true), Some(true));
    assert_eq!(with(|w| w.globs = Some(vec![])), Some(true));
    assert_eq!(with(|w| w.imports = None), Some(true));
    assert_eq!(with(|w| w.packages = None), Some(true));
    assert_eq!(with(|w| w.test_file.project = "else".into()), Some(true));
    // A project whose plugins nobody looked at.
    let mut e = environment(&[], &[]);
    e.walks = None;
    let mut came = Came::of(&r.0, &came).unwrap();
    let ended = came.ends([&walk()].into_iter(), &[e]);
    assert_eq!(ended.len(), 1);
}

#[test]
fn what_is_no_new_file_ends_every_walk() {
    let r = repo("kinds");
    let of = |path: &str, kind| Came::of(&r.0, &[edit(path, kind)]).is_some();
    assert!(of("lib/x.ts", Change::Add));
    assert!(of("lib/x.ts", Change::Change));
    for kind in [Change::Delete, Change::NamedTouch] {
        assert!(!of("lib/x.ts", kind), "{kind:?}");
    }
    // Gone again, a folder, a link.
    for path in ["lib/y.ts", "lib", "to-lone.ts", "near"] {
        assert!(!of(path, Change::Add), "{path}");
    }
}

/// Probe only: one question a line.
#[test]
#[ignore = "a probe asks it"]
fn judges() {
    let shared = squeal_wire::runner::Shared::default();
    let list = |v: &Value| match v {
        Value::Array(all) => all.iter().cloned().collect::<Vec<_>>(),
        _ => vec![],
    };
    for line in std::io::stdin().lines() {
        let v = squeal_json::parse(&line.unwrap()).unwrap();
        let root = PathBuf::from(v["root"].as_str().unwrap());
        let changes: Vec<_> = list(&v["added"]).iter().map(|p| edit(p.as_str().unwrap(), Change::Add)).collect();
        let envs: Vec<_> = list(&v["environments"]).iter()
            .map(|e| squeal_wire::runner::environment_entry(e, &shared).unwrap()).collect();
        let walks: Vec<_> = list(&v["closures"]).into_iter().map(|c| {
            let file = TestFileRef::from_json(&c["testFile"]).unwrap();
            squeal_wire::runner::closure(c, file, &shared).unwrap()
        }).collect();
        match Came::of(&root, &changes) {
            None => println!("JUDGED null"),
            Some(mut came) => {
                let ended = came.ends(walks.iter(), &envs);
                let ended: Vec<_> = ended.iter().map(|f| f.path.to_string()).collect();
                println!("JUDGED {}", ended.join("|"));
            }
        }
    }
}
