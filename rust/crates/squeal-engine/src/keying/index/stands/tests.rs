//! Each change is one that the ledger does not hold: it was not read again.
use super::*;
use crate::{
    keying::{Identity, Keying, Producer},
    listing::Listing,
};
use squeal_keys::environment::RunnerEnvironment;
use squeal_watch::{Batch, Watch};
use squeal_wire::runner::{Closure, Environment};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, symlink},
    process::Command,
    time::Duration,
};

/// Without and with declared `inputs`, which any new git name may join.
type Step = (&'static str, [bool; 2], fn(&Path));

const STEPS: &[Step] = &[
    ("nothing", [true; 2], |_| ()),
    ("a declared file", [true, false], |r| {
        fs::write(r.join("declared-new"), "1").unwrap()
    }),
    ("it left", [true; 2], |r| {
        fs::remove_file(r.join("declared-new")).unwrap()
    }),
    ("a file where none was", [false; 2], |r| {
        fs::create_dir(r.join("sub")).unwrap();
        fs::write(r.join("sub/gone"), "1").unwrap();
    }),
    ("it left", [true; 2], |r| {
        fs::remove_dir_all(r.join("sub")).unwrap();
    }),
    ("a directory where none was", [false; 2], |r| {
        fs::create_dir_all(r.join("sub/gone")).unwrap()
    }),
    ("it left", [true; 2], |r| {
        fs::remove_dir_all(r.join("sub")).unwrap()
    }),
    // A read found a directory there: its key says so (032-609).
    ("that directory left", [false; 2], |r| {
        fs::remove_dir(r.join("made")).unwrap()
    }),
    ("a file has its name", [false; 2], |r| {
        fs::write(r.join("made"), "1").unwrap()
    }),
    ("the directory is back", [true; 2], |r| {
        fs::remove_file(r.join("made")).unwrap();
        fs::create_dir(r.join("made")).unwrap();
    }),
    ("a package came", [false; 2], |r| {
        fs::create_dir_all(r.join("node_modules/dep")).unwrap();
        fs::write(
            r.join("node_modules/dep/package.json"),
            r#"{"name":"dep","version":"1.0.0"}"#,
        )
        .unwrap();
    }),
    ("it left", [true; 2], |r| {
        fs::remove_dir_all(r.join("node_modules/dep")).unwrap();
    }),
    // It has a lockfile, also where none was.
    ("an install", [false; 2], |r| {
        let _ = fs::rename(r.join(LOCK), r.join("../lock"));
        let text = r#"{"lockfileVersion":3,"packages":{"node_modules/x":{"version":"2.0.0"}}}"#;
        fs::write(r.join(LOCK), text).unwrap();
    }),
    ("it left", [true; 2], |r| {
        fs::remove_file(r.join(LOCK)).unwrap();
        let _ = fs::rename(r.join("../lock"), r.join(LOCK));
    }),
    ("`.git` became a file", [false; 2], |r| {
        fs::rename(r.join(".git"), r.join("../metadata")).unwrap();
        fs::write(r.join(".git"), "gitdir: ../metadata\n").unwrap();
    }),
];

const LOCK: &str = "node_modules/.package-lock.json";

#[test]
fn only_what_build_reads_moves_it() -> io::Result<()> {
    steps(false, false, true)?;
    steps(true, false, true)?;
    steps(false, false, false)
}

/// 032-603: the ledger does not hold what is behind the link.
#[test]
fn packages_behind_a_link_move_it_only_when_they_change() -> io::Result<()> {
    steps(false, true, true)?;
    steps(false, true, false)
}

fn steps(declared: bool, linked: bool, lock: bool) -> io::Result<()> {
    let tmp = std::env::temp_dir()
        .canonicalize()?
        .join(format!("squeal-stands-{}-{linked}", std::process::id()));
    let root = tmp.join("root");
    fs::DirBuilder::new().mode(0o700).create(&tmp)?;
    fs::DirBuilder::new().mode(0o700).create(&root)?;
    let mut git = Command::new("/usr/bin/git");
    let git = git.env_clear().current_dir(&root).args(["init", "-q"]);
    assert!(git.status()?.success());
    fs::write(root.join("t"), "test")?;
    fs::create_dir(root.join("made"))?;
    fs::write(root.join(".gitignore"), "node_modules\n")?;
    if linked {
        fs::create_dir(tmp.join("shared"))?;
        symlink(tmp.join("shared"), root.join("node_modules"))?;
    } else {
        fs::create_dir(root.join("node_modules"))?;
    }
    if lock {
        let text = r#"{"lockfileVersion":3,"packages":{}}"#;
        fs::write(root.join(LOCK), text)?;
    }
    let env = Arc::new(WorktreeEnv::new(
        root.clone(),
        tmp.clone(),
        tmp.clone(),
        "/usr/bin/git".into(),
        None,
        Default::default(),
    )?);
    let mut listing = Listing::new(&env, Duration::from_secs(5))?;
    let mut ledger = Ledger::default();
    let mut watch = Watch::start(&root, listing.watch_spec(&ledger)?, 0)?;
    let packages = squeal_keys::packages::RunnerPackages {
        imports: vec![squeal_keys::packages::PackageImport {
            from: "".into(),
            name: "dep".into(),
            manifest: false,
        }],
        ..Default::default()
    };
    let mut policy = squeal_policy::LoadedPolicy::defaults().policy;
    if declared {
        policy.insert("inputs", squeal_json::array!["declared-*"]);
    }
    let read = Observation {
        policy: &policy,
        producers: &[(
            "app".into(),
            Producer {
                identity: Identity::container("v22.19.0", "linux", "x64")?,
                env,
            },
        )],
        environments: &[Environment {
            runner: RunnerEnvironment {
                project: "app".into(),
                runner_name: "vitest".into(),
                runner_version: "3".into(),
                adapter_version: "1".into(),
                resolved_config: "{}".into(),
                files: vec![".git".into()],
            },
            root: None,
            observed_loads: false,
            filters_from: None,
            optional_files: vec![],
            elsewhere: false,
            walks: None,
            packages: None,
            imports: None,
            roots: None,
        }],
        closures: &[Closure {
            test_file: TestFileRef::new("app", "t"),
            paths: vec!["sub/gone".into(), "made".into()],
            imports: None,
            globs: None,
            own_walk: true,
            packages: Some(packages),
        }],
    };
    let mut keying = Keying::default();
    let mut index = None;
    let batch = Batch {
        paths: vec![],
        lost: None,
        reconcile: true,
    };
    for _ in 0..4 {
        let pass = listing.stage(&mut ledger, &mut watch, &batch, 100, 1000)?;
        listing.accept(&mut ledger, pass)?;
        index = keying.refresh_for(&mut ledger, &mut listing, &read, &mut [], true)?;
        if index.is_some() {
            break;
        }
    }
    let index = index.unwrap();
    for (what, stands, make) in STEPS {
        make(&root);
        let now = keying.stands(&index, &ledger, &listing, &read)?;
        // Without a lockfile no key says which packages there are.
        let unseen = !lock && *what == "a package came";
        let expected = unseen || stands[usize::from(declared)];
        assert_eq!(now, expected, "{what}, linked {linked}, lockfile {lock}");
    }
    keying.invalidate();
    assert!(!keying.stands(&index, &ledger, &listing, &read)?);
    drop(watch);
    fs::remove_dir_all(tmp)
}
