//! 032-560: the news of a start that lists and runs an edit's own test before
//! the rest. Two seams hold it. The session's node is a script that can keep the
//! hosts from starting, and a stopped host of a second project does not answer
//! for the rest.
use super::*;
use std::{os::unix::fs::PermissionsExt, path::PathBuf};

#[path = "first_part/before.rs"]
mod before;
#[path = "first_part/by_name.rs"]
mod by_name;
#[path = "first_part/confirmed.rs"]
mod confirmed;
#[path = "first_part/open.rs"]
mod open;
#[path = "first_part/passes.rs"]
mod passes;

const NODE: &str = r#"#!/bin/sh
case "$*" in *runner-host*)
    while [ -e "$0.hold" ]; do /bin/sleep 0.002; done
esac
"#;
/// With `x` and `y` more than are listed at once.
const WIDE: usize = 200;

struct Repo {
    f: Fixture,
    node: PathBuf,
    id: String,
}

fn tool() -> Hook {
    event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::PostToolBatch { edited: false },
    )
}

impl Repo {
    /// Both tests have passed, and the session was told so. Then `y` failed.
    fn new() -> Self {
        Self::with(PASS, "1")
    }
    /// All wide tests are of this text, and `used.mjs` exports this.
    fn with(wide: &str, used: &str) -> Self {
        let mut f = Fixture::new();
        runnable(&mut f.settings);
        let root = f.settings.root.clone();
        let node = root.parent().unwrap().join("node");
        let real = std::mem::replace(&mut f.settings.node, node.clone());
        fs::write(&node, format!("{NODE}exec {} \"$@\"\n", real.display())).unwrap();
        f.settings.git = node.with_file_name("git");
        fs::write(&f.settings.git, super::reread::GIT).unwrap();
        for script in [&node, &f.settings.git] {
            fs::set_permissions(script, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let peer = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let config = format!(
            r#"{{"nodeTest":[
                {{"name":"app","node":"{peer}","include":["*.test.mjs"]}},
                {{"name":"other","node":"{peer}","include":["*.spec.mjs"]}}],
            "coverage":{{"enabled":false}},"lint":{{"enabled":false}},"complexity":{{"enabled":false}}}}"#
        );
        fs::write(root.join("squeal.config.json"), config).unwrap();
        for n in 0..WIDE {
            fs::write(root.join(format!("wide{n:03}.test.mjs")), wide).unwrap();
        }
        for name in ["x.test.mjs", "y.test.mjs", "z.spec.mjs"] {
            fs::write(root.join(name), PASS).unwrap();
        }
        fs::write(root.join("used.mjs"), format!("export default {used};")).unwrap();
        let id = f.register();
        let r = Self { f, node, id };
        r.run("x", PASS);
        r.run("y", PASS);
        let hook = event(
            Harness::ClaudeCode,
            "main",
            None,
            Event::Prompt { interactive: true },
        );
        let told = spoken(&r.f, &r.id, &hook, &[header::OPENING]);
        vote(&r.f, &r.id, &hook, told, true);
        r.run("y", FAIL);
        r.told("y.test.mjs", "PASS -> FAIL");
        r.silent();
        r
    }

    /// The daemon starts this worktree again, with this edit of `x`, and its
    /// run waits for `end_run`. The hook read the store before the first part,
    /// and the rest is not listed before `list`.
    fn restarted(&mut self, x: &str) {
        self.restarted_with(x, None);
    }
    fn restarted_with(&mut self, x: &str, y: Option<&str>) {
        let f = &self.f;
        let root = &f.settings.root;
        f.service.unregister(root, &self.id, end()).unwrap();
        fs::write(self.beside("hold"), "").unwrap();
        let wait = format!(
            "import {{existsSync,writeFileSync}} from 'node:fs';writeFileSync({:?},'');\
             while(!existsSync({:?}))await new Promise(r=>setTimeout(r,5));",
            self.beside("started"),
            self.beside("done")
        );
        fs::write(root.join("x.test.mjs"), wait + x).unwrap();
        if let Some(y) = y {
            fs::write(root.join("y.test.mjs"), y).unwrap();
        }
        self.id = f.register();
        // The start withdraws every key first.
        wait_for(|| self.keys() == 0);
        self.silent();
        fs::remove_file(self.beside("hold")).unwrap();
        wait_for(|| self.beside("started").exists());
        self.signal("-STOP");
        assert_eq!(self.keys(), 1 + usize::from(y.is_some()));
        // Beside a run a hook has nothing to tell, and says so (032-577).
        self.silent();
    }
    fn end_run(&self) {
        fs::write(self.beside("done"), "").unwrap();
    }
    fn list(&self) {
        self.signal("-CONT");
        wait_for(|| self.status()["observation"]["ready"].as_bool() == Some(true));
    }
    /// To the host of the second project.
    fn signal(&self, signal: &str) {
        let pid = self.status()["hostPids"][1].as_i64().unwrap().to_string();
        let mut kill = std::process::Command::new("/bin/kill");
        assert!(kill.args([signal, &pid]).status().unwrap().success());
    }
    fn beside(&self, name: &str) -> PathBuf {
        self.node.with_extension(name)
    }

    fn sql<T>(&self, sql: &str) -> T
    where
        T: rusqlite::types::FromSql,
    {
        writer::snapshot(&self.f.service.scratch, StoreKind::Main, |tx| {
            tx.query_row(sql, [], |r| r.get(0))
        })
        .unwrap()
    }
    /// A key in the store that the engine does not know of.
    fn plant(&self, path: &'static str) {
        let root = self.f.settings.root.to_str().unwrap();
        let wt = squeal_store::layout::worktree_id_of_real_path(root);
        let job = Job::journal(wt, Priority::Edit, move |tx, _| {
            let sql = "UPDATE main.test_file_keys SET key='old' WHERE path=?";
            let dirty = vec![TestFileRef::new("app", path)];
            let inventory = None;
            Ok((
                tx.execute(sql, [path])?,
                writer::Effect::Files { dirty, inventory },
            ))
        });
        let writer = self.f.writers.as_ref().unwrap().writer(StoreKind::Main);
        let done = writer.submit(job).unwrap().wait_until(end());
        assert!(matches!(done, writer::Completion::Committed(1)));
    }
    fn keys(&self) -> usize {
        self.sql::<i64>("SELECT count(key) FROM test_file_keys") as usize
    }

    fn status(&self) -> squeal_json::Value {
        let request = Request::Status {
            root: self.f.settings.root.clone(),
            registration: self.id.clone(),
            files: true,
        };
        self.f.service.dispatch(request, end()).unwrap()
    }
    /// Its last run, of this content, has ended. A listing that goes on calls
    /// no result current.
    fn ended(&self, name: &str, text: &str) -> bool {
        let path = format!("{name}.test.mjs");
        let v = self.status();
        let squeal_json::Value::Array(files) = &v["files"] else {
            return false;
        };
        files.iter().any(|f| {
            let fails = f["known"]["fail"].as_i64();
            f["path"] == path.as_str()
                && f["phase"] == "settled"
                && fails.is_some_and(|n| (n > 0) == text.contains("throw"))
        })
    }
    fn run(&self, name: &str, text: &str) {
        let (root, id) = (&self.f.settings.root, &self.id);
        let path = format!("{name}.test.mjs");
        fs::write(root.join(&path), text).unwrap();
        let refresh = Request::Refresh {
            root: root.clone(),
            registration: id.clone(),
            files: true,
            rest: false,
        };
        self.f.service.dispatch(refresh, end()).unwrap();
        wait_for(|| {
            let request = Request::Run {
                root: root.clone(),
                registration: id.clone(),
                files: vec![TestFileRef::new("app", path.as_str())],
                promote_ms: 5000,
            };
            match self.f.service.dispatch(request, end()) {
                Err(Refusal::Busy) => false,
                reply => reply.is_ok() || panic!("{:?}", reply.err()),
            }
        });
        wait_for(|| self.ended(name, text));
    }

    /// With the time that a tool hook has.
    fn try_hook(&self) -> Result<Reply, Refusal> {
        self.try_this(tool())
    }
    fn try_this(&self, hook: Hook) -> Result<Reply, Refusal> {
        let request = Request::Hook {
            registration: self.id.clone(),
            root: self.f.settings.root.clone(),
            hook,
        };
        let by = Instant::now() + Duration::from_millis(1800);
        let reply = self.f.service.dispatch(request, by)?;
        Ok(Reply::decode(&reply).unwrap())
    }
    /// The first of the hooks that gets an answer. A refused one told nothing.
    fn hook(&self) -> Reply {
        let mut reply = None;
        wait_for(|| {
            reply = self.try_hook().ok();
            reply.is_some()
        });
        reply.unwrap()
    }
    fn told(&self, path: &str, change: &str) {
        let Reply::Answer {
            report: Some(report),
            answer: Answer::Context(text),
            ..
        } = self.hook()
        else {
            panic!("expected {change} of {path}")
        };
        let text = text.as_str().unwrap();
        let named = ["x.test.mjs", "y.test.mjs"].map(|p| text.contains(p));
        assert_eq!(
            named,
            [path == "x.test.mjs", path == "y.test.mjs"],
            "{text}"
        );
        assert_eq!(text.matches(change).count(), 1, "{text}");
        vote(&self.f, &self.id, &tool(), report, true);
        self.reads_as_stored();
    }
    fn silent(&self) {
        for _ in 0..2 {
            let reply = self.hook();
            if let Reply::Answer {
                answer: Answer::Context(text),
                ..
            } = &reply
            {
                panic!("told again: {text:?}");
            }
            assert!(
                matches!(
                    reply,
                    Reply::Answer {
                        report: None,
                        answer: Answer::Silent,
                        ..
                    }
                ),
                "told again"
            );
        }
        self.reads_as_stored();
    }
    /// What the hooks keep in memory is what a fresh connection reads.
    fn reads_as_stored(&self) {
        let scratch = &self.f.service.scratch;
        let mut db =
            rusqlite::Connection::open(scratch.database(StoreKind::Main).unwrap()).unwrap();
        squeal_store::withdrawn::hide(&db, false).unwrap();
        let root = self.f.settings.root.to_str().unwrap();
        let wt = squeal_store::layout::worktree_id_of_real_path(root);
        let key = Key::new(&wt, "s", "main").unwrap();
        // The engine can write between the two reads. Then read again.
        wait_for(|| {
            let read = |tx: &rusqlite::Transaction<'_>| {
                let pin = key.resolve(tx)?.unwrap();
                crate::test_news::read(tx, &pin, 1, None)
            };
            let stored = read(&db.transaction().unwrap()).unwrap();
            let kept = writer::snapshot(scratch, StoreKind::Main, read).unwrap();
            kept.guard().same_digest(stored.guard())
        });
    }
}

