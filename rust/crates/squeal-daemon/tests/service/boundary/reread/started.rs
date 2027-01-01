//! 032-1018: the results that one start read serve the next one, until a write
//! changes them. Only a row of the consumer changes when a start counts as told.
use super::*;
use crate::test_news::cache::{COUNTED, FETCHED};

impl Pair {
    /// One start, delivered: its message.
    fn starts(&self) -> String {
        let hook = self.start();
        let Reply::Answer {
            report: Some(r),
            answer: Answer::Context(text),
            ..
        } = call(&self.f, &self.id, hook.clone()).unwrap()
        else {
            panic!("expected the startup message")
        };
        vote(&self.f, &self.id, &hook, r, true);
        text.as_str().unwrap().into()
    }

    /// Files fetched and counted by the writer since the last call.
    fn writer_read(&self) -> (usize, usize) {
        let job = Job::journal("other", Priority::Edit, |_, _| {
            let read = (FETCHED.take(), COUNTED.take());
            Ok((read, writer::Effect::Settlement))
        });
        let done = self.f.service.writers[0].submit(job).unwrap();
        let writer::Completion::Committed(read) = done.wait_until(end()) else {
            panic!("no answer of the writer")
        };
        read
    }

    /// A write of anything ends all that is kept, so this one reads it again.
    fn starts_cold(&self) -> String {
        self.sql(|tx| {
            tx.execute(
                "INSERT INTO meta VALUES ('n','1') ON CONFLICT DO UPDATE SET value=value+1",
                [],
            )
        });
        self.writer_read();
        let text = self.starts();
        assert_eq!(self.writer_read(), (1, 1));
        text
    }

    /// A start after `change` says what one says that reads everything again.
    #[track_caller]
    fn agrees(&self, change: impl FnOnce(), expected: &str) {
        let before = self.starts();
        assert!(!before.contains(expected), "{before}");
        change();
        let kept = self.starts();
        assert!(kept.contains(expected), "{expected}: {kept}");
        assert_eq!(kept, self.starts_cold());
    }

    fn known(&self, outcome: &str, checks: i64) {
        wait(|| {
            let request = Request::Status {
                root: self.f.settings.root.clone(),
                registration: self.id.clone(),
                files: true,
            };
            let v = self.f.service.dispatch(request, end()).unwrap();
            let file = &v["files"][0];
            file["known"][outcome] == checks
                && v["observation"]["running"].as_bool() == Some(false)
                && looked_again(&v)
        });
    }

    fn refresh(&self) {
        let request = Request::Refresh {
            root: self.f.settings.root.clone(),
            registration: self.id.clone(),
            files: true,
            rest: false,
        };
        self.f.service.dispatch(request, end()).unwrap();
    }
}

const NONE: &str = "Known failures: 0;";
const ONE: &str = "Known failures: 1";

#[test]
#[ignore = "requires paired Node executables"]
fn a_start_uses_the_results_that_the_start_before_it_read() {
    let p = Pair::new();
    let first = p.starts();
    assert!(first.contains(NONE), "{first}");
    p.writer_read();
    for _ in 0..2 {
        assert_eq!(p.starts(), first);
        assert_eq!(p.writer_read(), (0, 0));
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_start_after_a_new_result_tells_it() {
    let p = Pair::new();
    p.agrees(|| run(&p.f, &p.id, FAIL), ONE);
    p.agrees(|| run(&p.f, &p.id, &format!("{PASS}// fixed")), NONE);
}

/// The same files give another result: no key and no text moves.
#[test]
#[ignore = "requires paired Node executables"]
fn a_start_after_a_retry_tells_its_result() {
    let p = Pair::new();
    let flag = p.git.with_file_name("broken");
    fs::write(&flag, "").unwrap();
    let test = format!(
        "import test from 'node:test';import {{existsSync}} from 'node:fs';
         test('works',()=>{{if(existsSync({flag:?}))throw Error('failed')}});"
    );
    fs::write(p.f.settings.root.join("x.test.mjs"), test).unwrap();
    p.refresh();
    ask(&p.f, &p.id, "x.test.mjs");
    p.known("fail", 1);
    p.agrees(
        || {
            fs::remove_file(&flag).unwrap();
            let files = vec![TestFileRef::new("app", "x.test.mjs")];
            let retry = Request::Explicit {
                root: p.f.settings.root.clone(),
                registration: p.id.clone(),
                action: crate::socket::Explicit::Force(files),
            };
            p.f.service.dispatch(retry, end()).unwrap();
            p.known("pass", 2);
        },
        NONE,
    );
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_start_after_a_branch_switch_tells_of_that_branch() {
    let p = Pair::new();
    let root = &p.f.settings.root;
    let commit = |m| {
        repo::git(root, &["add", "x.test.mjs"]);
        repo::git(root, &["commit", "-qm", m]);
    };
    commit("good");
    repo::git(root, &["checkout", "-q", "-b", "bad"]);
    run(&p.f, &p.id, FAIL);
    commit("bad");
    let switch = |to, outcome, checks| {
        repo::git(root, &["checkout", "-q", to]);
        p.refresh();
        p.known(outcome, checks);
    };
    p.agrees(|| switch("-", "pass", 2), NONE);
    p.agrees(|| switch("bad", "fail", 1), ONE);
}

/// The other worktree of the clone has its own results, and the message of
/// this one says nothing of them.
#[test]
#[ignore = "requires paired Node executables"]
fn a_start_after_a_result_of_another_worktree_is_as_before() {
    let p = Pair::new();
    let before = p.starts();
    fs::write(p.peer.join("x.test.mjs"), FAIL).unwrap();
    let refresh = Request::Refresh {
        root: p.peer.clone(),
        registration: p.peer_id.clone(),
        files: true,
        rest: false,
    };
    p.f.service.dispatch(refresh, end()).unwrap();
    p.settled(&p.peer, &p.peer_id);
    let kept = p.starts();
    assert_eq!(kept, before);
    assert_eq!(kept, p.starts_cold());
}

/// 032-706: lists too large to decode still confirm a registration, by their
/// text. One that is replaced before the answer leaves it unconfirmed.
#[test]
#[ignore = "requires paired Node executables"]
fn a_large_list_replaced_beside_a_start_confirms_nothing() {
    let p = Pair::new();
    let large = |last: &'static str| {
        p.sql(move |tx| {
            let list = format!("[{}\"{last}\"]", "\"src/deep/module.mjs\",".repeat(250_000));
            tx.execute("UPDATE test_files SET closure_paths=?", [list])
        });
    };
    large("x.test.mjs");
    let text = p.starts();
    assert!(text.contains(CONFIRMED), "{text}");
    let (hook, held) = (p.start(), p.calls() + 1);
    let (reply, _) = p.run_in(Duration::from_secs(8), &hook, &[held], |_| {
        large("y.test.mjs");
    });
    let text = news(reply.unwrap()).unwrap();
    assert!(text.contains(RECORDED), "{text}");
}
