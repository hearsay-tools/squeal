//! A worktree and its stand-in runners: a shell script for a JS host
//! (`peer.sh`), a thread for a native one.
use crate::assembly::{
    host::{
        Admission, Discovery, Worker,
        facts::{At, Place},
        worker::Request,
    },
    *,
};
use crate::keying::{Identity, Producer};
use squeal_json::array;
use squeal_keys::environment::RunnerEnvironment;
use squeal_policy::Kind;
use squeal_wire::runner::FileImports;
use std::{
    fs,
    os::unix::fs::symlink,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

/// SHA-1 of "1", the text of every file here.
pub const ONE: &str = "356a192b7913b04c54574d18c28d46e6395428ab";

pub struct Home(pub PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Home {
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("squeal-facts-{}-{n}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        fs::create_dir(&dir).unwrap();
        let home = Self(dir.canonicalize().unwrap());
        for name in ["repo", "tmp", "bin", "session"] {
            fs::create_dir(home.0.join(name)).unwrap();
        }
        home.git(&["init", "-q"]);
        home.write("repo/a.test.js", "1");
        home.write("walk", r#"["a.test.js"],"imports":[]}"#);
        home.write("report", &report("completed", &["a.test.js"]).to_string());
        let (protocol, version) = (
            squeal_wire::RUNNER_HOST_PROTOCOL,
            squeal_wire::BUNDLE_VERSION,
        );
        let both = format!(r#""protocol":{protocol},"version":"{version}""#);
        home.write("protocol", &both);
        // A link: a script that a test had just written could not be started
        // while another thread's new process still holds it open.
        let peer = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/assembly/host/facts/tests/peer.sh"
        );
        symlink(peer, home.0.join("bin/node")).unwrap();
        home
    }
    pub fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap();
    }
    pub fn git(&self, args: &[&str]) {
        let mut git = Command::new("/usr/bin/git");
        git.env_clear().current_dir(self.0.join("repo"));
        git.args(["-c", "user.name=t", "-c", "user.email=t@t"]);
        assert!(git.args(args).status().unwrap().success());
    }
    /// The project of this case, with `more` settings.
    pub fn configure(&self, at: At, more: &str) {
        let target = match at.place {
            Place::Container => r#","container":"box""#,
            _ => "",
        };
        let project = match at.runner {
            None => String::new(),
            Some(Kind::Vitest) => {
                self.write("repo/vitest.config.mjs", "");
                String::new()
            }
            Some(kind) => {
                let config = if kind == Kind::Jest {
                    r#","config":"jest.config.js""#
                } else {
                    r#","include":["*.test.js"]"#
                };
                format!(r#""{}":[{{"name":"p"{config}{target}}}],"#, kind.key())
            }
        };
        self.write(
            "repo/squeal.config.json",
            &format!(
                r#"{{{project}{more}"containers":{{"box":{{"image":"demo","keyMode":"image-id"}}}},"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
            ),
        );
    }
    /// `node`: the Node of this worktree, if it has one.
    pub fn registration(&self, at: At, node: bool) -> Registration {
        let bin = self.0.join("bin");
        let env = WorktreeEnv::new(
            self.0.join("repo"),
            self.0.join("tmp"),
            self.0.clone(),
            "/usr/bin/git".into(),
            node.then(|| bin.join("node")),
            [
                ("PATH".into(), bin.into_os_string()),
                ("XDG_RUNTIME_DIR".into(), self.0.clone().into_os_string()),
            ]
            .into(),
        )
        .unwrap();
        let mut reg = Registration::new(env, "/no/bundle".into(), "test".into());
        if at.place == Place::Process {
            reg.processes.push(command("p"));
        }
        reg
    }
}
/// A command that never runs: a stand-in takes its place.
pub fn command(project: &str) -> ProcessProject {
    ProcessProject {
        project: project.into(),
        file: "a.test.js".into(),
        argv: vec!["/no/command".into()],
    }
}
pub fn report(end: &str, files: &[&str]) -> Value {
    let files = files.iter().map(|f| TestFileRef::new("p", *f).json());
    object! {
        "end"=>end, "durationMs"=>1, "completedFiles"=>files.collect::<Vec<_>>(),
        "results"=>array![], "fileErrors"=>array![], "failure"=>Value::Null,
    }
}

/// What a native runner says of its files.
pub fn listing(env: &Arc<WorktreeEnv>, runner: &str, project: &str) -> Discovery {
    let producer = Producer {
        identity: match runner {
            "pytest" => Identity::pytest("hash"),
            "process" => Identity::native(),
            _ => Identity::container("v26.0.0", "linux", "x64").unwrap(),
        },
        env: env.clone(),
    };
    let runner = RunnerEnvironment {
        project: project.into(),
        runner_name: runner.into(),
        runner_version: "1".into(),
        adapter_version: "1".into(),
        resolved_config: "{}".into(),
        files: vec![],
    };
    // Where every native listing starts, `graph.rs` and the container's too.
    Discovery::new(producer, runner, vec!["a.test.js".into()])
}
/// `proven`: its install has a proof, as for pytest and a container.
pub fn native(
    home: &Home,
    reg: &Registration,
    runner: &str,
    project: &str,
    proven: bool,
) -> Worker {
    let (at, runner, project) = (home.0.clone(), runner.to_owned(), project.to_owned());
    let e = &reg.env;
    let paths = [e.root(), e.temp(), e.home(), e.git()].map(PathBuf::from);
    let [root, temp, own, git] = paths;
    let env = WorktreeEnv::new(root, temp, own, git, None, e.vars().clone());
    let env = Arc::new(env.unwrap());
    let walk = home.0.join("walk");
    let draft = move || {
        let mut listing = listing(&env, &runner, &project);
        listing.admission = proven.then(|| {
            Arc::new(Admission::Python {
                tree: env.clone(),
                project: Default::default(),
                hash: "hash".into(),
                fingerprint: "one".into(),
                interpreter: Default::default(),
            })
        });
        let named = fs::read_to_string(&walk).unwrap();
        // As a container lists it (`container/js/observations.rs`): of these
        // runners only node:test names imports, and only if it knows them all.
        if runner == Kind::NodeTest.id() && named.contains("imports") {
            listing.closures[0].imports = Some(vec![]);
        }
        if named.contains("made.js") {
            let walk = &mut listing.closures[0];
            walk.paths.push("made.js".into());
            walk.imports = Some(vec![Arc::new(FileImports {
                path: "made.js".into(),
                sha1: ONE.into(),
                static_paths: vec![],
                dynamic: vec![],
            })]);
        }
        listing
    };
    Worker::start(move |rx, _| {
        for request in rx {
            match request {
                Request::Discover(_, tx) => {
                    let _ = tx.send(Ok(draft()));
                }
                Request::Run(job, tx) => {
                    let at = at.clone();
                    std::thread::spawn(move || {
                        while !at.join("go").exists() && !job.cancel.load(Ordering::Acquire) {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        let _ = tx.send(Ok(report("completed", &["a.test.js"])));
                    });
                }
            }
        }
        Ok(())
    })
    .unwrap()
}
