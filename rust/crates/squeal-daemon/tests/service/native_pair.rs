//! The real inherited executable, including the first answer and its only vote.
use super::*;
use socket::{native, pair::Pair};
use squeal_daemon::{
    consumers::Slot,
    invocation::native::{Client, Error, Target},
    lifecycle::open_seeded,
    scratch::Scratch,
};
use squeal_keys::digest::sha256_hex;
use std::sync::atomic::AtomicBool;

const DEV: &str = env!("CARGO_BIN_EXE_squeal-dev");
static CANCELLED: AtomicBool = AtomicBool::new(false);

fn private(scratch: &Scratch, root: &Path) -> Client {
    Client {
        scratch: scratch.clone(),
        settings: settings(root),
        anchor: root.into(),
        dev: DEV.into(),
        target: Target::Absent,
        deadline: by(),
    }
}

fn seed(scratch: &Scratch, root: &Path, agent: &str) -> Generation {
    let (None, Ok(LifecycleReply::Opened(g))) = open_seeded(
        scratch,
        &settings(root),
        None,
        check(scratch, &settings(root), &start(agent, "resume"), None),
        start(agent, "resume"),
        by(),
    )
    .unwrap() else {
        panic!("expected offline registration")
    };
    g
}

fn unpaid(scratch: &Scratch, root: &Path, g: &Generation) -> bool {
    writer::snapshot(scratch, StoreKind::Main, |tx| {
        let c = key(root, "main").resolve(tx)?.unwrap();
        assert!(c.generation() == g);
        Ok(context::owed(tx, &c)?.is_some())
    })
    .unwrap()
}

#[test]
fn offline_registration_precedes_launch_and_only_the_suspended_pair_can_pay() {
    if crate::isolate_handoff() {
        return;
    }
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let scratch = d.scratch.clone();
    d.shutdown();
    let preflight = || {
        private(&scratch, &root)
            .prelude(
                Operation::Preflight,
                event(
                    "main",
                    None,
                    Event::Start {
                        source: Some("resume".into()),
                    },
                ),
                &CANCELLED,
            )
            .unwrap()
    };
    assert!(matches!(preflight(), (true, None)));
    let g = seed(&scratch, &root, "main");
    let (launch, stamp) = preflight();
    assert!(launch && stamp.unwrap().generation == g && unpaid(&scratch, &root, &g));
    let collect = || {
        let offer = private(&scratch, &root)
            .admit(None, Prior::Paired, paired(g.clone()), &CANCELLED)
            .unwrap();
        assert!(offer.route() == &Route::Private);
        assert!(matches!(offer.reply(), HookReply::Answer {
            generation: Some(actual), report: Some(_), answer: Answer::Context(_),
        } if actual == &g));
        offer
    };
    drop(collect());
    assert!(unpaid(&scratch, &root, &g));
    assert!(!collect().verdict(false, &CANCELLED).unwrap());
    assert!(unpaid(&scratch, &root, &g));
    let lost = collect();
    let d = Daemon::start(&root);
    assert!(lost.verdict(true, &CANCELLED).is_err());
    assert!(owed(&d));
    d.shutdown();
    assert!(collect().verdict(true, &CANCELLED).unwrap());
    assert!(!unpaid(&scratch, &root, &g));
    assert!(!scratch.socket().unwrap().exists());
}

