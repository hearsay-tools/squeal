//! 032-192. One RecordWait synchronization, not a credential per poll.
use super::*;
use squeal_daemon::settlement::observer::Binding;
use squeal_keys::digest::sha256;

fn binding() -> Binding {
    Binding {
        digest: [1; 32],
        clock: [2; 32],
        boot: [4; 16],
        now_ns: 1,
        expires_ns: 60_000_000_001,
        sampled: Instant::now(),
    }
}

#[test]
fn lost_reply_cannot_reopen_a_committed_burn() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let (p, issued) = r
        .book
        .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(true))
        .unwrap();
    assert!(issued.a != issued.b);
    let burn = |secret, binding| {
        r.book
            .consume_observer(&p, &turn, binding, secret, end(), |_| Ok(true))
    };
    assert!(burn(issued.b, binding()).is_err());
    assert!(burn([0; 32], binding()).is_err());
    assert!(
        burn(
            issued.a,
            Binding {
                digest: [3; 32],
                ..binding()
            }
        )
        .is_err()
    );
    let (_, commitment) = burn(issued.a, binding()).unwrap();
    assert!(commitment == sha256(&[&issued.b]));
    assert!(burn(issued.a, binding()).is_err());
    assert!(
        r.read(|tx| c.read(tx, Slot::StopWait))
            .waits(Harness::ClaudeCode)
    );
}

fn rows(r: &Rig) -> Vec<String> {
    r.read(|tx| {
        tx.prepare("SELECT value FROM meta WHERE key GLOB 'dev.observer:*' ORDER BY key")?
            .query_map([], |row| row.get(0))?
            .collect()
    })
}

fn canonical_root(r: &Rig) -> String {
    r._dir
        .path()
        .canonicalize()
        .unwrap()
        .to_str()
        .unwrap()
        .into()
}

fn peer(r: &Rig, c: &consumers::Pin, root: String) -> (Authority<Held, ()>, Pin) {
    let book = Authority::new(
        Route {
            server: "d".repeat(32),
            registration: "e".repeat(32),
            root,
        },
        &r.writers,
    );
    let p = book
        .enroll(Hook {
            harness: Harness::ClaudeCode,
            session: c.key().identity().session_id.as_str().into(),
            agent: "main".into(),
            action: c.generation().clone(),
        })
        .unwrap();
    (book, p)
}

#[test]
fn one_opening_across_independent_receipt_gates() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let (p, issued) = r
        .book
        .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(true))
        .unwrap();
    let root = canonical_root(&r);
    let (wrong, foreign) = peer(&r, &c, format!("{root}/other"));
    assert!(matches!(
        wrong.consume_observer(&foreign, &turn, binding(), issued.a, end(), |_| Ok(true)),
        Err(Error::Stale)
    ));
    let (other, q) = peer(&r, &c, root);
    let gate = std::sync::Barrier::new(2);
    let claim = |book: &Authority<Held, ()>, pin: &Pin| {
        gate.wait();
        book.consume_observer(pin, &turn, binding(), issued.a, end(), |_| Ok(true))
    };
    thread::scope(|s| {
        let t = s.spawn(|| claim(&other, &q));
        let left = claim(&r.book, &p);
        let right = t.join().unwrap();
        assert!(matches!(
            (left, right),
            (Ok(_), Err(Error::Stale)) | (Err(Error::Stale), Ok(_))
        ));
    });
    assert!(rows(&r).is_empty());
}

