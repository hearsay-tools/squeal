mod boundaries;
mod identity;

use super::clock::read_clock;
use super::progress::Authenticated;
use super::*;
use crate::{
    consumers::{self, HandoffStamp, Pin},
    observer_proof::{Challenges, Frozen, Window},
    observer_time::{Entry, Local},
};
use rusqlite::Connection;
use squeal_hooks::{
    Origin, Prepare,
    stop::{Required, Slow, SlowAction, View},
};

#[test]
fn exact_clock_and_derived_expiry() {
    let evidence = Entry::capture()
        .unwrap()
        .start(squeal_json::MAX_SAFE_INTEGER)
        .unwrap()
        .evidence;
    let bytes = clock_bytes(evidence).unwrap();
    assert!(read_clock(&bytes) == Some(evidence));
    assert!(read_clock(&bytes[..63]).is_none());
    assert!(read_clock(&[&bytes[..], &[0]].concat()).is_none());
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

const CLONE: &str = "0123456789abcdef";
struct Case {
    first: HandoffStamp,
    second: HandoffStamp,
    settings: Settings,
    hook: Hook,
    policy: LoadedPolicy,
    turn: TurnStamp,
    rotated: TurnStamp,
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
        let finish = || {
            let idle = consumers::Idle {
                handoff_at: Some(9999),
                ..Default::default()
            };
            let patch = pin
                .end_turn(
                    &tx,
                    consumers::Turn {
                        idle: Some(idle),
                        holds: 0,
                    },
                )
                .unwrap();
            assert!(consumers::apply(&tx, &[patch]).unwrap());
            pin.handoff_stamp(&tx).unwrap().unwrap()
        };
        let first = finish();
        let second = finish();
        assert!(turn.current(&tx).unwrap() && !first.current(&tx, &pin).unwrap());
        pin.advance_turn(&tx).unwrap();
        let rotated = pin.turn_stamp(&tx).unwrap();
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
            first,
            second,
            settings,
            hook,
            policy: LoadedPolicy::defaults(),
            turn,
            rotated,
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
    assert!(
        original.generation == case.turn.consumer().generation().0
            && original.harness == case.hook.harness
    );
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

const SERVER: &str = "00000000000000000000000000000000";
const WAIT: f64 = 20_000.625;
fn current() -> View<'static> {
    View {
        idle: true,
        handoff_ms: Some(9999),
        turn: 8,
        ..Default::default()
    }
}
fn groups() -> Required<'static> {
    Required {
        tests: &["a", "b"],
        open_tests: &["a"],
        ..Default::default()
    }
}
impl Case {
    fn local(&self) -> Local {
        self.clock.resume(self.clock.origin_ns).unwrap()
    }
    fn machine(&self) -> Slow {
        Slow::begin(
            self.hook.harness,
            self.clock.started_ms,
            current().turn,
            WAIT,
            &groups(),
        )
        .unwrap()
    }
    fn authenticate(&self, bytes: &[u8]) -> Option<Authenticated> {
        self.exchange(bytes, bytes)
    }

    fn exchange(&self, bytes: &[u8], delivered: &[u8]) -> Option<Authenticated> {
        let original = self.original()?;
        let window = Window::new(Instant::now(), self.local().deadline)?;
        let challenges = Challenges::new(SERVER)?;
        let secret = [23; 32];
        let frozen = Frozen::new(original.binding(), SERVER, bytes, secret, window)?;
        let echo = challenges.open(
            original.binding(),
            frozen.opening(),
            sha256(&[&secret]),
            window,
        )?;
        let mut answer = frozen.answer(SERVER, echo)?;
        answer.progress = delivered;
        let nonce = answer.nonce;
        let result = original.finish(&challenges, SERVER, answer);
        assert!(
            challenges
                .finish(nonce, original.binding(), SERVER, &secret, bytes)
                .is_none()
        );
        result
    }
}
#[test]
fn one_finish_rechecks_actual_end_then_resumes_on_new_local_turn() {
    let case = Case::new();
    let original = case.original().unwrap();
    let mut slow = case.machine();
    assert!(matches!(
        slow.poll(10000, &current(), &groups()),
        SlowAction::Pending(_)
    ));
    let freeze = |stamp| {
        original
            .freeze(slow.clone(), Some(stamp), None, case.local())
            .unwrap()
    };
    let view = View {
        turn: 1,
        endpoint: true,
        ..current()
    };
    let required = Required {
        open_tests: &["a", "b"],
        ..groups()
    };
    let restore = |accepted, stamp| {
        case.authenticate(&freeze(accepted))
            .unwrap()
            .restore(&original, stamp, WAIT, &view, &required)
    };
    assert_eq!(case.first.at(), case.second.at());
    assert!(restore(case.first, Some(case.second)).is_none());
    assert!(restore(case.first, None).is_none());
    let mut resumed = restore(case.second, Some(case.second)).unwrap();
    assert!(resumed.handoff == Some(case.second));
    assert!(resumed.clean_head.is_none());
    assert!(resumed.local.evidence == case.clock);
    assert!(resumed.admit_by < resumed.local.deadline);
    let now = case.clock.epoch_ms + resumed.local.anchor.elapsed().as_millis() as u64;
    let action = resumed.machine.poll(now, &view, &required);
    assert!(matches!(action, SlowAction::Request { groups, .. } if groups == ["b"]));
}
