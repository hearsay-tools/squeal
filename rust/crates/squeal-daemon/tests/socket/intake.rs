//! 032 D16 intake: one lock orders admission, the Ready take and Stopping.
use super::*;
use squeal_hooks::{Action, Event, Harness, Prepare};
use squeal_json::Value;
use std::{collections::BTreeMap, path::PathBuf, sync::Barrier, thread};

fn settings(root: &str, extra: usize) -> Settings {
    let mut env = BTreeMap::new();
    env.insert("PATH".into(), "x".repeat(extra).into());
    Settings {
        root: PathBuf::from(root),
        home: "/h".into(),
        git: "/usr/bin/git".into(),
        node: "/usr/bin/node".into(),
        bundle: "/b".into(),
        env,
    }
}
fn hook() -> Hook {
    Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action: Action::Prepare(Box::new(Prepare {
            generation: None,
            started_ms: 1,
            process: None,
            command: "squeal".into(),
            skill: None,
            event: Event::Start { source: None },
        })),
    }
}
fn intake() -> Intake {
    Intake::new(Arc::new(AtomicU8::new(Lifecycle::Starting as u8)))
}
fn word(reply: &Reply) -> Option<&str> {
    reply
        .as_ref()
        .ok()
        .and_then(|v: &Value| v["intent"].as_str())
}

#[test]
fn starting_accepts_once_ready_takes_all_and_later_frames_are_told_ready() {
    let i = intake();
    let now = Instant::now();
    assert_eq!(
        word(&i.admit(settings("/a", 1), hook(), now)),
        Some("accepted")
    );
    assert_eq!(
        word(&i.admit(settings("/b", 1), hook(), now)),
        Some("accepted")
    );
    let taken = i.ready();
    assert_eq!(taken.len(), 2);
    assert_eq!(i.pending(), (0, 0));
    assert_eq!(
        word(&i.admit(settings("/c", 1), hook(), now)),
        Some("ready")
    );
    assert!(i.ready().is_empty(), "one take only");
}

#[test]
fn an_equal_duplicate_coalesces_without_renewal_and_a_conflict_voids_the_root() {
    let i = intake();
    let first = Instant::now();
    i.admit(settings("/a", 1), hook(), first).unwrap();
    let later = first + Duration::from_secs(20);
    assert_eq!(
        word(&i.admit(settings("/a", 1), hook(), later)),
        Some("accepted")
    );
    assert_eq!(i.pending().0, 1);
    assert_eq!(
        i.admit(settings("/a", 2), hook(), later),
        Err(Refusal::Conflict)
    );
    // Not last-writer-wins: the root stays void, even for the first settings.
    assert_eq!(
        i.admit(settings("/a", 1), hook(), later),
        Err(Refusal::Conflict)
    );
    let taken = i.ready();
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].accepted, first, "a duplicate never renews");
    assert!(taken[0].conflicted());
    assert!(!taken[0].expired(taken[0].ready + LIFETIME - Duration::from_millis(1)));
    assert!(taken[0].expired(taken[0].ready + LIFETIME));
}

#[test]
fn count_and_byte_bounds_refuse_without_evicting_accepted_entries() {
    let i = intake();
    let now = Instant::now();
    for n in 0..MAX_INTENTS {
        i.admit(settings(&format!("/r{n}"), 1), hook(), now)
            .unwrap();
    }
    assert_eq!(i.admit(settings("/x", 1), hook(), now), Err(Refusal::Busy));
    assert_eq!(i.pending().0, MAX_INTENTS);
    let j = intake();
    // Each frame stays under the request cap; the total cap refuses the sixth.
    let big = 200_000;
    for root in ["/a", "/b", "/c", "/d", "/e"] {
        j.admit(settings(root, big), hook(), now).unwrap();
    }
    assert_eq!(
        j.admit(settings("/f", big), hook(), now),
        Err(Refusal::Busy)
    );
    assert_eq!(j.pending().0, 5);
}

