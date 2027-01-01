//! A worktree with a scripted lane and one agent session (`settling`).
use super::*;
pub use std::path::{Path, PathBuf};

pub const FILES: [&str; 4] = ["a.test.mjs", "b.test.mjs", "c.test.mjs", "d.test.mjs"];
pub const FAILED: &str = "PASS -> FAIL";
pub const FIXED: &str = "FAIL -> PASS";

/// One worktree with a lane and a consumer of its own.
pub struct Tree {
    pub root: PathBuf,
    pub home: PathBuf,
    pub id: String,
    pub session: String,
}

pub fn write(path: &Path, value: Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, squeal_json::to_string(&value)).unwrap();
}

pub fn json(text: &str) -> Value {
    squeal_json::parse(text).unwrap()
}

/// A lane that runs nothing by itself, except for an edited test file.
pub fn lane(s: &mut crate::socket::Settings, home: PathBuf, peer: Value) {
    // A pool names the main checkout, for each of its worktrees.
    let main = home.parent().unwrap().join("repo");
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(&home).unwrap();
    s.home = home.clone();
    s.node = std::env::var_os("SQUEAL_NODE").unwrap().into();
    s.bundle = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    )
    .into();
    fs::write(
        home.join("ssh"),
        "#!/bin/sh\ncd \"$HOME\"\nfor cmd; do :; done\ncase \"$cmd\" in\n *\" runner-host \"*) exec node peer.cjs;;\n *) PATH=\"$PATH:/bin:/usr/bin\" exec sh -c \"$cmd\";;\nesac\n",
    )
    .unwrap();
    fs::set_permissions(home.join("ssh"), fs::Permissions::from_mode(0o755)).unwrap();
    let path = squeal_worktree::path_first(&s.node, None).unwrap();
    let path = squeal_worktree::path_first(&home.join("ssh"), Some(&path)).unwrap();
    s.env.insert("PATH".into(), path);
    s.env.insert("HOME".into(), home.clone().into());
    let source = include_str!("../../../../squeal-engine/tests/assembly/remote/peer.cjs");
    fs::write(home.join("peer.cjs"), source).unwrap();
    write(&home.join("peer.json"), peer);
    let pool = json(
        r#"{"target":"fake","start":"eager","runners":"all","lanes":"all","planning":"remote",
        "environmentMode":"remote-key","coverage":"off","whenLost":"not-run",
        "diskCheck":{"enabled":false}}"#,
    );
    let pools =
        squeal_json::object! {"repositories"=>squeal_json::object!{main.to_str().unwrap()=>pool}};
    write(&home.join(".config/squeal/pools.json"), pools);
}

pub fn peer_config() -> Value {
    json(
        r#"{"files":["a.test.mjs","b.test.mjs","c.test.mjs","d.test.mjs"],"trace":true,"imports":true}"#,
    )
}

/// Without complexity: the notice of its first count comes at any time.
pub fn files(root: &Path, projects: &[&str]) {
    let project = |name| format!(r#"{{"name":"{name}","include":["**/*.test.mjs"]}}"#);
    let projects: Vec<_> = projects.iter().map(project).collect();
    fs::create_dir_all(root.join("node_modules")).unwrap();
    fs::write(
        root.join("squeal.config.json"),
        format!(
            r#"{{"checks":[{{"name":"suite","runner":"nodeTest","at":"edit"}}],
        "nodeTest":[{}],
        "baseline":{{"onStart":"lookup-only"}},"coverage":{{"enabled":false}},
        "complexity":{{"enabled":false}}}}"#,
            projects.join(",")
        ),
    )
    .unwrap();
    for name in FILES {
        fs::write(root.join(name), PASS).unwrap();
    }
}

pub fn start(peer: Value) -> (Fixture, Tree) {
    start_in(peer, &["app"])
}

/// With each test file in each of `projects`, `app` first.
pub fn start_in(peer: Value, projects: &[&str]) -> (Fixture, Tree) {
    start_with(peer, projects, |_| {})
}

/// With settings of its own.
pub fn start_with(
    peer: Value,
    projects: &[&str],
    change: impl FnOnce(&mut crate::socket::Settings),
) -> (Fixture, Tree) {
    let mut f = Fixture::new();
    change(&mut f.settings);
    let root = f.settings.root.clone();
    let home = root.parent().unwrap().join("lane");
    files(&root, projects);
    lane(&mut f.settings, home.clone(), peer);
    let id = f.register();
    let session = "s".into();
    let t = Tree {
        root,
        home,
        id,
        session,
    };
    t.introduce(&f);
    (f, t)
}

