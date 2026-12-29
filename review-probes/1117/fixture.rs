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
            elsewhere: false,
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

