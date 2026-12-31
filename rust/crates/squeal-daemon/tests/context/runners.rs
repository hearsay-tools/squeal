//! 032-1276: a runner that stops listing takes the keys of its tests, and that
//! is news of none of them. The session hears it once.
use super::*;
use squeal_store::failed_runners::{FailedRunner, FailedRunners, key};

const BROKEN: &str = "Error: config is broken";
const REFUSED: &str =
    r#"remote box refused: installed dependencies differ; not planned here (whenLost "not-run")"#;

struct Bed {
    _tmp: tempfile::TempDir,
    _guard: ServerGuard,
    s: Scratch,
    e: WorktreeEnv,
    w: Writers,
    pin: Pin,
    at: i64,
}

impl Bed {
    fn new() -> Self {
        let (tmp, s, guard) = fixture();
        let e = env(tmp.path());
        let w = Writers::open(&s).unwrap();
        let pin = startup(&s, &w, &e);
        Self {
            _tmp: tmp,
            _guard: guard,
            s,
            e,
            w,
            pin,
            at: 3,
        }
    }
    /// The runners that fail now, as the daemon records them.
    fn fail(&self, runners: &[(&str, Option<&str>, &str)]) {
        let runners = runners
            .iter()
            .map(|(runner, project, reason)| FailedRunner {
                runner: (*runner).into(),
                project: project.map(str::to_owned),
                reason: (*reason).into(),
            });
        let row = FailedRunners {
            runners: runners.collect(),
            ..FailedRunners::default()
        };
        let key = key(&self.pin.key().identity().worktree_id.to_string());
        write(&self.w, move |tx| {
            tx.execute("DELETE FROM meta WHERE key=?", [&key])?;
            if !row.is_empty() {
                tx.execute(
                    "INSERT INTO meta(key,value) VALUES(?,?)",
                    [&key, &row.encode()],
                )?;
            }
            Ok(())
        });
    }
    fn vitest(&self, reason: &str) {
        self.fail(&[("vitest", None, reason)]);
    }
    fn read(&mut self, event: Event) -> Delivery {
        self.at += 1;
        let ext = live(&self.s, &self.e, self.at);
        snapshot(&self.s, StoreKind::Main, |tx| {
            let status = ext.status(tx, &self.pin, None)?;
            let report = (event, Report::default());
            ext.delivery(tx, &self.pin, &status, None, &display(), report)
        })
        .unwrap()
    }
    /// What a hook says, whose marks are stored.
    fn hook(&mut self, event: Event) -> Vec<String> {
        let d = self.read(event);
        let lines = d.changes.hold_lines.iter();
        let lines = lines.map(|l| l.to_string_lossy().into_owned()).collect();
        let marks = if d.speaks { d.held } else { d.silent };
        assert!(write(&self.w, move |tx| apply(tx, &marks)));
        lines
    }
}

fn one(lines: &[String]) -> &str {
    let [line] = lines else { panic!("{lines:?}") };
    line
}

#[test]
fn a_runner_that_stops_listing_is_told_once_with_its_cause() {
    for event in [Event::Tool, Event::Prompt, Event::Stop, Event::Idle] {
        let mut bed = Bed::new();
        assert!(bed.hook(event).is_empty());
        bed.vitest(BROKEN);
        // A message that is not accepted is told again.
        assert!(bed.read(event).speaks);
        let said = bed.hook(event);
        let line = one(&said);
        for part in ["vitest runner", BROKEN, "status` names the cause"] {
            assert!(line.contains(part), "{line}");
        }
        for event in [Event::Tool, Event::Prompt, Event::Stop, Event::Idle] {
            assert!(bed.hook(event).is_empty());
        }
        bed.w.close().unwrap();
    }
    let mut bed = Bed::new();
    bed.vitest(BROKEN);
    assert!(bed.hook(Event::Peek).is_empty());
    bed.w.close().unwrap();
}