// A lane that still holds an answer would hold the service's retirement too.
impl Drop for Tree {
    fn drop(&mut self) {
        for call in ["testFiles", "closure", "run"] {
            let _ = fs::remove_file(self.home.join(format!("hold-{call}")));
        }
    }
}

impl Tree {
    /// Another worktree of the clone, with a lane of its own.
    pub fn second(&self, f: &Fixture) -> Self {
        let root = self.root.parent().unwrap().join("peer");
        repo::git(
            &self.root,
            &["worktree", "add", "-q", "--detach", "../peer"],
        );
        files(&root, &["app"]);
        let mut s = f.settings.clone();
        s.root = root.clone();
        let home = root.parent().unwrap().join("peer-lane");
        lane(&mut s, home.clone(), peer_config());
        let reply = f.service.register(s, None, end()).unwrap();
        let second = Self {
            root,
            home,
            id: reply["registration"].as_str().unwrap().into(),
            session: "peer".into(),
        };
        second.introduce(f);
        second
    }

    pub fn status(&self, f: &Fixture) -> Value {
        let request = Request::Status {
            root: self.root.clone(),
            registration: self.id.clone(),
            files: true,
        };
        f.service.dispatch(request, end()).unwrap()
    }

    fn for_the_stop(&self) -> bool {
        let config = fs::read_to_string(self.root.join("squeal.config.json"));
        config.unwrap().contains(r#""at":"stop""#)
    }

    pub fn settled(&self, f: &Fixture, name: &str, outcome: &str) {
        wait(|| {
            let v = self.status(f);
            let o = &v["observation"];
            let file = v["files"]
                .as_array()
                .and_then(|r| r.iter().find(|r| r["path"] == name));
            let rests = o["ready"].as_bool() == Some(true)
                && o["running"].as_bool() == Some(false)
                && looked_again(&v);
            let current = file.is_some_and(|r| r["current"].as_bool() == Some(true));
            // The agent is in its turn, so a check for the Stop waits (032-903).
            if rests && !current && self.for_the_stop() {
                self.request(f, name);
            }
            rests
                && current
                && file.is_some_and(|r| {
                    r["known"]["fail"].as_i64() == Some((outcome == "fail").into())
                })
        });
    }

    pub fn request(&self, f: &Fixture, name: &str) {
        // Busy for a moment after a settlement or a peer's publication.
        wait(|| {
            let request = Request::Run {
                root: self.root.clone(),
                registration: self.id.clone(),
                files: vec![TestFileRef::new("app", name)],
                promote_ms: 5000,
            };
            match f.service.dispatch(request, end()) {
                Err(Refusal::Busy) => false,
                reply => reply.is_ok() || panic!("{:?}", reply.err()),
            }
        });
    }

    /// Runs `name` again, also at a key that has a result.
    pub fn force(&self, f: &Fixture, name: &str) {
        self.force_in(f, "app", name);
    }

    pub fn force_in(&self, f: &Fixture, project: &str, name: &str) {
        let force = Request::Explicit {
            root: self.root.clone(),
            registration: self.id.clone(),
            action: crate::socket::Explicit::Force(vec![TestFileRef::new(project, name)]),
        };
        f.service.dispatch(force, end()).unwrap();
    }

    /// `a` passes, and the consumer has heard so.
    /// The text of its start.
    pub fn introduce(&self, f: &Fixture) -> String {
        wait(|| self.status(f)["observation"]["ready"].as_bool() == Some(true));
        self.request(f, "a.test.mjs");
        self.settled(f, "a.test.mjs", "pass");
        let mut hook = event(
            Harness::ClaudeCode,
            "main",
            None,
            Event::Prompt { interactive: true },
        );
        hook.session = self.session.as_str().into();
        let reply = self.hook(f, &hook);
        let Ok(Reply::Answer {
            report: Some(report),
            answer: Answer::Context(text),
            ..
        }) = reply
        else {
            panic!("expected the primer: {:?}", reply.err())
        };
        self.accept(f, &hook, report);
        text.as_str().unwrap().into()
    }

    /// With the shipping budget of one hook.
    pub fn hook(&self, f: &Fixture, hook: &Hook) -> Result<Reply, Refusal> {
        self.hook_in(f, hook, Duration::from_millis(1800))
    }

    pub fn hook_in(&self, f: &Fixture, hook: &Hook, time: Duration) -> Result<Reply, Refusal> {
        let request = Request::Hook {
            registration: self.id.clone(),
            root: self.root.clone(),
            hook: Hook::decode(&hook.encode().unwrap()).unwrap(),
        };
        let v = f.service.dispatch(request, Instant::now() + time)?;
        Ok(Reply::decode(&v).unwrap())
    }

    pub fn accept(&self, f: &Fixture, hook: &Hook, report: ReportId) {
        let vote = Hook {
            action: Action::Verdict {
                report,
                accepted: true,
            },
            ..hook.clone()
        };
        self.hook(f, &vote).unwrap();
    }

    /// What one batch told, and the agent took. None for a silent or a cut one.
    pub fn batch(&self, f: &Fixture) -> Result<Option<String>, Refusal> {
        self.batch_in(f, Duration::from_millis(1800))
    }

    /// The same for a hook that a test holds while a whole run ends beside it.
    /// That time is the test's, so it does not come from the shipping budget.
    pub fn held_batch(&self, f: &Fixture) -> Result<Option<String>, Refusal> {
        self.batch_in(f, Duration::from_secs(8))
    }

    fn batch_in(&self, f: &Fixture, time: Duration) -> Result<Option<String>, Refusal> {
        let tool = Event::PostToolBatch { edited: false };
        let mut hook = event(Harness::ClaudeCode, "main", None, tool);
        hook.session = self.session.as_str().into();
        let Reply::Answer { answer, report, .. } = self.hook_in(f, &hook, time)? else {
            panic!("expected an answer")
        };
        if let Some(report) = report {
            self.accept(f, &hook, report);
        }
        Ok(match answer {
            Answer::Context(text) => Some(text.as_str().unwrap().into()),
            _ => None,
        })
    }

    /// Cut or silent, but never the failure of a file whose proof moved.
    #[track_caller]
    pub fn untold(&self, f: &Fixture) {
        if let Ok(Some(text)) = self.batch(f) {
            assert!(!text.contains(FAILED), "{text}");
        }
    }

    /// The lane lists, so nothing confirms the recorded failure. A batch may
    /// refuse or tell it, but never as confirmed (032-545).
    #[track_caller]
    pub fn unconfirmed(&self, f: &Fixture) {
        if let Ok(Some(text)) = self.batch(f) {
            let label = text.contains("workspace not confirmed.");
            assert!(label || !text.contains(FAILED), "{text}");
        }
    }

    #[track_caller]
    pub fn silent(&self, f: &Fixture) {
        assert_eq!(self.batch(f), Ok(None));
    }

    /// Edits `name`; the lane then runs it to `outcome` and settles.
    pub fn edit(&self, f: &Fixture, name: &str, text: &str, outcome: &str) {
        let fails = if outcome == "fail" { name } else { "" };
        fs::write(self.home.join("fails"), fails).unwrap();
        let revision = || self.status(f)["observation"]["revision"].as_i64();
        let before = revision();
        fs::write(self.root.join(name), format!("{PASS}// {text}")).unwrap();
        wait(|| revision() > before);
        self.settled(f, name, outcome);
    }

    pub fn held(&self, call: &str) -> usize {
        self.calls(&format!("held {call}"))
    }

    /// How often a line of the lane's log ends like this. A process id can stand
    /// before it.
    pub fn calls(&self, end: &str) -> usize {
        let calls = fs::read_to_string(self.home.join("calls")).unwrap_or_default();
        calls.lines().filter(|l| l.ends_with(end)).count()
    }

    pub fn hold(&self, call: &str) {
        fs::write(self.home.join(format!("hold-{call}")), "").unwrap();
    }

    pub fn release(&self, call: &str) {
        fs::remove_file(self.home.join(format!("hold-{call}"))).unwrap();
    }

    pub fn handle(&self, f: &Fixture) -> crate::registration::Handle {
        let mut registry = f.service.registry.lock().unwrap();
        let engine = registry.engine(&self.root, end()).unwrap();
        engine.unwrap().handle.clone()
    }

    /// The engine says that its last publication can be compared again. Until
    /// then a hook does not ask it and tells what is recorded (032-669).
    pub fn stands(&self, f: &Fixture) {
        let handle = self.handle(f);
        wait(|| handle.last().is_ok_and(|o| o.stands));
    }

    /// Runs `name` and keeps its end unsettled: the lane is asked for its
    /// files again and does not answer.
    pub fn window(&self, f: &Fixture, name: &str) {
        let before = self.held("testFiles");
        self.hold("testFiles");
        self.request(f, name);
        wait(|| self.held("testFiles") > before);
        let o = self.status(f)["observation"].clone();
        assert_eq!(o["running"].as_bool(), Some(true));
        assert_eq!(o["executing"].as_bool(), Some(false));
    }
}

#[track_caller]
pub fn told(news: Result<Option<String>, Refusal>, change: &str, file: &str) -> String {
    let text = news.unwrap().expect("the batch told nothing");
    assert!(text.contains(change) && text.contains(file), "{text}");
    text
}