fn wait_for(done: impl FnMut() -> bool) {
    crate::poll::until(end(), 5, done);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_of_a_first_part_and_its_fix_are_told_once() {
    let mut r = Repo::new();
    r.restarted(FAIL);
    r.end_run();
    wait_for(|| r.ended("x", FAIL));
    r.told("x.test.mjs", "PASS -> FAIL");
    r.silent();
    // The rest is still not listed, and no reader may say that it is.
    assert_eq!(r.status()["observation"]["ready"].as_bool(), Some(false));
    assert_eq!(r.keys(), 1);
    r.list();
    assert_eq!(r.keys(), WIDE + 3);
    r.silent();
    r.run("x", PASS);
    r.told("x.test.mjs", "FAIL -> PASS");
    r.silent();
    // The failure that was told before the start is still known.
    r.run("y", PASS);
    r.told("y.test.mjs", "FAIL -> PASS");
    r.silent();
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_taken_back_during_its_first_part_leaves_no_news_and_no_work() {
    let mut r = Repo::new();
    r.restarted(FAIL);
    // As a lookup beside a sleeping pool leaves it. The first part does not
    // have this test, so it cannot say that an edit elsewhere spares it.
    r.plant("wide000.test.mjs");
    assert_eq!(r.keys(), 2);
    let root = r.f.settings.root.clone();
    fs::write(root.join("used.mjs"), "export default 2;").unwrap();
    wait_for(|| r.keys() == 0);
    fs::write(root.join("x.test.mjs"), PASS).unwrap();
    r.end_run();
    r.list();
    r.silent();
    assert!(r.ended("x", PASS));
    let v = r.status();
    let squeal_json::Value::Array(files) = &v["files"] else {
        panic!("no files")
    };
    assert_eq!(files.len(), WIDE + 3);
    let open = |f: &&squeal_json::Value| f["phase"] == "queued" || f["phase"] == "running";
    assert_eq!(files.iter().find(open), None);
    let pending = "SELECT count(*) FROM test_file_keys WHERE pending IS NOT NULL";
    assert_eq!(r.sql::<i64>(pending), 0);
    r.silent();
}
