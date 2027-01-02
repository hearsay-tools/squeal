//! One change for each part of the fingerprint, and that no other part sees it.
use super::*;
use std::os::unix::fs::symlink;

/// A worktree with a walk over `src/a.ts` and what it leads to.
pub(in crate::assembly::shared_walks) struct Repo(pub PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(in crate::assembly::shared_walks) const PATHS: [&str; 5] = [
    "a.test.ts",
    "src/a.ts",
    "src/late.js.jsx",
    "packages/p/main.js",
    "packages/p/lib/x.js",
];

impl Repo {
    pub fn empty(name: &str) -> Self {
        let name = format!("squeal-walks-{}-{name}", std::process::id());
        let root = std::env::temp_dir().canonicalize().unwrap().join(name);
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        Self(root)
    }
    pub fn new(name: &str) -> Self {
        let repo = Self::empty(name);
        for (path, text) in [
            ("a.test.ts", "import './src/a';"),
            ("src/a.ts", "import 'p';"),
            ("src/index.ts", ""),
            ("src/late.js.jsx", ""),
            ("packages/p/main.js", ""),
            ("packages/p/lib/x.js", ""),
            (
                "packages/p/package.json",
                r#"{"main":"./main.js","module":"es.js"}"#,
            ),
            ("packages/q/index.js", ""),
            ("packages/p/node_modules/dep/index.js", ""),
            ("alias/index.ts", ""),
            ("package.json", r#"{"type":"module"}"#),
            ("node_modules/.pnpm/lock.yaml", "lockfileVersion: '9.0'\n"),
            ("node_modules/installed/index.js", ""),
            ("conf/base.json", "{}"),
            (
                "conf/tsconfig.json",
                r#"{"extends":"./base","references":[{"path":"build.json"},{"path":"../"}]}"#,
            ),
            ("conf/build.json", r#"{"extends":["./strict.json"]}"#),
            ("conf/strict.json", "{}"),
            ("conf/other.json", "{}"),
            ("apart/x.txt", ""),
            ("public/logo.svg", ""),
            (".env", "A=1"),
        ] {
            repo.write(path, text);
        }
        repo.link("node_modules/p", "../packages/p");
        repo.link("src/tsconfig.json", "../conf/other.json");
        repo.link("near", "apart");
        repo
    }
    pub fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    pub fn link(&self, path: &str, to: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let _ = fs::remove_file(&path);
        symlink(to, path).unwrap();
    }
    fn remove(&self, path: &str) {
        let path = self.0.join(path);
        fs::remove_file(&path)
            .or_else(|_| fs::remove_dir_all(&path))
            .unwrap();
    }

    /// Each part by its name.
    fn parts(&self) -> Decided<HashMap<String, Digest>> {
        let mut tree = Tree::new(&self.0)?;
        let mut parts = HashMap::from([
            ("whole".into(), tree.whole()?),
            ("served".into(), tree.served("public")?),
            ("files".into(), tree.files(&[".env".into()])?),
        ]);
        let all = print(&mut tree, PATHS)?;
        parts.insert("print".into(), all.print);
        for (at, ask) in tree.asks.iter().enumerate() {
            if let Some(Ok(answer)) = &tree.answers[at] {
                parts.insert(format!("{ask:?}"), answer.digest);
            }
        }
        Ok(parts)
    }
}

/// With an alias, and each path as a module that was read.
fn print<'a, const N: usize>(tree: &mut Tree, paths: [&'a str; N]) -> Decided<Printed> {
    let aliases = Aliases::of(r#"[{"alias":[["@","alias"]]}]"#);
    let rules = Rules {
        project: "app",
        folder: "",
        aliases: &aliases,
        targets: &["alias".into()],
    };
    tree.print(paths, [], paths, &rules)
}

type Change = (&'static str, fn(&Repo), &'static [&'static str]);

/// The parts that see it. `print` is the sum of the answers.
const CHANGES: &[Change] = &[
    (
        "other bytes in a file of the walk",
        |r| r.write("src/a.ts", "import 'q';"),
        &["Bytes(\"src/a.ts\")", "print"],
    ),
    (
        "another ending for the same name",
        |r| r.write("src/a.js", ""),
        &["Near(\"src/a\")", "Near(\"src/a.ts\")", "print"],
    ),
    (
        "the source of a script that another ending had answered for",
        |r| r.write("src/late.ts", ""),
        &["Near(\"src/late.js.jsx\")", "print"],
    ),
    (
        "a folder with the name of a file",
        |r| r.write("src/a/x.ts", ""),
        &["Near(\"src/a\")", "Near(\"src/a.ts\")", "print"],
    ),
    (
        "the same name in other letters",
        |r| r.write("src/A.ts", ""),
        &["Near(\"src/a\")", "Near(\"src/a.ts\")", "print"],
    ),
    (
        "another index of a folder that an alias names",
        |r| r.write("alias/index.js", ""),
        &["Near(\"alias\")", "print"],
    ),
    (
        "a file beside the folder that an alias names",
        |r| r.write("alias.ts", ""),
        &["Near(\"alias\")", "print"],
    ),
    (
        "a manifest that leads elsewhere",
        |r| {
            r.write(
                "packages/p/package.json",
                r#"{"main":"./lib/x.js","module":"es.js"}"#,
            )
        },
        &["Folder(\"packages/p\")", "print"],
    ),
    (
        "a file that a manifest names comes",
        |r| r.write("packages/p/es.js", ""),
        &["Near(\"packages/p/es.js\")", "print"],
    ),
    (
        "another file through a linked tsconfig",
        |r| r.write("conf/other.json", r#"{"compilerOptions":{}}"#),
        &["Folder(\"src\")", "print", "whole"],
    ),
    (
        "a nearer package",
        |r| r.write("packages/p/node_modules/new/index.js", ""),
        &["Folder(\"packages/p\")", "print"],
    ),
    (
        "a nearer package of a scope",
        |r| r.write("packages/p/node_modules/@s/new/index.js", ""),
        &["Folder(\"packages/p\")", "print"],
    ),
    (
        "a package that is another folder of the worktree",
        |r| r.link("node_modules/p", "../packages/q"),
        &["Folder(\"\")", "print"],
    ),
    (
        "a file beside a link",
        |r| r.write("near.ts", ""),
        &["Near(\"near\")", "print"],
    ),
    (
        "a tsconfig far from the walk",
        |r| r.write("packages/q/tsconfig.json", "{}"),
        &["whole"],
    ),
    (
        "what a tsconfig extends",
        |r| r.write("conf/base.json", r#"{"compilerOptions":{}}"#),
        &["whole"],
    ),
    (
        "a file that a tsconfig would extend comes first",
        |r| r.write("conf/base/tsconfig.json", "{}"),
        &["whole"],
    ),
    (
        "what a tsconfig refers to, of any name",
        |r| r.write("conf/build.json", r#"{"compilerOptions":{}}"#),
        &["whole"],
    ),
    (
        "what the config that a tsconfig refers to extends",
        |r| r.write("conf/strict.json", r#"{"compilerOptions":{}}"#),
        &["whole"],
    ),
    (
        "a public file with the name of an import",
        |r| r.write("public/src/a.ts", ""),
        &["served"],
    ),
    (
        "public is a file",
        |r| {
            r.remove("public");
            r.write("public", "");
        },
        &["served"],
    ),
    ("public is gone", |r| r.remove("public"), &["served"]),
    (
        "settings that no walk names",
        |r| r.write(".env", "A=2"),
        &["files"],
    ),
];

#[test]
fn each_part_alone_sees_a_change() {
    // Where names differ by their letters only, this one is no other file.
    let letters = {
        let r = Repo::new("letters");
        fs::metadata(r.0.join("SRC")).is_err()
    };
    for (n, (what, change, seen)) in CHANGES.iter().enumerate() {
        if *what == "the same name in other letters" && !letters {
            continue;
        }
        let r = Repo::new(&format!("part-{n}"));
        let before = r.parts().unwrap();
        assert_eq!(before, r.parts().unwrap(), "{what}: nothing changed");
        change(&r);
        let after = r.parts().unwrap();
        // A new question alone would not do: it must be an old one's answer.
        let mut moved: Vec<_> = (before.iter())
            .filter(|(part, digest)| after.get(*part) != Some(digest))
            .map(|(part, _)| part.as_str())
            .collect();
        moved.sort_unstable();
        assert_eq!(moved, *seen, "{what}");
    }
}

/// The time of the newest part tells whether it was so when a walk was made.
#[test]
fn each_change_is_newer_than_the_print_before_it() {
    let print = |r: &Repo| {
        let mut tree = Tree::new(&r.0).unwrap();
        tree.whole().unwrap();
        super::tests::print(&mut tree, PATHS).unwrap().changed
    };
    for (n, (what, change, seen)) in CHANGES.iter().enumerate() {
        if !seen.contains(&"print") {
            continue;
        }
        let r = Repo::new(&format!("time-{n}"));
        let before = print(&r);
        std::thread::sleep(std::time::Duration::from_millis(20));
        change(&r);
        assert!(print(&r) > before, "{what}");
    }
}

/// The look for each package alone, without what else tells of a folder.
#[test]
fn a_package_that_only_a_folder_above_has_is_not_decided() {
    let r = Repo::new("above");
    let whole = Tree::new(&r.0).unwrap();
    let there = whole.found("src", "installed").unwrap().digest;
    let nowhere = whole.found("src", "none").unwrap().digest;
    r.write("node_modules/none/index.js", "");
    let now = whole.found("src", "none").unwrap().digest;
    assert!(there != nowhere && nowhere != now);
    // As a worktree that lies inside another one.
    let inner = Tree::new(&r.0.join("src")).unwrap();
    assert!(inner.found("", "installed").is_err());
}

#[test]
fn the_same_files_elsewhere_are_the_same() {
    let (a, b) = (Repo::new("here"), Repo::new("there"));
    // A link by its whole name into its own worktree, too.
    for r in [&a, &b] {
        let to = r.0.join("packages/q");
        r.link("own", to.to_str().unwrap());
    }
    assert_eq!(a.parts().unwrap(), b.parts().unwrap());
    b.link("own", a.0.join("packages/q").to_str().unwrap());
    assert_ne!(a.parts().unwrap(), b.parts().unwrap());
}

/// The main checkout has a folder `.git`, a linked worktree a file.
#[test]
fn a_linked_worktree_is_the_same_as_the_main_checkout() {
    let (main, linked) = (Repo::new("main"), Repo::new("linked"));
    main.write(".git/HEAD", "ref: refs/heads/main");
    linked.write(".git", "gitdir: elsewhere");
    for r in [&main, &linked] {
        r.write(".hidden/skills/readme.md", "");
        r.link(".hidden/skills/x", "../../apart");
        r.link(".shown", "apart");
    }
    assert_eq!(main.parts().unwrap(), linked.parts().unwrap());
    linked.write(".shown.ts", "");
    assert_ne!(main.parts().unwrap(), linked.parts().unwrap());
}

#[test]
fn what_cannot_be_compared_is_undecided() {
    type Case = (&'static str, fn(&Repo));
    let cases: &[Case] = &[
        ("another checkout holds a file of the walk", |r| {
            r.write("packages/p/.git", "gitdir: x");
        }),
        ("a manifest with a pattern of several targets", |r| {
            r.write(
                "packages/p/package.json",
                r#"{"exports":{"./*":["./a/*.js","./b/*.js"]}}"#,
            );
        }),
        ("the packages are another worktree's", |r| {
            r.remove("packages/p/node_modules");
            r.link("packages/p/node_modules", "../../node_modules");
        }),
        ("packages in an archive", |r| r.write(".pnp.cjs", "")),
        ("a tsconfig extends what is not installed", |r| {
            r.write("conf/tsconfig.json", r#"{"extends":"@no/such"}"#);
        }),
        ("a tsconfig extends a file by its whole name", |r| {
            r.write("conf/tsconfig.json", r#"{"extends":"/etc/base.json"}"#);
        }),
        ("a tsconfig extends a file through a package", |r| {
            let text = r#"{"extends":"installed/../../conf/base.json"}"#;
            r.write("conf/tsconfig.json", text);
        }),
        ("a tsconfig refers to a file by its whole name", |r| {
            let text = r#"{"references":[{"path":"/etc/base.json"}]}"#;
            r.write("conf/tsconfig.json", text);
        }),
        ("a tsconfig refers to nothing that is a name", |r| {
            r.write("conf/tsconfig.json", r#"{"references":[{"path":1}]}"#);
        }),
        (
            "a linked tsconfig extends a file beside it or its target",
            |r| {
                r.write("conf/other.json", r#"{"extends":"./base"}"#);
            },
        ),
        ("a tsconfig that cannot be read", |r| {
            r.write("conf/tsconfig.json", "{");
        }),
    ];
    for (n, (what, change)) in cases.iter().enumerate() {
        let r = Repo::new(&format!("undecided-{n}"));
        change(&r);
        assert_eq!(r.parts(), Err(Undecided), "{what}");
    }
}

#[test]
fn a_package_is_one_that_is_installed() {
    let r = Repo::new("package");
    let tree = Tree::new(&r.0).unwrap();
    let is = |dir: &str, name: &str| tree.package(dir, name).unwrap();
    assert!(is("src", "installed"));
    assert!(is("packages/p/lib", "dep"));
    assert!(!is("packages/q", "dep"));
    // A folder of the worktree through a link, and none at all.
    assert!(!is("", "p"));
    assert!(!is("", "none"));
}

/// Whatever one import can mean is near all else that it can mean.
#[test]
fn the_names_that_an_import_can_mean_are_near_each_other() {
    const ENDINGS: [&str; 9] = [
        "", ".js", ".mjs", ".cjs", ".jsx", ".ts", ".tsx", ".json", ".css",
    ];
    let of = |import: &str| -> BTreeSet<String> {
        let mut all: BTreeSet<_> = ENDINGS.iter().map(|e| format!("{import}{e}")).collect();
        for script in [".js", ".mjs", ".cjs", ".jsx"] {
            if let Some(own) = import.strip_suffix(script) {
                all.extend([".ts", ".tsx", ".mts", ".cts"].map(|e| format!("{own}{e}")));
            }
        }
        all
    };
    let twice = ENDINGS
        .iter()
        .flat_map(|a| ENDINGS.iter().map(move |b| format!("d{a}{b}")));
    let imports: BTreeSet<_> = twice.collect();
    let repo = Repo::new("names");
    fs::create_dir(repo.0.join("names")).unwrap();
    for name in imports.iter().flat_map(|i| of(i)) {
        repo.write(&format!("names/{name}"), "");
    }
    let names = Names::read(&repo.0.join("names")).unwrap();
    for import in &imports {
        let all = of(import);
        for one in &all {
            let near = names
                .near(one)
                .into_iter()
                .map(|at| names.all[at].name.clone());
            let near: BTreeSet<_> = near.collect();
            let far: Vec<_> = all.difference(&near).collect();
            assert!(far.is_empty(), "{import}: {far:?} not near {one}");
        }
    }
}
