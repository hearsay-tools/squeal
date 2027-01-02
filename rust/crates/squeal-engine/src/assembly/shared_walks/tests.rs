use super::print::tests::{PATHS, Repo};
use super::*;
use squeal_keys::packages::PackageImport;
use squeal_wire::runner::FileImports;

mod marks;

const LATER: Asked = Asked {
    at: i128::MAX,
    runner: i128::MAX,
};
/// The runner is as old as the question.
fn asked(at: i128) -> Asked {
    Asked { at, runner: at }
}
const SETTINGS: &str = r#"[{"alias":[["@","src"]]}]"#;

/// What a runner answers for the only test of the fixture.
fn walk(r: &Repo) -> Closure {
    let imports = PATHS.iter().map(|&path| {
        let bytes = std::fs::read(r.0.join(path)).unwrap();
        let (led, later): (&[&str], &[&str]) = match path {
            "a.test.ts" => (&["src/a.ts"], &[]),
            "src/a.ts" => (&["packages/p/main.js"], &[]),
            "packages/p/main.js" => (&[], &["packages/p/lib/x.js"]),
            _ => (&[], &[]),
        };
        Arc::new(FileImports {
            path: path.into(),
            sha1: squeal_keys::digest::sha1_hex(&[&bytes]),
            static_paths: led.iter().map(|&p| p.into()).collect(),
            dynamic: later.iter().map(|&p| p.into()).collect(),
        })
    });
    Closure {
        test_file: TestFileRef::new("app", "a.test.ts"),
        paths: PATHS.iter().map(|&p| p.into()).collect(),
        packages: Some(RunnerPackages {
            imports: vec![package("installed")],
            ..Default::default()
        }),
        imports: Some(imports.collect()),
        globs: None,
        own_walk: false,
    }
}
fn package(name: &str) -> PackageImport {
    PackageImport {
        from: "src".into(),
        name: name.into(),
        manifest: false,
    }
}
fn project() -> Project {
    Project {
        name: "app".into(),
        folder: String::new(),
        said: [0; 32],
        files: vec![".env".into()],
        aliases: Arc::new(Aliases::of(SETTINGS)),
        doubted: false,
        walks: WalkSettings {
            settings: SETTINGS.into(),
            targets: vec!["alias".into()],
            folders: vec!["public".into()],
        },
    }
}
const NODE: &str = "v26";
fn seen(r: &Repo, p: &Project) -> Seen {
    look(&r.0, NODE, std::slice::from_ref(p)).unwrap().1
}
fn scopes(r: &Repo, p: &Project) -> Scopes {
    seen(r, p).scopes
}
/// The runner started with this.
fn since(asked: Asked, seen: &Seen) -> First {
    First::from([(asked.runner, seen.clone())])
}
/// How many walks another worktree would get.
fn kept(r: &Repo, before: &Seen, walk: Closure, asked: Asked) -> usize {
    let p = [project()];
    let (mut tree, now) = look(&r.0, NODE, &p).unwrap();
    let first = since(asked, before);
    keepable(&mut tree, (before, &now), &first, &p, vec![(walk, asked)])
        .rows
        .len()
}

/// The names of the store. In the order of writing, the newest first.
#[derive(Default)]
struct Memory(
    std::sync::Mutex<Vec<(WalkScope, WalkPrint, Closure)>>,
    std::sync::Mutex<HashMap<PathBuf, HashSet<WalkMark>>>,
);
impl WalkStore for Memory {
    fn is_empty(&self) -> bool {
        self.0.lock().unwrap().is_empty()
    }
    fn read(
        &self,
        scope: &WalkScope,
        files: &HashSet<&TestFileRef>,
    ) -> io::Result<Vec<(WalkPrint, Closure)>> {
        let all = self.0.lock().unwrap();
        let of = |(s, _, c): &&(WalkScope, WalkPrint, Closure)| {
            s == scope && files.contains(&c.test_file)
        };
        Ok(all
            .iter()
            .filter(of)
            .map(|(_, p, c)| (*p, copy(c)))
            .collect())
    }
    fn write(&self, walks: &[(WalkScope, WalkPrint, Closure)]) -> io::Result<()> {
        let mut all = self.0.lock().unwrap();
        for (s, p, c) in walks {
            all.insert(0, (*s, *p, copy(c)));
        }
        Ok(())
    }
    fn marks(&self, root: &Path) -> HashSet<WalkMark> {
        let all = self.1.lock().unwrap();
        all.get(root).cloned().unwrap_or_default()
    }
    fn mark(&self, root: &Path, new: &[WalkMark]) -> io::Result<()> {
        let mut all = self.1.lock().unwrap();
        all.entry(root.into()).or_default().extend(new);
        Ok(())
    }
}

