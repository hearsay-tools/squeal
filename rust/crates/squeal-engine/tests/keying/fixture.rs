use super::started;
use squeal_engine::{
    keying::{Identity, Index, Keying, Observation, Producer},
    listing::{Listing, Pass},
    paths::PathId,
    revision::Ledger,
};
use squeal_json::Object;
use squeal_keys::environment::RunnerEnvironment;
use squeal_policy::LoadedPolicy;
use squeal_store::repos::TestFileRef;
use squeal_watch::{Batch, Watch};
use squeal_wire::runner::{Closure, Environment};
use squeal_worktree::WorktreeEnv;
use std::{
    fs, io, os::unix::fs::DirBuilderExt, path::Path, process::Command, sync::Arc, time::Duration,
};

pub fn file(path: &str) -> TestFileRef {
    TestFileRef::new("app", path)
}
const BUDGET: Duration = Duration::from_secs(5);

pub struct Fixture {
    pub producers: Vec<(String, Producer)>,
    pub env: Arc<WorktreeEnv>,
    pub policy: Object,
    pub ledger: Ledger,
    pub listing: Listing,
    pub keying: Keying,
    pub environments: Vec<Environment>,
    pub closures: Vec<Closure>,
    watch: Watch,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(self.env.root()).unwrap();
    }
}
impl Fixture {
    pub fn new() -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "keys-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap()
        ));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let root = root.canonicalize().unwrap();
        assert!(
            Command::new("/bin/sh")
                .env_clear()
                .current_dir(&root)
                .args(["-c", "umask 077; exec /usr/bin/git init -q"])
                .status()
                .unwrap()
                .success()
        );
        let env = Arc::new(
            WorktreeEnv::new(
                root.clone(),
                root.clone(),
                root.clone(),
                "/usr/bin/git".into(),
                None,
                [
                    ("CI".into(), "1".into()),
                    ("NODE_ENV".into(), "test".into()),
                    ("EMPTY".into(), "".into()),
                ]
                .into(),
            )
            .unwrap(),
        );
        let ledger = Ledger::default();
        let listing = Listing::new(&env, BUDGET).unwrap();
        let watch = Watch::start(&root, listing.watch_spec(&ledger).unwrap(), 0).unwrap();
        let runner = RunnerEnvironment {
            project: "app".into(),
            runner_name: "vitest".into(),
            runner_version: "3.2.4".into(),
            adapter_version: "3".into(),
            resolved_config: r#"{"root":"."}"#.into(),
            files: vec![],
        };
        let project = Environment {
            runner,
            root: None,
            observed_loads: false,
            filters_from: None,
            optional_files: vec![],
            elsewhere: false,
            walks: None,
            packages: None,
            imports: None,
            roots: None,
        };
        Self {
            producers: vec![(
                "app".into(),
                Producer {
                    identity: Identity::host(&started()).unwrap(),
                    env: env.clone(),
                },
            )],
            env,
            policy: LoadedPolicy::defaults().policy,
            ledger,
            listing,
            watch,
            keying: Keying::default(),
            environments: vec![project],
            closures: vec![],
        }
    }
    pub fn producer(&self, identity: Identity, path: &str, mode: &str) -> Producer {
        let env = WorktreeEnv::new(
            self.env.root().into(),
            self.env.temp().into(),
            self.env.home().into(),
            self.env.git().into(),
            None,
            [
                ("PATH".into(), path.into()),
                ("NODE_ENV".into(), mode.into()),
            ]
            .into(),
        )
        .unwrap();
        Producer {
            identity,
            env: env.into(),
        }
    }
    pub fn add_project(&mut self, project: &str, runner_name: &str, producer: Producer) {
        let mut runner = self.environments[0].runner.clone();
        runner.project = project.into();
        runner.runner_name = runner_name.into();
        self.producers.push((project.into(), producer));
        self.environments.push(Environment {
            runner,
            root: None,
            observed_loads: false,
            filters_from: None,
            optional_files: vec![],
            elsewhere: false,
            walks: None,
            packages: None,
            imports: None,
            roots: None,
        });
    }
    pub fn write(&self, path: &str, bytes: &str) {
        let p = self.env.root().join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }
    pub fn add(&mut self, path: &str, paths: &[&str]) {
        self.write(path, path);
        self.closures.push(Closure {
            test_file: file(path),
            paths: paths.iter().map(|&s| s.into()).collect(),
            imports: None,
            globs: None,
            own_walk: true,
            packages: None,
        });
    }
    pub fn id(&self, s: &str) -> PathId {
        self.ledger.paths().lookup(s.as_bytes()).unwrap()
    }
    pub fn stage(&mut self) -> Pass {
        self.listing
            .stage(
                &mut self.ledger,
                &mut self.watch,
                &Batch {
                    paths: vec![],
                    lost: None,
                    reconcile: true,
                },
                100,
                1234,
            )
            .unwrap()
    }
    pub fn accept(&mut self, p: Pass) {
        self.listing.accept(&mut self.ledger, p).unwrap();
    }
    pub fn pass(&mut self) {
        let p = self.stage();
        self.accept(p);
    }
    pub fn refresh(&mut self) -> io::Result<Option<Index>> {
        self.keying.refresh(
            &mut self.ledger,
            &mut self.listing,
            &Observation {
                policy: &self.policy,
                producers: &self.producers,
                environments: &self.environments,
                closures: &self.closures,
            },
        )
    }
    pub fn index(&mut self) -> Index {
        for _ in 0..4 {
            if let Some(i) = self.refresh().unwrap() {
                return i;
            }
            self.pass();
        }
        panic!("registration did not settle")
    }
    pub fn key<'a>(&self, index: &'a Index, path: &str) -> &'a str {
        &index.get(&self.ledger, &file(path)).unwrap().key
    }
}
