use super::*;
use squeal_daemon::{receipts, settlement::Contact, surfaces::*};
use std::sync::mpsc;
const C: StoreKind = StoreKind::Code;
const L: StoreKind = StoreKind::Lint;
const POLICY: Complexity = Complexity {
    threshold: 20,
    max_file_bytes: 524288,
};

// A successful Job's captures drop after COMMIT, outside both transaction
// and queue lock. Hold the writer there, not the consumer or receipt gate.
struct Pause(mpsc::SyncSender<()>, mpsc::Receiver<()>);
impl Drop for Pause {
    fn drop(&mut self) {
        self.0.send(()).unwrap();
        let _ = self.1.recv_timeout(Duration::from_secs(5));
    }
}
pub(super) fn pause(r: &Rig, kind: StoreKind) -> mpsc::Sender<()> {
    let (entered, ready) = mpsc::sync_channel(1);
    let (release, wait) = mpsc::channel();
    let barrier = Pause(entered, wait);
    drop(
        r.writers
            .writer(kind)
            .submit(Job::new(r.root.clone(), Priority::Edit, move |_| {
                let _keep = &barrier;
                Ok(())
            }))
            .unwrap(),
    );
    ready.recv_timeout(Duration::from_secs(5)).unwrap();
    release
}
fn sql(r: &Rig, kind: StoreKind, query: String) {
    r.job(
        kind,
        Job::new(r.root.clone(), Priority::Edit, move |tx| {
            tx.execute_batch(&query)
        }),
    );
}
fn seed(r: &Rig, c: &consumers::Pin) -> Target {
    let target = Target {
        consumer: c.key().identity().clone(),
        generation: c.generation().clone(),
    };
    let id = r.root.clone();
    sql(
        r,
        C,
        format!(
            r#"INSERT INTO meta VALUES('pass:{id}','{{"revision":1}}');
        INSERT INTO checks VALUES(1,'x.ts','f',0);
        INSERT INTO files VALUES('{id}','x.ts','a','typescript',1,128,1,0);
        INSERT INTO counts VALUES('a','typescript',1,'[{{"qualifiedName":"f","occurrence":0,"range":{{"startLine":1}},"complexity":23}}]','[]',1);
        INSERT INTO states VALUES('{id}',1,'complexity','pass',18,20,10,'a',1,NULL,NULL);"#
        ),
    );
    r.job(
        C,
        seed_code(target.clone(), 50, POLICY, "sq".into(), vec![]),
    );
    r.job(L, seed_lint(target.clone(), 50, "sq".into()));
    sql(r, C, format!("UPDATE states SET outcome='fail',value=23,edited_revision=2,edited_at=100;
        INSERT INTO transitions VALUES(NULL,'{id}',1,'complexity','pass-to-fail','pass','fail',18,23,20,2,100);"));
    sql(
        r,
        L,
        format!(
            r#"INSERT INTO checks VALUES(1,'x.js','eslint');
        INSERT INTO states VALUES ('{id}',1,'fail','K','fail','F','blob',2,0,NULL,100);
        INSERT INTO transitions VALUES(NULL,'{id}',1,'pass-to-fail','[{{"rule":"a","message":"bad"}}]','[]',2,100);"#
        ),
    );
    target
}
fn read(r: &Rig, t: &Target) -> (Code, Lint) {
    let rd = Read {
        target: t,
        at: 200,
        since: None,
        boundary: Boundary::Tool,
        command: "sq",
        blocking: false,
    };
    (
        prepare_code(&r.scratch, rd, POLICY, Alongside::default()).unwrap(),
        prepare_lint(&r.scratch, rd).unwrap(),
    )
}
fn bundle(r: &Rig, c: &consumers::Pin, t: &Target) -> Bundle {
    let (code, lint) = read(r, t);
    assert_eq!((code.lines.len(), lint.lines.len()), (1, 1));
    let mut effects = Bundle::new(c);
    effects.contact = Contact::Delivered;
    effects
        .side(code.patch.unwrap())
        .unwrap()
        .side(lint.patch.unwrap())
        .unwrap()
}

#[test]
fn rejected_report_leaves_both_sides_then_changed_code_mark_does_not_consume_lint_recovery() {
    let r = Rig::new();
    let (p, c) = r.register("A");
    let t = seed(&r, &c);
    let offer = || {
        r.book
            .offer(r.book.reserve(&p, end()).unwrap(), bundle(&r, &c, &t))
            .unwrap()
    };
    r.book.verdict(&p, &offer(), false, 2, end()).unwrap();
    assert_eq!(r.times("A"), (1, None));
    let id = offer();
    assert!(r.job(C, read(&r, &t).0.patch.unwrap().acknowledge()));
    let root = r.root.clone();
    sql(
        &r,
        L,
        format!(
            r#"UPDATE states SET outcome='pass',judged_key='P',judged_outcome='pass',judged_fingerprint=NULL;
    INSERT INTO transitions VALUES(NULL,'{root}',1,'fail-to-pass','[]','[{{"rule":"a","message":"bad"}}]',3,110);"#
        ),
    );
    let settled = r.book.verdict(&p, &id, true, 201, end()).unwrap().unwrap();
    assert_eq!(settled.code, Some(Ok(false)));
    assert_eq!(settled.lint, Some(Ok(true)));
    assert_eq!(r.times("A"), (201, Some(201)));
    let (code, lint) = read(&r, &t);
    assert!(code.lines.is_empty());
    assert_eq!(lint.lines.len(), 1);
    assert!(lint.lines[0].as_str().unwrap().starts_with("PASS lint:"));
    let lease = r.book.reserve(&p, end()).unwrap();
    let effects = Bundle::new(&c).side(lint.patch.unwrap()).unwrap();
    let id = r.book.offer(lease, effects).unwrap();
    r.book.verdict(&p, &id, true, 202, end()).unwrap();
    assert!(read(&r, &t).1.lines.is_empty());
}

#[test]
fn retirement_after_code_enqueue_fences_code_and_prevents_lint() {
    let r = Rig::new();
    let (p, c) = r.register("A");
    let (peer, _) = r.register("B");
    let t = seed(&r, &c);
    let id = r
        .book
        .offer(r.book.reserve(&p, end()).unwrap(), bundle(&r, &c, &t))
        .unwrap();
    let start = |kind| r.book.wait(&p, kind, end(), ()).unwrap();
    let idle = start(receipts::WaitKind::Idle);
    let slow = start(receipts::WaitKind::Slow);
    let fast = start(receipts::WaitKind::Fast);
    let claim = r.book.poll(&p, &slow).unwrap();
    let pending = r.book.poll(&p, &fast).unwrap();
    let release = pause(&r, C);
    let code = r.writers.writer(C);
    let lint = r.writers.writer(L);
    let before = lint.stats().submitted;
    thread::scope(|s| {
        let vote = s.spawn(|| r.book.verdict(&p, &id, true, 200, end()));
        let by = end();
        while code.stats().depth == 0 {
            assert!(Instant::now() < by);
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(r.times("A"), (200, Some(200)));
        assert!(matches!(
            r.book.reserve(&p, end()),
            Err(receipts::Error::Busy)
        ));
        // Writer exclusion must not pin checked-out waits until their timeout.
        r.book.cancel(&p, &idle).unwrap();
        assert!(matches!(
            r.book.claim(claim, end()),
            Err(receipts::Error::Busy)
        ));
        assert!(matches!(r.book.defer(pending), Err(receipts::Error::Busy)));
        for done in [&slow, &fast] {
            assert_eq!(r.book.cancel(&p, done), Err(receipts::Error::Stale));
        }
        let other = r.book.reserve(&peer, end()).unwrap();
        r.book.release(other).unwrap();
        r.book.retire();
        release.send(()).unwrap();
        assert!(matches!(vote.join().unwrap(), Err(Error::Stale)));
        assert_eq!(lint.stats().submitted, before);
        r.book.fence().unwrap();
    });
    let (code, lint) = read(&r, &t);
    assert!(code.lines.is_empty());
    assert_eq!(lint.lines.len(), 1);
}

#[test]
fn lost_main_ticket_quarantines_even_past_expiry_until_revocation_and_drain() {
    let r = Rig::new();
    let (pin, c) = r.register("A");
    let release = pause(&r, StoreKind::Main);
    let by = Instant::now() + Duration::from_millis(150);
    let mut effects = Bundle::new(&c);
    effects.contact = Contact::Delivered;
    let id = r
        .book
        .offer(r.book.reserve(&pin, by).unwrap(), effects)
        .unwrap();
    assert!(matches!(
        r.book.verdict(&pin, &id, true, 10, end()),
        Err(Error::Ambiguous)
    ));
    assert_eq!(r.times("A"), (1, None));
    assert!(matches!(
        r.book.reserve(&pin, end()),
        Err(receipts::Error::Busy)
    ));
    assert!(matches!(
        r.book
            .immediate(&pin, &c, Action::Prompt, end(), |_| Ok(true)),
        Err(Error::Busy)
    ));
    assert!(matches!(
        r.book.verdict(&pin, &id, true, 11, end()),
        Err(Error::Busy)
    ));
    r.book.revoke(&pin).unwrap();
    release.send(()).unwrap();
    r.book.drain().unwrap();
    assert_eq!(r.times("A"), (10, Some(10)));
    let p = r
        .book
        .enroll(Hook {
            harness: Harness::ClaudeCode,
            session: "A".into(),
            agent: "main".into(),
            action: c.generation().clone(),
        })
        .unwrap();
    assert!(matches!(
        r.book.verdict(&p, &id, true, 12, end()),
        Err(Error::Stale)
    ));
    r.book.reserve(&p, end()).unwrap();
}

#[test]
fn replacement_at_the_same_time_in_sql_prevents_all_three_old_writes() {
    let r = Rig::new();
    let (p, c) = r.register("A");
    let t = seed(&r, &c);
    let lease = r.book.reserve(&p, end()).unwrap();
    let id = r.book.offer(lease, bundle(&r, &c, &t)).unwrap();
    let key = c.key().clone();
    let replacement = r.write(move |tx| {
        Ok(consumers::open(
            tx,
            &key,
            &Origin::Start {
                source: Some("resume".into()),
            },
            &Facts::new(1, Harness::ClaudeCode),
        )?
        .consumer)
    });
    assert_eq!(c.registered_at(), replacement.registered_at());
    assert!(replacement.generation() != c.generation());
    let submitted = || [C, L].map(|kind| r.writers.writer(kind).stats().submitted);
    let before = submitted();
    assert!(matches!(
        r.book.verdict(&p, &id, true, 201, end()),
        Err(Error::Stale)
    ));
    assert_eq!(submitted(), before);
    assert_eq!(r.times("A"), (1, None));
    let _still_owed = bundle(&r, &c, &t);
}