#[test]
fn private_stamps_leave_the_stop_mark_to_preflight_alone() {
    if crate::isolate_handoff() {
        return;
    }
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    fs::write(
        root.join("squeal.config.json"),
        r#"{"stop":{"requireSlowSuite":true}}"#,
    )
    .unwrap();
    let d = Daemon::init(&root);
    let scratch = d.scratch.clone();
    let main = open(&d, &root, start("main", "resume"));
    let child = open(&d, &root, start("child", "startup"));
    d.shutdown();
    let id = worktree_id_of_real_path(root.to_str().unwrap());
    let hash = sha256_hex(&[scratch.clone_id().as_bytes(), b"\0", id.as_bytes()]);
    let path = scratch
        .socket()
        .unwrap()
        .with_file_name(format!("stop-{hash}.json"));
    let file = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
    fs::write(file.path(), r#"{"at":5,"tree":null}"#).unwrap();
    file.persist_noclobber(&path).unwrap();
    let slow = || event("main", None, Event::StopSlow { guarded: false });
    let stop = event(
        "child",
        None,
        Event::SubagentStop {
            active: true,
            fork: false,
        },
    );
    let call = |op, hook| {
        private(&scratch, &root)
            .prelude(op, hook, &CANCELLED)
            .unwrap()
    };
    let selected = |agent| {
        writer::snapshot(&scratch, StoreKind::Main, |tx| {
            let c = key(&root, agent).resolve(tx)?.unwrap();
            squeal_daemon::consumers::preflight(tx, c.key(), Some(&c), Harness::ClaudeCode)
        })
        .unwrap()
        .unwrap()
    };
    let (false, Some(left)) = call(
        Operation::Leave {
            engine: None,
            expected: selected("child"),
        },
        stop.clone(),
    ) else {
        panic!("expected departure")
    };
    let (false, Some(wait)) = call(
        Operation::RecordWait {
            engine: None,
            expected: selected("main"),
        },
        slow(),
    ) else {
        panic!("expected record")
    };
    assert!(left.generation == child && left.leave.is_some() && wait.generation == main);
    let observed = private(&scratch, &root)
        .admit(None, Prior::Expected(wait.clone()), slow(), &CANCELLED)
        .unwrap();
    assert!(observed.route() == &Route::Private);
    assert!(matches!(observed.reply(), HookReply::Answer {
        generation: Some(g), report: None, answer: Answer::Silent,
    } if g == &main));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        r#"{"at":5,"tree":null}"#
    );
    writer::snapshot(&scratch, StoreKind::Main, |tx| {
        let c = key(&root, "main").resolve(tx)?.unwrap();
        assert!(c.read(tx, Slot::StopWait)?.waits(Harness::ClaudeCode));
        let c = key(&root, "child").resolve(tx)?.unwrap();
        assert!(
            squeal_daemon::consumers::compare_prior(
                tx,
                c.key(),
                Some(&c),
                &stop,
                &Prior::Expected(left)
            )?
            .is_some()
        );
        Ok(())
    })
    .unwrap();
    let (launch, current) = call(Operation::Preflight, slow());
    assert!(!launch && current.as_ref() == Some(&wait));
    assert!(!fs::read_to_string(&path).unwrap().contains("null"));
    fs::write(root.join("tracked"), "edited").unwrap();
    let (launch, current) = call(Operation::Preflight, slow());
    assert!(launch && current == Some(wait) && !path.exists());
}

#[test]
fn a_second_prepare_or_foreign_verdict_cannot_pay_the_private_offer() {
    if crate::isolate_handoff() {
        return;
    }
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let scratch = d.scratch.clone();
    let g = open(&d, &root, start("main", "resume"));
    d.shutdown();
    for (i, foreign) in [false, true].into_iter().enumerate() {
        let token = format!("{i:032x}");
        let end = by();
        let request = Request::Native {
            settings: settings(&root),
            op: Operation::Admit {
                engine: None,
                prior: Prior::Paired,
            },
            hook: paired(g.clone()),
        };
        let packet = |r| native::encode_request(&scratch, &token, r, end).unwrap();
        let (pair, body) = Pair::start(
            Path::new(DEV),
            &scratch,
            &root,
            &token,
            &packet(&request),
            end,
        )
        .unwrap();
        let Reply::Hook {
            route: Route::Private,
            reply:
                HookReply::Answer {
                    report: Some(report),
                    ..
                },
        } = native::decode_reply(&token, &request, &body)
            .unwrap()
            .unwrap()
        else {
            panic!("missing private report")
        };
        let other = Request::Native {
            settings: changed(&root),
            op: Operation::PrivateVerdict,
            hook: Hook {
                action: Action::Verdict {
                    report,
                    accepted: true,
                },
                ..paired(g.clone())
            },
        };
        assert!(
            pair.verdict(&packet(if foreign { &other } else { &request }))
                .is_err()
        );
        assert!(unpaid(&scratch, &root, &g));
    }
}

#[path = "native_pair/fast.rs"]
mod fast;

#[path = "checked_open.rs"]
mod checked_open;