/// A remote is tried again by itself, and its sentence moves meanwhile.
#[test]
fn a_remote_that_refuses_three_times_is_told_once() {
    let mut bed = Bed::new();
    let away = |since: &str| {
        format!(
            "remote box unreachable since {since} (timed out after 3 tries); not planned here (whenLost \"not-run\")"
        )
    };
    let connecting =
        r#"remote box not connected (not connected yet); not planned here (whenLost "not-run")"#;
    bed.vitest(connecting);
    assert!(bed.hook(Event::Tool).is_empty());
    bed.vitest(REFUSED);
    let said = bed.hook(Event::Tool);
    assert!(
        one(&said).contains("installed dependencies differ"),
        "{said:?}"
    );
    let other = REFUSED
        .replace("box", "box-2")
        .replace("differ", "differ, 2 tries");
    let first = away("2026-12-31T14:00:00.000Z");
    for reason in [connecting, REFUSED, &first, &other, connecting, REFUSED] {
        bed.vitest(reason);
        assert!(bed.hook(Event::Tool).is_empty(), "{reason}");
    }
    // An outage first: only the refusal is new.
    bed.fail(&[]);
    assert!(bed.hook(Event::Tool).is_empty());
    bed.vitest(&first);
    assert_eq!(bed.hook(Event::Tool).len(), 1);
    bed.vitest(&away("2026-12-31T15:10:00.000Z"));
    assert!(bed.hook(Event::Tool).is_empty());
    bed.vitest(REFUSED);
    assert_eq!(bed.hook(Event::Tool).len(), 1);
    bed.w.close().unwrap();
}

#[test]
fn another_cause_is_told_and_another_temporary_name_is_not() {
    let mut bed = Bed::new();
    let bundled = |n: &str| format!("Unexpected token at vitest.config.ts.timestamp-{n}.mjs:3:14");
    bed.vitest(&bundled("1767190000000-ab12cd34"));
    assert_eq!(bed.hook(Event::Tool).len(), 1);
    bed.vitest(&bundled("1767190009999-99ffaa00"));
    assert!(bed.hook(Event::Tool).is_empty());
    // The next fault of a repair.
    bed.vitest(&bundled("1767190010000-01abcdef").replace("3:14", "9:1"));
    assert_eq!(bed.hook(Event::Tool).len(), 1);
    bed.vitest(BROKEN);
    assert_eq!(bed.hook(Event::Tool).len(), 1);
    bed.w.close().unwrap();
}

/// A config that hangs: the live host, the next one, and the one after it.
#[test]
fn whichever_call_gets_no_answer_is_one_cause() {
    let mut bed = Bed::new();
    let mut said = 0;
    for reason in [
        "invalidate #2 timed out",
        "testFiles #3 timed out",
        "routed testFiles timed out after 180000 ms",
    ] {
        bed.vitest(reason);
        said += bed.hook(Event::Tool).len();
    }
    assert_eq!(said, 1);
    bed.vitest("the connection to the database timed out");
    assert_eq!(bed.hook(Event::Tool).len(), 1);
    bed.w.close().unwrap();
}

/// An install takes its time, and each look at it lacks another package.
#[test]
fn an_install_under_way_is_told_once() {
    let mut bed = Bed::new();
    let lacks = [
        "the packages of this worktree cannot be read: node_modules is a link to /x, which is not there",
        "Cannot find package 'vite' imported from /r/node_modules/.vite-temp/a.mjs",
        "Cannot find module '/r/node_modules/vite/dist/index.js' imported from /r/vitest.config.mjs",
        "Cannot find package 'react' imported from /r/vitest.config.mjs",
    ];
    let mut said = 0;
    for reason in lacks {
        bed.vitest(reason);
        said += bed.hook(Event::Tool).len();
    }
    assert_eq!(said, 1);
    // Not a package but a file of the project.
    let own = "Cannot find module './plugin' imported from /r/node_modules/.vite-temp/a.mjs";
    bed.vitest(own);
    assert_eq!(bed.hook(Event::Tool).len(), 1);
    bed.vitest(&own.replace("plugin", "other"));
    assert_eq!(bed.hook(Event::Tool).len(), 1);
    bed.w.close().unwrap();
}

/// Working again is silent. The same fault after it is a new one.
#[test]
fn a_repair_is_silent_and_the_next_break_is_told() {
    let mut bed = Bed::new();
    for _ in 0..2 {
        bed.vitest(BROKEN);
        assert_eq!(bed.hook(Event::Tool).len(), 1);
        bed.fail(&[]);
        let d = bed.read(Event::Tool);
        assert!(!d.speaks && d.changes.holds.is_none());
        assert!(bed.hook(Event::Tool).is_empty());
    }
    bed.w.close().unwrap();
}

