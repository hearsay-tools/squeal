use super::print::tests::{PATHS, Repo};
use super::*;
use squeal_keys::packages::{PackageImport, RunnerPackages};
use squeal_wire::runner::FileImports;

const LATER: i128 = i128::MAX;
const SETTINGS: &str = r#"[{"alias":[["@","src"]]}]"#;

/// What a runner answers for the only test of the fixture.
fn walk(r: &Repo) -> Closure {
    let imports = PATHS.iter().map(|&path| {
        let bytes = std::fs::read(r.0.join(path)).unwrap();
        let led: &[&str] = match path {
            "a.test.ts" => &["src/a.ts"],
            "src/a.ts" => &["packages/p/main.js"],
            _ => &[],
        };
        Arc::new(FileImports {
            path: path.into(),
            sha1: squeal_keys::digest::sha1_hex(&[&bytes]),
            static_paths: led.iter().map(|&p| p.into()).collect(),
            dynamic: vec!["packages/p/lib/x.js".into()],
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
        walks: WalkSettings {
            settings: SETTINGS.into(),
            targets: vec!["alias".into()],
            folders: vec!["public".into()],
        },
    }
}
fn scopes(r: &Repo, p: &Project) -> Scopes {
    look(&r.0, std::slice::from_ref(p)).unwrap().1
}
/// How many walks another worktree would get.
fn kept(r: &Repo, before: &Scopes, walk: Closure, asked: i128) -> usize {
    let p = [project()];
    let (mut tree, now) = look(&r.0, &p).unwrap();
    keepable(&mut tree, (before, &now), &p, vec![(walk, asked)]).len()
}

/// The names of the store. In the order of writing, the newest first.
#[derive(Default)]
struct Memory(std::sync::Mutex<Vec<(WalkScope, WalkPrint, Closure)>>);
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
}

fn store(r: &Repo, memory: &Memory) {
    let p = [project()];
    let (mut tree, now) = look(&r.0, &p).unwrap();
    let kept = keepable(&mut tree, (&now, &now), &p, vec![(walk(r), LATER)]);
    assert_eq!(kept.len(), 1);
    memory.write(&kept).unwrap();
}
fn taken(r: &Repo, memory: &Memory) -> (usize, usize) {
    let p = [project()];
    let (mut tree, scopes) = look(&r.0, &p).unwrap();
    let files = [TestFileRef::new("app", "a.test.ts")];
    let taken = take(memory, &mut tree, &scopes, &p, &files);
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
    let before = scopes(&r, &project());
    assert_eq!(kept(&r, &before, walk(&r), LATER), 1);
    assert_eq!(kept(&r, &before, walk(&r), 0), 0, "all is newer");
    let asked = {
        std::thread::sleep(Duration::from_millis(20));
        now()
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
    let (mut tree, now) = look(&a.0, &p).unwrap();
    let kept = keepable(&mut tree, (&now, &now), &p, vec![(found, LATER)]);
    assert_eq!(kept.len(), 1);
    memory.write(&kept).unwrap();
    let taken = || {
        let (mut tree, scopes) = look(&b.0, &p).unwrap();
        let files = [TestFileRef::new("app", "a.test.ts")];
        take(&memory, &mut tree, &scopes, &p, &files).walks.len()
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
    let before = scopes(&r, &project());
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
}

/// Probe only: one question a line.
#[test]
#[ignore = "a probe asks it"]
fn judges() {
    let shared = squeal_wire::runner::Shared::default();
    let list = |v: &squeal_json::Value| match v {
        squeal_json::Value::Array(all) => all.iter().cloned().collect::<Vec<_>>(),
        _ => vec![],
    };
    for line in std::io::stdin().lines() {
        let v = squeal_json::parse(&line.unwrap()).unwrap();
        let root = PathBuf::from(v["root"].as_str().unwrap());
        let envs: Vec<_> = list(&v["environments"]).iter()
            .map(|e| squeal_wire::runner::environment_entry(e, &shared).unwrap()).collect();
        let projects: Vec<_> = envs.iter().filter_map(Project::of).collect();
        let walks: Vec<_> = list(&v["closures"]).into_iter().map(|c| {
            let file = TestFileRef::from_json(&c["testFile"]).unwrap();
            squeal_wire::runner::closure(c, file, &shared).unwrap()
        }).collect();
        let Some((mut tree, scopes)) = look(&root, &projects) else {
            println!("JUDGED null");
            continue;
        };
        if scopes.len() < projects.len() {
            for p in &projects {
                let source = crate::install::DiskInstall::new(&root).unwrap();
                let install = Fingerprints::default().of(&source, &p.folder);
                eprintln!("NO SCOPE {} of {} install {install:?} finish {:?} files {}", p.name, projects.len(), source.finish(), tree.files(&p.files).is_ok());
            }
        }
        let said: Vec<_> = walks.iter().map(|w| {
            let p = projects.iter().find(|p| p.name == w.test_file.project)?;
            let scope = scopes.get(&p.name)?;
            let lost = is_lost(&tree, w);
            let (print, _) = printed(&mut tree, w, p).ok()?;
            Some(format!("{}{:?}{print:?}", if lost { "lost" } else { "" }, scope))
        }).collect();
        let said: Vec<_> = said.into_iter().map(|s| s.map_or("-".into(), |s| squeal_keys::digest::sha1_hex(&[s.as_bytes()]) + if s.starts_with("lost") { "!" } else { "" })).collect();
        println!("JUDGED {}", said.join("|"));
    }
}
