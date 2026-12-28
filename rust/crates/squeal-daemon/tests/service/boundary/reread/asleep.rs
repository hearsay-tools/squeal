//! 032-1018: a start in a worktree whose test hosts are closed. It compares the
//! listing with the disk like any other start, and opens no host for that.
use super::*;

impl Pair {
    fn seen(&self) -> squeal_json::Value {
        let request = Request::Status {
            root: self.f.settings.root.clone(),
            registration: self.id.clone(),
            files: false,
        };
        self.f.service.dispatch(request, end()).unwrap()["observation"].clone()
    }

    fn rested() -> Self {
        let p = Self::new();
        p.rests();
        p
    }

    /// Its hosts are closed, `QUIET_AFTER` after the last work.
    fn rests(&self) {
        wait(|| self.asleep());
    }

    fn asleep(&self) -> bool {
        let o = self.seen();
        o["ready"].as_bool() == Some(true) && o["quiet"].as_bool() == Some(true) && o["hosts"] == 0
    }

    fn told_at_start(&self) -> String {
        let hook = self.start();
        let (reply, took) = self.run(&hook, &[], |_| ());
        let reply = reply.unwrap_or_else(|e| panic!("{e:?} after {took:?}"));
        let Reply::Answer {
            report: Some(r),
            answer: Answer::Context(text),
            ..
        } = reply
        else {
            panic!("expected the startup message")
        };
        vote(&self.f, &self.id, &hook, r, true);
        text.as_str().unwrap().into()
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_start_confirms_what_still_holds_and_leaves_the_hosts_closed() {
    let p = Pair::rested();
    for n in 1..=2 {
        let text = p.told_at_start();
        assert!(text.contains(CONFIRMED), "{text}");
        assert!(p.asleep(), "{:?}", p.seen());
        // One comparison, as beside open hosts.
        assert_eq!(p.calls(), n * FIRST);
    }
}

type Change<'a> = &'a dyn Fn(&Pair);

/// The disk moves right before the comparison, and the watch has not said so.
#[test]
#[ignore = "requires paired Node executables"]
fn a_start_after_a_change_does_not_confirm() {
    let edit = |p: &Pair| fs::write(p.f.settings.root.join("x.test.mjs"), FAIL).unwrap();
    let install = |p: &Pair| {
        let lock = p.f.settings.root.join("node_modules/.package-lock.json");
        let packages =
            r#"{"lockfileVersion":3,"packages":{"node_modules/new":{"version":"2.0.0"}}}"#;
        fs::write(lock, packages).unwrap();
    };
    let settings = |p: &Pair| {
        let path = p.f.settings.root.join("squeal.config.json");
        let text = fs::read_to_string(&path).unwrap();
        let other = text.replace("declared/*", "other/*");
        assert_ne!(text, other);
        fs::write(path, other).unwrap();
    };
    let changes: [(_, Change); 3] = [
        ("edit", &edit),
        ("install", &install),
        ("settings", &settings),
    ];
    for (name, change) in changes {
        let p = Pair::rested();
        let hook = p.start();
        change(&p);
        if let Ok(Reply::Answer {
            answer: Answer::Context(text),
            ..
        }) = p.run(&hook, &[], |_| ()).0
        {
            let text = text.as_str().unwrap();
            assert!(!text.contains(CONFIRMED), "{name}: {text}");
        }
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_start_after_a_branch_switch_does_not_confirm() {
    let p = Pair::new();
    let root = &p.f.settings.root;
    repo::git(root, &["add", "x.test.mjs"]);
    repo::git(root, &["commit", "-qm", "good"]);
    repo::git(root, &["checkout", "-q", "-b", "other"]);
    fs::write(root.join("x.test.mjs"), FAIL).unwrap();
    repo::git(root, &["commit", "-qam", "bad"]);
    repo::git(root, &["checkout", "-q", "-"]);
    p.settled(root, &p.id);
    p.rests();
    let hook = p.start();
    repo::git(root, &["checkout", "-q", "other"]);
    if let Ok(Reply::Answer {
        answer: Answer::Context(text),
        ..
    }) = p.run(&hook, &[], |_| ()).0
    {
        let text = text.as_str().unwrap();
        assert!(!text.contains("is current (run"), "{text}");
    }
}

#[path = "missed.rs"]
mod missed;