fn store(r: &Repo, memory: &Memory) {
    let p = [project()];
    let (mut tree, now) = look(&r.0, NODE, &p).unwrap();
    let first = since(LATER, &now);
    let kept = keepable(&mut tree, (&now, &now), &first, &p, vec![(walk(r), LATER)]);
    assert_eq!(kept.rows.len(), 1);
    memory.write(&kept.rows).unwrap();
}
fn taken(r: &Repo, memory: &Memory) -> (usize, usize) {
    let p = [project()];
    let (mut tree, seen) = look(&r.0, NODE, &p).unwrap();
    let files = [TestFileRef::new("app", "a.test.ts")];
    let taken = take(memory, &r.0, &mut tree, &seen, &p, &files);
    assert!(taken.walks.iter().all(|w| same(w, &walk(r))));
    (taken.walks.len(), taken.refused)
}

#[test]
fn a_walk_is_taken_where_everything_is_the_same_and_only_there() {
    let memory = Memory::default();
    let (a, b) = (Repo::new("take-a"), Repo::new("take-b"));
    assert_eq!(taken(&b, &memory), (0, 0));
    store(&a, &memory);
    assert_eq!(taken(&b, &memory), (1, 0));
    // A file that would take the import over.
    b.write("src/a.js", "");
    assert_eq!(taken(&b, &memory), (0, 1));
    // Both states are there: the one that stands is taken.
    a.write("src/a.js", "");
    store(&a, &memory);
    assert_eq!(taken(&b, &memory), (1, 0));
    std::fs::remove_file(b.0.join("src/a.js")).unwrap();
    assert_eq!(taken(&b, &memory), (1, 0));
    // Something that is the same for all tests of a project.
    b.write("conf/base.json", r#"{"compilerOptions":{}}"#);
    assert_eq!(taken(&b, &memory), (0, 0));
}

#[test]
fn a_project_is_the_same_only_with_the_same_settings_and_packages() {
    let r = Repo::new("scope");
    let plain = scopes(&r, &project());
    assert_eq!(plain.len(), 1);
    let other = Project {
        said: [1; 32],
        ..project()
    };
    assert_ne!(scopes(&r, &other), plain);
    r.write(
        "node_modules/.pnpm/lock.yaml",
        "lockfileVersion: '9.0'\npackages:\n  a@1.0.0: {}\n",
    );
    assert_ne!(scopes(&r, &project()), plain);
    // Nothing tells which packages are there.
    std::fs::remove_file(r.0.join("node_modules/.pnpm/lock.yaml")).unwrap();
    assert_eq!(scopes(&r, &project()), Scopes::new());
}

/// The runner may have read a file before or after a change of it.
#[test]
fn a_walk_beside_a_change_is_not_stored() {
    let r = Repo::new("beside");
    let before = seen(&r, &project());
    assert_eq!(kept(&r, &before, walk(&r), LATER), 1);
    assert_eq!(kept(&r, &before, walk(&r), asked(0)), 0, "all is newer");
    let asked = {
        std::thread::sleep(Duration::from_millis(20));
        asked(now())
    };
    assert_eq!(kept(&r, &before, walk(&r), asked), 1);
    std::thread::sleep(Duration::from_millis(20));
    r.write("src/a.js", "");
    assert_eq!(kept(&r, &before, walk(&r), asked), 0, "a new name");
    // Changed and changed back: the walk may have seen the other bytes.
    std::fs::remove_file(r.0.join("src/a.js")).unwrap();
    assert_eq!(kept(&r, &before, walk(&r), asked), 0, "a name that went");
    let old = walk(&r);
    r.write("src/a.ts", "import 'other';");
    assert_eq!(kept(&r, &before, old, LATER), 0, "other bytes");
    assert_eq!(kept(&r, &before, walk(&r), LATER), 1);
    r.write(".env", "A=2");
    assert_eq!(kept(&r, &before, walk(&r), LATER), 0, "other settings");
}

/// What led nowhere there is looked for here.
#[test]
fn a_walk_with_an_import_that_leads_nowhere_is_taken_where_that_is_so() {
    let (a, b) = (Repo::new("nowhere-a"), Repo::new("nowhere-b"));
    let mut found = walk(&a);
    found
        .packages
        .as_mut()
        .unwrap()
        .imports
        .push(package("none"));
    let test = Arc::get_mut(&mut found.imports.as_mut().unwrap()[0]).unwrap();
    test.dynamic.push("src/gone".into());
    for name in ["src/gone", "src/gone.ts", "src/gone/index.ts"] {
        found.paths.push(name.into());
    }
    let (memory, p) = (Memory::default(), [project()]);
    let (mut tree, now) = look(&a.0, NODE, &p).unwrap();
    let first = since(LATER, &now);
    let kept = keepable(&mut tree, (&now, &now), &first, &p, vec![(found, LATER)]);
    assert_eq!(kept.rows.len(), 1);
    memory.write(&kept.rows).unwrap();
    let taken = || {
        let (mut tree, seen) = look(&b.0, NODE, &p).unwrap();
        let files = [TestFileRef::new("app", "a.test.ts")];
        take(&memory, &b.0, &mut tree, &seen, &p, &files)
            .walks
            .len()
    };
    assert_eq!(taken(), 1);
    for (name, folder) in [
        ("src/gone.ts", "src/gone.ts"),
        ("src/gone/index.ts", "src/gone"),
        ("src/node_modules/none/index.js", "src/node_modules"),
    ] {
        b.write(name, "");
        assert_eq!(taken(), 0, "{name}");
        let at = b.0.join(folder);
        let gone = match at.is_dir() {
            true => std::fs::remove_dir_all(at),
            false => std::fs::remove_file(at),
        };
        gone.unwrap();
        assert_eq!(taken(), 1, "{name} is gone");
    }
}

#[test]
fn a_walk_with_a_loose_end_is_not_stored() {
    let r = Repo::new("loose");
    let before = seen(&r, &project());
    assert_eq!(kept(&r, &before, walk(&r), LATER), 1);
    type Case = (&'static str, fn(&mut Closure));
    let cases: &[Case] = &[
        ("the runner says so", |c| c.own_walk = true),
        ("a pattern", |c| c.globs = Some(vec![])),
        ("no imports", |c| c.imports = None),
        ("no packages", |c| c.packages = None),
        ("a file that it did not read", |c| {
            c.imports.as_mut().unwrap().pop();
        }),
        ("a folder of the worktree as a package", |c| {
            c.packages.as_mut().unwrap().imports.push(package("p"));
        }),
        ("an alias to a file that is not there", |c| {
            c.packages.as_mut().unwrap().imports.push(package("@"));
        }),
    ];
    for (what, change) in cases {
        let mut c = walk(&r);
        change(&mut c);
        assert_eq!(kept(&r, &before, c, LATER), 0, "{what}");
    }
    // Only an alias that takes such an import makes these two loose ends.
    let nowhere = |c: &mut Closure| {
        let test = Arc::get_mut(&mut c.imports.as_mut().unwrap()[0]).unwrap();
        test.dynamic.push("src/gone.ts".into());
        c.paths.push("src/gone.ts".into());
    };
    let node = |c: &mut Closure| {
        let packages = c.packages.as_mut().unwrap();
        packages.builtins.push("util".into());
    };
    type End = (&'static str, fn(&mut Closure));
    let ends: [End; 2] = [(r"/^\\.\\/a-(.*)$/", nowhere), ("util", node)];
    for (n, (find, change)) in ends.iter().enumerate() {
        for (m, (other, _)) in ends.iter().enumerate() {
            let settings = format!(r#"[{{"alias":[["@","src"],["{other}","src"]]}}]"#);
            let mut p = project();
            p.aliases = Arc::new(Aliases::of(&settings));
            let p = [p];
            let (mut tree, now) = look(&r.0, NODE, &p).unwrap();
            let mut c = walk(&r);
            change(&mut c);
            let first = since(LATER, &now);
            let kept = keepable(&mut tree, (&now, &now), &first, &p, vec![(c, LATER)]);
            assert_eq!(
                kept.rows.len(),
                usize::from(n != m),
                "{find} beside {other}"
            );
        }
    }
}

/// Its own walk confirms one that was taken over only if each list has the same
/// items as often. Their order is no news, but that within a module is.
#[test]
fn a_walk_is_the_same_only_with_every_item() {
    let r = Repo::new("same");
    let full = || {
        let mut c = walk(&r);
        let packages = c.packages.as_mut().unwrap();
        packages.imports.push(package("second"));
        packages.builtins = vec!["fs".into(), "path".into()];
        let first = Arc::get_mut(&mut c.imports.as_mut().unwrap()[0]).unwrap();
        first.static_paths.push("src/b.ts".into());
        c
    };
    type Change = fn(&mut Closure);
    fn module(c: &mut Closure) -> &mut FileImports {
        Arc::get_mut(&mut c.imports.as_mut().unwrap()[0]).unwrap()
    }
    fn packages(c: &mut Closure) -> &mut RunnerPackages {
        c.packages.as_mut().unwrap()
    }
    let equal: &[(&str, Change)] = &[
        ("nothing", |_| ()),
        ("the order of each list", |c| {
            c.paths.reverse();
            c.imports.as_mut().unwrap().reverse();
            packages(c).imports.reverse();
            packages(c).builtins.reverse();
        }),
        ("the packages of the runner", |c| {
            packages(c).runner.push(package("vitest"));
        }),
        ("what the lists do not name", |c| c.own_walk = true),
    ];
    for (what, change) in equal {
        let mut c = full();
        change(&mut c);
        assert!(same(&full(), &c) && same(&c, &full()), "{what}");
    }
    let other: &[(&str, Change)] = &[
        ("the project", |c| c.test_file.project.push('x')),
        ("the test file", |c| c.test_file.path.push('x')),
        ("a path more", |c| c.paths.push("new".into())),
        ("another path", |c| c.paths[0] = "new".into()),
        ("one path for another", |c| c.paths[0] = c.paths[1].clone()),
        ("patterns", |c| c.globs = Some(vec![])),
        ("no modules", |c| c.imports = None),
        ("a module less", |c| drop(c.imports.as_mut().unwrap().pop())),
        ("the path of a module", |c| module(c).path = "new".into()),
        ("the bytes of a module", |c| module(c).sha1.push('0')),
        ("what a module imports", |c| {
            module(c).static_paths[0] = "new".into()
        }),
        ("the order within a module", |c| {
            module(c).static_paths.reverse()
        }),
        ("what a module imports later", |c| {
            module(c).dynamic.push("new".into());
        }),
        ("no packages", |c| c.packages = None),
        ("a package more", |c| {
            packages(c).imports.push(package("new"))
        }),
        ("the name of a package", |c| {
            packages(c).imports[0].name = "new".into();
        }),
        ("the importer of a package", |c| {
            packages(c).imports[0].from = "new".into();
        }),
        ("only the manifest of a package", |c| {
            packages(c).imports[0].manifest = true;
        }),
        ("a builtin", |c| packages(c).builtins[0] = "os".into()),
    ];
    for (what, change) in other {
        let mut c = full();
        change(&mut c);
        assert!(!same(&full(), &c) && !same(&c, &full()), "{what}");
    }
}