#[test]
fn quota_is_clone_wide_and_only_comparable_expiry_reclaims_it() {
    use squeal_keys::digest::{hex, sha256_hex};
    let r = Rig::new();
    let (p, c) = r.register("raw-session-sentinel");
    let (q, d) = r.register("other");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let second = r.read(|tx| d.turn_stamp(tx));
    let writer = r.writers.writer(StoreKind::Main);
    let before = writer.stats().commits;
    let mut secrets = Vec::new();
    for _ in 0..32 {
        secrets.push(
            r.book
                .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(true))
                .unwrap()
                .1,
        );
    }
    assert_eq!(writer.stats().commits - before, 32);
    let slots = rows(&r);
    assert_eq!(slots.len(), 32);
    for (row, proof) in slots.iter().zip(&secrets) {
        assert!(row.len() <= 1024 && !row.contains("raw-session-sentinel"));
        for secret in [&proof.a, &proof.b] {
            assert!(row.contains(&sha256_hex(&[secret])) && !row.contains(&hex(secret)));
        }
    }
    let attempt = |b| {
        r.book
            .record_wait_issue(&q, &second, b, end(), |_| Ok(true))
    };
    let late = Binding {
        now_ns: binding().expires_ns,
        expires_ns: 120_000_000_001,
        ..binding()
    };
    assert!(matches!(attempt(binding()), Err(Error::Busy)));
    assert!(matches!(
        attempt(Binding {
            clock: [9; 32],
            ..late
        }),
        Err(Error::Busy)
    ));
    assert!(r.read(|tx| d.read(tx, Slot::StopWait)).stored().is_none());
    assert!(slots == rows(&r));
    let (q, issued) = attempt(late).unwrap();
    assert_eq!(rows(&r).len(), 1);
    r.book
        .finish_observer(&q, &second, late, (issued, None), end(), |_| Ok(true))
        .unwrap();
    assert!(rows(&r).is_empty());
}

#[test]
fn replacement_and_prompt_aba_fail_even_with_recomputed_current_pins() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let first = r.read(|tx| c.turn_stamp(tx));
    let (p, proof) = r
        .book
        .record_wait_issue(&p, &first, binding(), end(), |_| Ok(true))
        .unwrap();
    let next = r
        .book
        .immediate(&p, &c, Action::ResetPrompt, end(), |_| Ok(true))
        .unwrap();
    let turn = r.read(|tx| c.turn_stamp(tx));
    for (pin, stamp) in [(&p, &first), (&next, &first), (&next, &turn)] {
        assert!(matches!(
            r.book
                .consume_observer(pin, stamp, binding(), proof.a, end(), |_| Ok(true)),
            Err(Error::Stale)
        ));
    }
    let (next, second) = r
        .book
        .record_wait_issue(&next, &turn, binding(), end(), |_| Ok(true))
        .unwrap();
    assert_eq!(rows(&r).len(), 1);
    r.book.revoke(&next).unwrap();
    r.book.drain().unwrap();
    let (q, d) = r.register("one");
    assert_eq!(d.registered_at(), c.registered_at());
    let replacement = r.read(|tx| d.turn_stamp(tx));
    r.book
        .record_wait_stamped(&q, &replacement, end(), |_| Ok(true))
        .unwrap();
    assert!(matches!(
        r.book
            .consume_observer(&q, &replacement, binding(), second.a, end(), |_| Ok(true)),
        Err(Error::Stale)
    ));
    r.book
        .record_wait_issue(&q, &replacement, binding(), end(), |_| Ok(true))
        .unwrap();
    assert_eq!(rows(&r).len(), 1);
    r.book.revoke(&q).unwrap();
    r.book.drain().unwrap();
    assert!(r.write(move |tx| d.end(tx, 1)));
    let (p, c) = r.register("another");
    let turn = r.read(|tx| c.turn_stamp(tx));
    r.book
        .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(true))
        .unwrap();
    assert_eq!(rows(&r).len(), 1);
}

#[test]
fn deadline_domain_and_original_expiry_are_not_caller_credit() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let (p, issued) = r
        .book
        .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(true))
        .unwrap();
    for b in [
        Binding {
            clock: [7; 32],
            ..binding()
        },
        Binding {
            boot: [7; 16],
            ..binding()
        },
        Binding {
            now_ns: 0,
            ..binding()
        },
        Binding {
            now_ns: binding().expires_ns,
            ..binding()
        },
        Binding {
            expires_ns: binding().expires_ns + 1,
            ..binding()
        },
        Binding {
            sampled: Instant::now() - Duration::from_secs(61),
            ..binding()
        },
    ] {
        assert!(
            r.book
                .consume_observer(&p, &turn, b, issued.a, end(), |_| Ok(true))
                .is_err()
        );
    }
    assert!(matches!(
        r.book
            .consume_observer(&p, &turn, binding(), issued.a, Instant::now(), |_| Ok(true)),
        Err(Error::Expired)
    ));
    assert!(matches!(
        r.book.record_wait_issue(
            &p,
            &turn,
            Binding {
                expires_ns: u64::MAX,
                ..binding()
            },
            end(),
            |_| Ok(true)
        ),
        Err(Error::Stale)
    ));
    assert_eq!(rows(&r).len(), 1);
}

#[path = "observer/faults.rs"]
mod faults;