/// The bound counts what an entry retains, the hook identity too. With
/// 66 kB of settings and an 8 kB command (the hook's own cap), settings
/// alone would admit 15; the complete intents stop at 14.
#[test]
fn the_byte_bound_counts_the_hook_identity_with_the_settings() {
    let i = intake();
    let now = Instant::now();
    let heavy = || {
        let mut h = hook();
        if let Action::Prepare(p) = &mut h.action {
            p.command = "c".repeat(8192).into();
        }
        h
    };
    let mut accepted = 0;
    let refused = loop {
        match i.admit(settings(&format!("/r{accepted}"), 66_000), heavy(), now) {
            Ok(_) => accepted += 1,
            Err(why) => break why,
        }
        assert!(accepted <= MAX_INTENTS);
    };
    assert_eq!((accepted, refused), (14, Refusal::Busy));
    let (count, bytes) = i.pending();
    assert_eq!(count, 14);
    assert!(
        bytes > 14 * (66_000 + 8192) && bytes <= MAX_BYTES,
        "{bytes}"
    );
}

#[test]
fn stopping_accepts_nothing_and_drops_untaken_settings() {
    let i = intake();
    let now = Instant::now();
    i.admit(settings("/a", 1), hook(), now).unwrap();
    i.stopping();
    assert_eq!(i.pending(), (0, 0));
    assert_eq!(
        i.admit(settings("/b", 1), hook(), now),
        Err(Refusal::Unavailable)
    );
    assert!(i.ready().is_empty(), "no Ready after Stopping");
    let j = intake();
    j.ready();
    j.stopping();
    assert_eq!(
        j.admit(settings("/b", 1), hook(), now),
        Err(Refusal::Unavailable)
    );
}

/// Frames crossing the flip: every acceptance is in the one take, every
/// other answer is an explicit `ready`. Nothing is stranded.
#[test]
fn admission_racing_the_ready_flip_strands_nothing() {
    for _ in 0..200 {
        let i = Arc::new(intake());
        let start = Arc::new(Barrier::new(9));
        let callers: Vec<_> = (0..8)
            .map(|n| {
                let (i, start) = (i.clone(), start.clone());
                thread::spawn(move || {
                    start.wait();
                    let reply = i.admit(settings(&format!("/r{n}"), 1), hook(), Instant::now());
                    (format!("/r{n}"), word(&reply).map(str::to_owned))
                })
            })
            .collect();
        start.wait();
        let taken: Vec<_> = i.ready().into_iter().map(|e| e.settings.root).collect();
        for c in callers {
            let (root, said) = c.join().unwrap();
            match said.as_deref() {
                Some("accepted") => assert!(taken.contains(&PathBuf::from(&root))),
                Some("ready") => assert!(!taken.contains(&PathBuf::from(&root))),
                other => panic!("{root}: {other:?}"),
            }
        }
    }
}

#[test]
fn a_cold_store_does_not_spend_the_validation_handoff_budget() {
    let i = intake();
    let before = Instant::now() - Duration::from_secs(73);
    i.admit(settings("/a", 1), hook(), before).unwrap();
    i.admit(settings("/b", 1), hook(), before).unwrap();
    let duplicate = i.admit(settings("/b", 1), hook(), Instant::now());
    let ready = Instant::now();
    let taken = i.ready();
    assert_eq!(taken.len(), 2);
    assert!(!taken[0].expired(ready));
    assert_eq!(word(&duplicate), Some("accepted"));
    for intent in taken {
        assert!(!intent.conflicted());
        assert!(intent.expired(Instant::now() + LIFETIME));
    }
}

#[test]
fn a_session_end_withdraws_only_that_session_and_releases_its_budget() {
    let i = intake();
    let root = std::path::Path::new("/a");
    let mut second = hook();
    second.session = "other".into();
    i.admit(settings("/a", 1), hook(), Instant::now()).unwrap();
    i.admit(settings("/a", 1), second.clone(), Instant::now())
        .unwrap();
    let mut end = Hook {
        harness: Harness::Codex,
        session: hook().session,
        agent: "main".into(),
        action: squeal_hooks::Lifecycle::EndSession { generation: None },
    };
    let both = i.pending();
    assert!(i.withdraw(root, &end));
    assert_eq!(i.pending(), both);
    end.harness = Harness::ClaudeCode;
    assert!(i.withdraw(root, &end));
    assert_eq!(i.pending(), (1, size(&settings("/a", 1), &second).unwrap()));
    let taken = i.ready();
    assert_eq!(taken.len(), 1);
    assert!(taken[0].hook == second);
    assert!(!i.withdraw(root, &end));
}