#[test]
fn only_the_runner_that_newly_fails_is_named() {
    let mut bed = Bed::new();
    bed.vitest(BROKEN);
    assert_eq!(bed.hook(Event::Tool).len(), 1);
    let both = [
        ("vitest", None, BROKEN),
        ("node-test", Some("api"), "no Node"),
    ];
    bed.fail(&both);
    let said = bed.hook(Event::Tool);
    let line = one(&said);
    assert!(
        line.contains("node-test runner of project api") && !line.contains("vitest"),
        "{line}"
    );
    bed.fail(&both[..1]);
    assert!(bed.hook(Event::Tool).is_empty());
    let many = ["a", "b", "c", "d", "e"].map(|p| ("node-test", Some(p), "no Node"));
    bed.fail(&many);
    let said = bed.hook(Event::Tool);
    let line = one(&said);
    assert!(
        line.contains("project c") && !line.contains("project d"),
        "{line}"
    );
    assert!(line.contains("2 more runners"), "{line}");
    bed.w.close().unwrap();
}

/// Its start names the runner. A session that started before it failed hears it.
#[test]
fn a_session_does_not_hear_again_what_its_start_said() {
    let mut bed = Bed::new();
    let before = bed.pin.clone();
    bed.vitest(BROKEN);
    let ext = live(&bed.s, &bed.e, 10);
    let id = before.key().identity().worktree_id.to_string();
    let (pin, text) = write(&bed.w, move |tx| {
        let key = Key::new(&id, "later", "main")?;
        let (facts, seed) = ext.read(tx, &key, Harness::Codex)?;
        let source = Some("startup".into());
        let opened = open(tx, &key, &Origin::Start { source }, &facts)?;
        seed.save(tx, &opened)?;
        let owed = owed(tx, &opened.consumer)?.unwrap();
        let text = owed.seed.render(&display(), None, None, 10_000).unwrap();
        Ok((opened.consumer, text.to_string_lossy().into_owned()))
    });
    assert!(text.contains(BROKEN), "{text}");
    bed.pin = pin;
    assert!(bed.hook(Event::Tool).is_empty());
    bed.pin = before;
    assert_eq!(bed.hook(Event::Tool).len(), 1);
    bed.w.close().unwrap();
}

/// Without a daemon the start says only that, so the cause is news later.
#[test]
fn a_start_that_names_no_cause_leaves_it_to_a_later_hook() {
    let mut bed = Bed::new();
    bed.vitest(BROKEN);
    let ext = inputs(&bed.s, &bed.e, 10);
    let id = bed.pin.key().identity().worktree_id.to_string();
    bed.pin = write(&bed.w, move |tx| {
        let key = Key::new(&id, "later", "main")?;
        let (facts, _) = ext.read(tx, &key, Harness::ClaudeCode)?;
        let source = Some("startup".into());
        Ok(open(tx, &key, &Origin::Start { source }, &facts)?.consumer)
    });
    assert_eq!(bed.hook(Event::Tool).len(), 1);
    bed.w.close().unwrap();
}

/// The marks share the slot of the holds, and neither ends the other.
#[test]
fn a_hold_and_a_failed_runner_are_each_told_once() {
    let mut bed = Bed::new();
    let merge = |bed: &Bed, on: bool| {
        let key = format!("merge-hold:{}", bed.pin.key().identity().worktree_id);
        let row = r#"{"v":1,"since":5,"revision":1,"count":1,"paths":["x"]}"#;
        write(&bed.w, move |tx| {
            tx.execute("DELETE FROM meta WHERE key=?", [&key])?;
            if on {
                tx.execute(
                    "INSERT INTO meta(key,value) VALUES(?,?)",
                    [key.as_str(), row],
                )?;
            }
            Ok(())
        });
    };
    bed.vitest(BROKEN);
    assert_eq!(bed.hook(Event::Tool).len(), 1);
    merge(&bed, true);
    let said = bed.hook(Event::Tool);
    assert!(one(&said).contains("unmerged"), "{said:?}");
    assert!(bed.hook(Event::Tool).is_empty());
    bed.fail(&[]);
    assert!(bed.hook(Event::Tool).is_empty());
    merge(&bed, false);
    let said = bed.hook(Event::Tool);
    assert!(
        one(&said).contains("git lists no unmerged path"),
        "{said:?}"
    );
    assert!(bed.hook(Event::Tool).is_empty());
    bed.w.close().unwrap();
}
