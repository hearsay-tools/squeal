//! 032-1225: what everyone who reads the store is told between a refusal before
//! the keys and its retry, and a session of that time after it.
use super::taken::{CONFIG, TOOL, Tree};
use super::*;
use crate::surfaces::{Boundary, Read, Target, open_files, prepare_lint, seed_lint};
use crate::writer::{Completion, Job};
use squeal_lint::{store::LintTx, surface::*};
use squeal_store::repos::{self, Registration};
use std::{fs, time::Instant};

const BASE: &str = "base.json";
const OLD: &str = r#"{"rules":{}}"#;
const OTHER: &str = r#"{"rules":{"eqeqeq":"off"}}"#;
const GROUP: &str = r#"{"lint":{"enabled":true,"tools":["oxlint"],"include":["*.js"]},"checks":[{"name":"style","lint":true,"at":"commit"}]}"#;

/// `bad` in a file is a finding, and `../asking` runs in the call that asks for
/// the config, before anything is keyed.
fn tree() -> Tree {
    let known = r#"echo "{\"number_of_files\":$#,\"diagnostics\":[]}""#;
    let read = r#"found=
    for a; do ! grep -q bad "$a" || found="$found,{\"message\":\"no\",\"code\":\"r\",\"severity\":\"error\",\"filename\":\"$a\"}"; done
    echo "{\"number_of_files\":$#,\"diagnostics\":[${found#,}]}""#;
    let tool = (TOOL.replace(known, read)).replace(
        "config) echo",
        "config) [ ! -f ../asking ] || . ../asking; echo",
    );
    assert!(tool.contains(read) && tool.contains("../asking"));
    let t = Tree::new();
    fs::write(t.root.with_file_name("tool"), tool).unwrap();
    t.write(CONFIG, r#"{"extends":["./base.json"]}"#);
    t
}
/// The next revision has the files as they are.
fn revision(t: &mut Tree) {
    let mut names: Vec<_> = (0..8).map(|i| format!("f{i:02}.js")).collect();
    names.extend([CONFIG.into(), BASE.into()]);
    let texts: Vec<_> = (names.iter())
        .map(|name| fs::read_to_string(t.root.join(name)).unwrap())
        .collect();
    let files: Vec<_> = (names.iter().map(String::as_str))
        .zip(texts.iter().map(String::as_str))
        .collect();
    t.revision(&files);
}
fn counts(t: &Tree) -> LintCounts {
    let read = |tx: &rusqlite::Transaction<'_>| lint_status(&LintTx::new(tx), "root", 0, None);
    t.db.read(read).unwrap().counts
}
fn finish(t: &mut Tree) {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let waits = t.pass().wake_at.is_some();
        if !waits && counts(t).pending == 0 {
            return;
        }
        assert!(Instant::now() < end, "{:?}", counts(t));
        thread::sleep(Duration::from_millis(20));
    }
}

struct Session(Target);
impl Session {
    fn start(t: &Tree, name: &str) -> (Self, String) {
        let consumer = repos::Consumer {
            worktree_id: "root".into(),
            session_id: name.into(),
            agent_id: "main".into(),
        };
        let generation = squeal_hooks::Generation(format!("g{}", "1".repeat(32)));
        let me = Target {
            consumer,
            generation,
        };
        let line = job(t, seed_lint(me.clone(), 50, "sq".into()));
        (Self(me), line)
    }
    /// The lines of one hook, and how many files stop the agent.
    fn hears(&self, t: &Tree, boundary: Boundary) -> (Vec<String>, usize) {
        let since = Registration {
            since: 0.,
            gaps: vec![],
            scanned: Some(0.),
            head: None,
        };
        let read = Read {
            target: &self.0,
            at: 5100,
            since: Some(&since),
            boundary,
            command: "sq",
            blocking: true,
        };
        let news = prepare_lint(&t.db.scratch, read).unwrap();
        if let Some(patch) = news.patch {
            assert!(job(t, patch.acknowledge()));
        }
        let lines = news.lines.iter().map(|line| line.as_str().unwrap().into());
        (lines.collect(), news.blocking.len())
    }
}
fn job<T: Send + 'static>(t: &Tree, job: Job<T>) -> T {
    let ticket = t.db.writer.submit(job).unwrap_or_else(|_| panic!("closed"));
    match ticket.wait_until(Instant::now() + Duration::from_secs(5)) {
        Completion::Committed(value) => value,
        _ => panic!("not committed"),
    }
}

