//! Start the actual JS owner, retire it, then use only its scratch evidence.
use crate::rig::*;

use squeal_daemon::{
    context::Event,
    hook_read::{Guard, Mode, News, Plan, Request, Step},
    registration::Owners,
    settlement::{Action, Error},
    socket::Settings,
    stop_facts::RecordedClass,
};
use squeal_hooks::{
    news::Validity,
    stop::{self, Cause, SlowAction},
};
use squeal_presence::Down;
use squeal_scheduler::{Phase, capacity::Capacity};
use std::io;

const RED: &str = "import test from 'node:test';test('red',()=>{throw Error('port 333')});";
const GREEN: &str = "import test from 'node:test';test('green',()=>{});";
const FILE: &str = "app\0x.test.mjs";

fn recorded(test: &str) -> (Rig, Pin, consumers::Pin) {
    recorded_listed(test, true)
}

/// `listed`: whether the synthetic decision revision counts as listed (row 032-448). Its change
/// set is empty (`'[]'`), so the inventory the owner committed for the revision before it lists
/// it exactly; the owner's inventory commit recorded that revision as `refined`.
fn recorded_listed(test: &str, listed: bool) -> (Rig, Pin, consumers::Pin) {
    let r = Rig::new();
    let root = r.env.root();
    let node = std::path::PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    let peer = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let policy = format!(
        r#"{{
        "nodeTest":[{{"name":"app","node":"{peer}","include":["**/*.test.mjs"]}}],
        "checks":[{{"name":"suite","runner":"nodeTest","at":"stop"}}],
        "stop":{{"blockOnKnownFailures":true,"requireFullSuite":true,"slowWaitMs":400}},
        "coverage":{{"enabled":false}}
    }}"#
    );
    fs::write(root.join("squeal.config.json"), policy).unwrap();
    fs::create_dir(root.join("node_modules")).unwrap();
    fs::write(root.join("x.test.mjs"), test).unwrap();
    crate::common::git(root, &["add", "."]);
    crate::common::git(root, &["commit", "-qm", "init"]);
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().canonicalize().unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    let owners = Owners::new(
        r.scratch.clone(),
        r.writers.writer(StoreKind::Main),
        Capacity::new(1.try_into().unwrap(), 1.try_into().unwrap()),
        path,
        Duration::from_secs(30),
    )
    .unwrap();
    let h = owners
        .start(Settings {
            root: root.into(),
            home: root.into(),
            git: "/usr/bin/git".into(),
            env: [
                (
                    "PATH".into(),
                    squeal_worktree::path_first(&node, None).unwrap(),
                ),
                ("GIT_NO_REPLACE_OBJECTS".into(), "1".into()),
            ]
            .into(),
            node,
            bundle: concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../plugins/claude-code/dist/cli/squeal.mjs"
            )
            .into(),
        })
        .unwrap();
    let by = Instant::now() + Duration::from_secs(15);
    assert!(h.evidence(by).unwrap().files[0].required);
    let (p, c) = r.start("s", Harness::Codex, "startup");
    r.header(&p, &c, Harness::Codex, true);
    h.request_groups(&["suite"], by).unwrap();
    while h.hook_status(by).unwrap().files[0].phase != Some(Phase::Settled) {
        assert!(Instant::now() < by);
        thread::sleep(Duration::from_millis(5));
    }
    h.retire(by).unwrap();
    // Observation and decision revisions differ. No edit exemption.
    r.sql(
        StoreKind::Main,
        "INSERT INTO revisions SELECT '@wt',coalesce(max(number),0)+1,55,NULL,0,'watch','[]' FROM revisions;",
    );
    let id = r.root.clone();
    let (refined, latest): (String, i64) = r.read(|tx| {
        tx.query_row(
            "SELECT value,(SELECT max(number) FROM revisions WHERE worktree_id=?1)
             FROM meta WHERE key='refined.'||?1",
            [&id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
    });
    assert_eq!(
        refined,
        (latest - 1).to_string(),
        "the owner listed the revision before"
    );
    if listed {
        let marked = r.write(move |tx| {
            tx.execute(
                "UPDATE meta SET value=(SELECT max(number) FROM revisions WHERE worktree_id=?1)
                 WHERE key='refined.'||?1",
                [&id],
            )
        });
        assert_eq!(marked, 1);
    }
    (r, p, c)
}

fn stopped() -> Presence {
    Presence::down(Down {
        stopped: true,
        ..Default::default()
    })
}
fn down() -> Presence {
    Presence::down(Down::default())
}
fn news(event: Event, at_revision: Option<i64>) -> News<'static> {
    News {
        event,
        edited: false,
        at_revision,
        handed: None,
    }
}
impl Rig {
    fn observe<T>(
        &self,
        c: &consumers::Pin,
        mode: Mode<'_>,
        presence: Presence,
        plan: Plan<'_>,
        inspect: impl FnOnce(Step<'_>) -> T,
    ) -> io::Result<T> {
        let req = Request {
            writing: None,
            pin: c,
            turn: 0,
            harness: Harness::Codex,
            endpoint: false,
            process: None,
            command: &"squeal".into(),
            at: 60,
            end: end(),
        };
        req.observe(&self.scratch, mode, presence, plan, |s| {
            s.recheck()?;
            Ok(inspect(s))
        })
    }
    fn facts<T>(
        &self,
        c: &consumers::Pin,
        presence: Presence,
        inspect: impl FnOnce(Step<'_>) -> T,
    ) -> T {
        self.observe(
            c,
            Mode::RecordedStop(&self.env),
            presence,
            Plan::Facts,
            inspect,
        )
        .unwrap()
    }
    fn handoff(&self, p: &Pin, c: &consumers::Pin) -> Pin {
        let (idle, guard) = self.facts(c, down(), |s| {
            (s.facts.unwrap().end_turn(false, Some(50)), s.guard)
        });
        self.book
            .immediate(
                p,
                c,
                Action::End {
                    at_revision: idle.revision,
                    idle,
                },
                end(),
                move |tx| guard.revalidate(tx),
            )
            .unwrap()
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn stopped_failure_is_untold_but_not_fresh() {
    let (r, p, c) = recorded(RED);
    r.observe(&c, Mode::History(&r.env), down(), Plan::Facts, |s| {
        let f = s.facts.unwrap();
        assert!(!f.fresh && f.recorded.is_none() && !f.fast.current_failure);
        assert_eq!(f.required().open_tests, ["suite"]);
    })
    .unwrap();
    let p = r.handoff(&p, &c);
    let old = r.facts(&c, stopped(), |s| {
        let f = s.facts.as_ref().unwrap();
        assert!(!f.fresh && f.required().open_tests.is_empty());
        assert_eq!(f.required().untold_tests, ["suite"]);
        assert!(s.status.known.iter().all(|k| k.validity == Validity::Stale));
        let recorded = f.recorded.as_ref().unwrap();
        assert_eq!((recorded.checks.matched, recorded.files.matched), (2, 1));
        let failure = &recorded.failures[0];
        assert_eq!(failure.class, RecordedClass::Matched);
        assert_eq!(failure.observed_at, Some(s.status.revision - 1));
        assert_eq!(f.untold_indices(), [failure.state_index]);
        assert_eq!(s.untold, std::slice::from_ref(&failure.check));
        let mut slow = s
            .policy
            .unwrap()
            .begin_slow(Harness::Codex, 50, 0)
            .unwrap()
            .unwrap();
        let SlowAction::TakeTurn(hold) = slow.poll(60, &f.view(None), &f.required()) else {
            panic!("expected a failure hold")
        };
        assert!(matches!(hold.cause, Cause::Failed { .. }));
        s.guard
    });
    assert!(r.read(|tx| old.revalidate(tx)));
    let p = r
        .book
        .immediate(&p, &c, Action::ResetPrompt, end(), |_| Ok(true))
        .unwrap();
    assert!(!r.read(|tx| old.revalidate(tx)));
    assert!(matches!(
        r.book
            .immediate(&p, &c, Action::CountHold { holds: 0 }, end(), move |tx| old
                .revalidate(tx)),
        Err(Error::Stale)
    ));
    assert_eq!(r.read(|tx| c.turn(tx)).holds, 0);
}

mod delta;
mod effects;
mod matrix;
