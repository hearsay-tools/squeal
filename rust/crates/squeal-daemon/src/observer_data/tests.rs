use super::clock::read_clock;
use super::*;
use crate::observer_time::Entry;

#[test]
fn exact_clock_and_derived_expiry() {
    let evidence = Entry::capture()
        .unwrap()
        .start(squeal_json::MAX_SAFE_INTEGER)
        .unwrap()
        .evidence;
    let bytes = clock_bytes(evidence).unwrap();
    assert!(read_clock(&bytes) == Some(evidence));
    let mut changed = bytes;
    changed[0] ^= 1;
    assert!(
        read_clock(&changed)
            .unwrap()
            .resume(evidence.origin_ns)
            .is_err()
    );
    *changed.last_mut().unwrap() ^= 1;
    assert!(read_clock(&changed).is_none());
}

use crate::consumers::{self, Pin};
use rusqlite::Connection;
use squeal_hooks::{Origin, Prepare};

const CLONE: &str = "0123456789abcdef";
struct Case {
    settings: Settings,
    hook: Hook,
    policy: LoadedPolicy,
    turn: TurnStamp,
    clock: Evidence,
}

impl Case {
    fn new() -> Self {
        let settings = Settings {
            root: "/root".into(),
            home: "/home".into(),
            git: "/git".into(),
            node: "/node".into(),
            bundle: "/bundle".into(),
            env: [("A".into(), "B".into())].into(),
        };
        let hook = Hook {
            harness: Harness::Codex,
            session: "session".into(),
            agent: "main".into(),
            action: Action::Prepare(Box::new(Prepare {
                generation: None,
                started_ms: 9999,
                process: None,
                command: "sq".into(),
                skill: None,
                event: Event::StopSlow { guarded: false },
            })),
        };
        let mut db = Connection::open_in_memory().unwrap();
        let sql = include_str!("../../../../../test/contracts/store/schema.sql");
        db.execute_batch(sql.split("-- database: code.sqlite").next().unwrap())
            .unwrap();
        let tx = db.transaction().unwrap();
        let key = consumers::Key::new(&squeal_keys::files::worktree_id("/root"), "session", "main")
            .unwrap();
        let pin: Pin = consumers::open(
            &tx,
            &key,
            &Origin::Start { source: None },
            &consumers::Facts::new(1, hook.harness),
        )
        .unwrap()
        .consumer;
        let turn = pin.turn_stamp(&tx).unwrap();
        let clock = Evidence {
            epoch_ms: 10000,
            started_ms: 9999,
            ..Entry::capture()
                .unwrap()
                .start(squeal_json::MAX_SAFE_INTEGER)
                .unwrap()
                .evidence
        };
        Self {
            settings,
            hook,
            policy: LoadedPolicy::defaults(),
            turn,
            clock,
        }
    }
    fn original(&self) -> Option<Original> {
        Original::new(
            CLONE,
            &self.settings,
            &self.hook,
            &self.policy,
            &self.turn,
            self.clock,
        )
    }
}

#[test]
fn exact_identity_and_fresh_sample() {
    let mut case = Case::new();
    let original = case.original().unwrap();
    let expected = original.binding();
    assert!(original.turn == case.turn && original.harness == case.hook.harness);
    let sample = original.sample().unwrap();
    assert!(sample.digest == expected.bytes());
    assert_eq!(sample.expires_ns, case.clock.expiry_ns().unwrap());
    assert!(sample.now_ns >= case.clock.origin_ns);
    case.settings.home = "/home/.".into();
    assert!(case.original().unwrap().binding() != expected);
    case.settings.home = "/home".into();
    case.policy.unparsed = true;
    assert!(case.original().unwrap().binding() != expected);
    case.policy.unparsed = false;
    case.hook.agent = "child".into();
    assert!(case.original().is_none());
}