#[derive(Clone, Copy, Debug)]
struct Case {
    /// The old text of the config is back before the retry.
    back: bool,
    /// The retry is one of a new daemon.
    anew: bool,
    /// All files are of a group that waits for a commit.
    group: bool,
    /// The agent goes on: another file gets a finding before the retry.
    edit: bool,
}
impl Case {
    fn run(self) {
        let mut t = tree();
        for i in 0..8 {
            let text = if i < 2 { "bad;" } else { "1;" };
            t.write(&format!("f{i:02}.js"), text);
        }
        t.write(BASE, OLD);
        revision(&mut t);
        finish(&mut t);
        if self.group {
            t.write("squeal.config.json", GROUP);
            t.input.policy = Arc::new(squeal_policy::load_policy(&t.root));
            finish(&mut t);
        }
        let (old, line) = Session::start(&t, "old");
        assert_eq!(line, "Lint: 2 files with findings; sq lint lists them.");

        t.write(BASE, OTHER);
        t.write("f03.js", "bad;");
        revision(&mut t);
        let asking = t.root.with_file_name("asking");
        fs::write(&asking, "cp base.json ../kept; cat ../kept > base.json").unwrap();
        assert!(t.pass().wake_at.is_some(), "{self:?}");
        assert_eq!(counts(&t).pending, 8, "{self:?}");
        self.pause(&t, &old);
        let (new, line) = Session::start(&t, "new");
        assert_eq!(line, "Lint: linting, 0 of 8 files.", "{self:?}");
        self.silent(&t, &new);

        fs::remove_file(asking).unwrap();
        if self.back {
            t.write(BASE, OLD);
        }
        if self.edit {
            t.write("f04.js", "bad;");
        }
        if self.back || self.edit {
            revision(&mut t);
        }
        if self.anew {
            t.lint = lint::Lint::new("/unused".into());
        }
        if self.group {
            // The commit.
            t.input.groups.insert("style".into());
        }
        finish(&mut t);
        let failing = 3 + usize::from(self.edit);
        assert_eq!(counts(&t).failing, failing, "{self:?}");
        let heard = |session: &Session| {
            let mut all = session.hears(&t, Boundary::Tool).0;
            all.extend(session.hears(&t, Boundary::Tool).0);
            let count = |line: &&String| line.contains(&format!("{failing} files with findings"));
            let named = |line: &&String| line.starts_with("FAIL lint: f0");
            let all = all.iter();
            (all.clone().filter(count).count(), all.filter(named).count())
        };
        // It was told no number, so it gets one.
        assert_eq!(heard(&new).0, 1, "{self:?}");
        // It knows two of them. With the same keys it hears the others by name.
        let same = self.back && !self.anew;
        let expected = if same { (0, failing - 2) } else { (1, 0) };
        assert_eq!(heard(&old), expected, "{self:?}");
    }
    /// All who read the store while the files wait.
    fn pause(self, t: &Tree, old: &Session) {
        self.silent(t, old);
        let mut open = 0;
        let visit = |_: &str, _: &str| {
            open += 1;
            Ok(())
        };
        open_files(&t.db.scratch, "root", visit).unwrap();
        assert_eq!(open, 8, "{self:?}");
        let read = |tx: &rusqlite::Transaction<'_>| {
            let db = LintTx::new(tx);
            let status = lint_status_lines(&lint_status(&db, "root", 0, None)?, "sq");
            assert_eq!(status, ["Lint: linting, 0 of 8 files."], "{self:?}");
            let details = lint_details(&db, "root", 0, None)?;
            assert_eq!(details["pending"], 8_i64, "{self:?}");
            let stop = lint_stop(&db, "root", true, None)?.unwrap();
            assert_eq!(stop["notCurrent"]["pending"], 8_i64, "{self:?}");
            // `status --wait` waits for every file.
            let bytes = |path: &str| fs::read(t.root.join(path)).ok();
            for revision in [1, 2] {
                let named = named_lint_of(&db, "root", 0, revision, &[], |_| true, bytes)?;
                assert_eq!(named_lint_waits(named.as_ref()), 8, "{self:?}");
            }
            Ok(())
        };
        t.db.read(read).unwrap();
    }
    fn silent(self, t: &Tree, session: &Session) {
        for boundary in [Boundary::Tool, Boundary::Stop { ride: false }] {
            assert_eq!(session.hears(t, boundary), (vec![], 0), "{self:?}");
        }
    }
}

#[test]
fn a_session_that_starts_before_the_retry_is_told_a_count_after_it() {
    for bits in 0..16 {
        let [back, anew, group, edit] = [1, 2, 4, 8].map(|bit| bits & bit != 0);
        let case = Case {
            back,
            anew,
            group,
            edit,
        };
        case.run();
    }
}
