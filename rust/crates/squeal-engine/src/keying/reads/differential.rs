//! Exercise the private completion entry point with and without a remote key.
use super::{Index, Inputs, Names, Settings, Wants};
use crate::keying::{Head, Identity, Keying, Observation, OtherMachine, Others, Producer};
use crate::{listing::Listing, revision::Ledger};
use squeal_keys::environment::RunnerEnvironment;
use squeal_store::repos::TestFileRef;
use squeal_watch::{Batch, Watch};
use squeal_wire::runner::{Closure, Environment};
use squeal_worktree::WorktreeEnv;
use std::{fs, io, os::unix::fs::DirBuilderExt, process::Command, sync::Arc, time::Duration};

fn fixture(
    name: &str,
    run: impl FnOnce(
        &std::path::Path,
        &mut Listing,
        &mut Ledger,
        &mut Watch,
        Observation<'_>,
    ) -> io::Result<()>,
) -> io::Result<()> {
    let tmp = std::env::temp_dir()
        .canonicalize()?
        .join(format!("squeal-keying-{name}-{}", std::process::id()));
    let root = tmp.join("root");
    fs::DirBuilder::new().mode(0o700).create(&tmp)?;
    fs::DirBuilder::new().mode(0o700).create(&root)?;
    assert!(
        Command::new("/usr/bin/git")
            .env_clear()
            .current_dir(&root)
            .args(["init", "-q"])
            .status()?
            .success()
    );
    fs::write(root.join("t"), "test")?;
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
    let file = TestFileRef::new("app", "t");
    let defaults = squeal_policy::LoadedPolicy::defaults().policy;
    let read = Observation {
        policy: &defaults,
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
            elsewhere: None,
            walks: None,
            packages: None,
            imports: None,
            roots: None,
        }],
        closures: &[Closure {
            test_file: file.clone(),
            paths: vec![],
            imports: None,
            globs: None,
            own_walk: true,
            packages: None,
        }],
    };
    let result = run(&root, &mut listing, &mut ledger, &mut watch, read);
    drop(watch);
    fs::remove_dir_all(tmp)?;
    result
}

#[test]
fn completion_rebuilds_remote_and_gitfile_keys_after_release() -> io::Result<()> {
    fixture("remote", |root, listing, ledger, watch, read| {
        let file = read.closures[0].test_file.clone();
        let defaults = read.policy;
        let [some, none] = ["t*", "other*"].map(|glob| {
            let mut policy = defaults.clone();
            policy.insert(
                "inputs",
                squeal_json::object! {glob => squeal_json::array!["t"]},
            );
            policy
        });
        let mut read = Observation {
            policy: &some,
            ..read
        };
        let mut keying = Keying::default();
        let mut prior = None;
        let mut previous_remote = None;
        for (step, version) in [None, None, Some("v22.19.0"), Some("v26.13.0"), None, None]
            .into_iter()
            .enumerate()
        {
            if step == 5 {
                fs::rename(root.join(".git"), root.parent().unwrap().join("metadata"))?;
                fs::write(root.join(".git"), "gitdir: ../metadata\n")?;
            }
            if step == 4 {
                read.policy = &none;
            }
            if step == 1 {
                use squeal_json::{array, object};
                let row = object! {
                    "testFile" => object! {"project" => "app", "path" => "t"},
                    "paths" => array!["t"], "directories" => array![]
                };
                let report = object! {"observed" => array![row]};
                let growth =
                    keying.merge_shared(ledger, |_| true, |_, _| false, Some(&report), &[])?;
                assert_eq!(growth.files.len(), 1);
            }
            let mut refresh = |keys: &mut Keying| -> io::Result<_> {
                let mut other = Others::new();
                if let Some(v) = version {
                    let core = Identity::container(v, "linux", "arm64")?.core("none", vec![]);
                    other.insert(
                        file.clone(),
                        OtherMachine {
                            actual: (&core).into(),
                            key: None,
                        },
                    );
                }
                for _ in 0..4 {
                    let pass = listing.stage(
                        ledger,
                        watch,
                        &Batch {
                            paths: vec![],
                            lost: None,
                            reconcile: true,
                        },
                        100,
                        1000,
                    )?;
                    listing.accept(ledger, pass)?;
                    if let Some(mut index) =
                        keys.refresh_for(ledger, listing, &read, &mut [&mut other], true)?
                    {
                        let key = index.get(ledger, &file).unwrap().clone();
                        let walk = index.projects["app"].walk_files(ledger)?;
                        assert_eq!(key.closure_paths(ledger)?, ["t"]);
                        index.release_closures();
                        keys.invalidate();
                        return Ok((key, walk, other.remove(&file).map(|v| v.key.unwrap())));
                    }
                }
                panic!("registration did not settle")
            };
            use crate::keying::policy::TEST_MATCHES;
            TEST_MATCHES.set(0);
            let warm = refresh(&mut keying)?;
            assert_eq!(warm.0.declared.len(), usize::from(step < 4));
            if step == 1 {
                assert_eq!(
                    TEST_MATCHES.get(),
                    0,
                    "same test and rules after a peer update"
                );
            }
            assert_eq!(warm, refresh(&mut Keying::default())?);
            assert_eq!(keying.memo.hits, usize::from(step == 1));
            // Neither the rules nor the graph again for what is known (032-548).
            assert_eq!(keying.selection.matched, 1 + usize::from(step >= 4));
            let packed = warm.0.pack.get(|| {
                assert_eq!(step, 0, "the graph never moved (032-559)");
                Ok(crate::keying::Packed {
                    hash: String::new(),
                    bytes: vec![],
                })
            })?;
            drop(packed);
            assert_eq!(warm.1, [".git"]);
            if let Some(remote) = warm.2 {
                assert_ne!(previous_remote.replace(remote.clone()), Some(remote));
            }
            if step == 5 {
                assert_ne!(prior.as_ref(), Some(&warm.0.key));
            }
            prior = Some(warm.0.key);
        }
        Ok(())
    })
}

mod guards;
mod partial;
mod segments;

/// `.git` can change while keys are made. A key and the comparison after the
/// run must then speak of the same moment (032-559).
#[test]
fn a_key_takes_the_git_kind_that_is_compared_later() -> io::Result<()> {
    let tmp = std::env::temp_dir()
        .canonicalize()?
        .join(format!("squeal-git-kind-{}", std::process::id()));
    let root = tmp.join("root");
    fs::DirBuilder::new().mode(0o700).create(&tmp)?;
    fs::DirBuilder::new().mode(0o700).create(&root)?;
    let init = Command::new("/usr/bin/git")
        .env_clear()
        .current_dir(&root)
        .args(["init", "-q"])
        .status()?;
    assert!(init.success());
    let env = WorktreeEnv::new(
        root.clone(),
        tmp.clone(),
        tmp.clone(),
        "/usr/bin/git".into(),
        None,
        Default::default(),
    )?;
    let listing = Listing::new(&env, Duration::from_secs(5))?;
    let (ledger, names) = (Ledger::default(), Default::default());
    let mut index = Index::new(Default::default(), 0, Default::default());
    let of = |(git, head): (Option<bool>, Head), elsewhere: bool, name: &str| {
        let sides = elsewhere.then(|| super::place::Sides::new(&Default::default()));
        let facts = Names::each(&names);
        Inputs {
            beyond: Default::default(),
            ledger: &ledger,
            listing: &listing,
            names: &names,
            facts,
            git,
            head,
            sides: sides.transpose()?,
            sums: &Default::default(),
        }
        .hash(name)
    };
    let read = |git, name: &str| of(git, false, name);
    // Has a project that runs on a machine another key for this?
    let differs = |git: &(Option<bool>, Head), name: &str| -> io::Result<bool> {
        Ok(of(git.clone(), true, name)? != of(git.clone(), false, name)?)
    };
    const ALL: [&str; 4] = [".git", ".git/HEAD", ".git/config", ".git/HEAD^{commit}"];
    let all = |git: &(Option<bool>, Head)| -> io::Result<Vec<bool>> {
        ALL.iter().map(|name| differs(git, name)).collect()
    };
    let wants = Wants {
        config: Settings::Own,
        commit: true,
    };
    let git = index.observe_git(&root, wants);
    let before = read(git.clone(), ".git")?;
    let main = read(git.clone(), ".git/HEAD")?;
    // No commit yet, so the branch has no file here.
    assert_eq!(all(&git)?, [false, false, true, true]);
    let branch = root.join(".git").join(&git.1.text["ref: ".len()..]);
    fs::write(&branch, "4b825dc642cb6eb9a060e54bf8d69288fbee4904\n")?;
    let loose = index.observe_git(&root, wants);
    assert_eq!(all(&loose)?, [false, false, true, false]);
    fs::rename(root.join(".git"), tmp.join("metadata"))?;
    fs::write(root.join(".git"), "gitdir: ../metadata\n")?;
    assert_eq!(read(git, ".git")?, before, "a key took a later kind");
    let linked = index.observe_git(&root, wants);
    assert_eq!(all(&linked)?, [true, true, true, false]);
    assert_ne!(read(linked.clone(), ".git")?, before);
    // The same branch, but another way to it, and then another branch.
    let there = read(linked, ".git/HEAD")?;
    assert_ne!(there, main);
    fs::write(tmp.join("metadata/HEAD"), "ref: refs/heads/other\n")?;
    assert_ne!(read(index.observe_git(&root, wants), ".git/HEAD")?, there);
    fs::remove_file(root.join(".git"))?;
    assert!(read(index.observe_git(&root, wants), ".git").is_err());
    assert!(read(index.observe_git(&root, wants), ".git/HEAD")?.is_some());
    fs::remove_dir_all(tmp)
}
