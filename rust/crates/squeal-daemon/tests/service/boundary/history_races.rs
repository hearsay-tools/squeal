use super::*;

// A job's captures drop after COMMIT, outside SQL. Block the next job only.
struct Pause(mpsc::Receiver<()>);
impl Drop for Pause {
    fn drop(&mut self) {
        self.0.recv_timeout(Duration::from_secs(5)).unwrap();
    }
}

fn pause(w: &writer::Writer, id: &str) -> mpsc::SyncSender<()> {
    let (release, rx) = mpsc::sync_channel(1);
    let pause = Pause(rx);
    drop(
        w.submit(Job::new(id, Priority::Edit, move |_| {
            let _keep = &pause;
            Ok(())
        }))
        .unwrap(),
    );
    release
}

#[test]
fn guarded_open_rejects_stop_removed_in_main_after_submission() {
    let f = Fixture::new();
    stop(&f);
    let w = &f.service.writers[0];
    let id = main(&f).identity().worktree_id.clone();
    let release = pause(w, &id);
    let mut removal = w
        .submit(Job::new(id.clone(), Priority::Edit, move |tx| {
            tx.execute("DELETE FROM meta WHERE key='daemon-stopped:'||?", [&id])
        }))
        .unwrap();
    let before = w.stats().submitted;
    thread::scope(|scope| {
        let opening = scope.spawn(|| peer(&f, &tool(), false));
        wait(|| w.stats().submitted > before);
        release.send(()).unwrap();
        assert!(matches!(opening.join().unwrap(), Err(Refusal::Failed)));
    });
    assert!(matches!(
        removal.poll(),
        Some(writer::Completion::Committed(1))
    ));
    let missing = writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        main(&f).resolve(tx)
    })
    .unwrap();
    assert!(missing.is_none());
}

#[test]
fn guarded_repeat_rechecks_the_stop_file_after_revoke_and_drain() {
    let f = Fixture::new();
    let s = &f.service;
    let g = open(s, &f.settings);
    let id = main(&f).identity().worktree_id.clone();
    let digest =
        squeal_keys::digest::sha256_hex(&[s.scratch.clone_id().as_bytes(), b"\0", id.as_bytes()]);
    let path = s
        .scratch
        .socket()
        .unwrap()
        .with_file_name(format!("stop-{digest}.json"));
    let mark = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
    fs::write(mark.path(), r#"{"at":1,"untilStart":true,"tree":null}"#).unwrap();
    let w = &s.writers[0];
    let release = pause(w, &id);
    let before = w.stats().submitted;
    thread::scope(|scope| {
        let renewing = scope.spawn(|| peer(&f, &prepare("main", None), false));
        wait(|| w.stats().submitted > before);
        let _file = mark.persist_noclobber(&path).unwrap();
        release.send(()).unwrap();
        let result = renewing.join().unwrap();
        fs::remove_file(&path).unwrap();
        assert!(matches!(result, Err(Refusal::Unavailable)));
    });
    let c = writer::snapshot(&s.scratch, StoreKind::Main, |tx| main(&f).resolve(tx))
        .unwrap()
        .unwrap();
    assert!(c.generation() == &g);
    assert_eq!(owed(&f, "main"), Some(false));
}

#[test]
fn a_later_open_cannot_fill_this_calls_absence() {
    let f = Fixture::new();
    stop(&f);
    let hook = tool();
    let mut first = None;
    let outcome = HistoryAccess(&f.service).admit(
        &f.settings,
        &hook,
        HistoryRequest::Prepare(None),
        end(),
        |h| {
            let ctx = h.call()?;
            assert!(ctx.pins.is_none());
            first = Some(open(&f.service, &f.settings));
            Ok(hooks::drive(ctx, &hook)?.encode()?)
        },
    );
    assert_eq!(outcome, Err(Refusal::Conflict));
    let c = writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        main(&f).resolve(tx)
    })
    .unwrap()
    .unwrap();
    assert!(Some(c.generation()) == first.as_ref());
    assert_eq!(owed(&f, "main"), Some(false));
}

#[test]
fn late_vote_cannot_clear_a_same_millisecond_renewal() {
    let f = Fixture::new();
    let prompt = prepare("main", None);
    open(&f.service, &f.settings);
    let history = HistoryAccess(&f.service);
    let mut epoch = String::new();
    let prepare = HistoryRequest::Prepare(None);
    let value = history
        .admit(&f.settings, &prompt, prepare, end(), |h| {
            epoch = h.epoch().to_owned();
            Ok(hooks::drive(h.call()?, &prompt)?.encode()?)
        })
        .unwrap();
    let Reply::Answer {
        report: Some(report),
        generation: Some(g),
        ..
    } = Reply::decode(&value).unwrap()
    else {
        panic!("expected registration")
    };
    history
        .admit(
            &f.settings,
            &prompt,
            HistoryRequest::Prepare(None),
            end(),
            |h| {
                let ctx = h.call()?;
                let c = ctx.pins.as_ref().unwrap().0.clone();
                assert!(c.generation() == &g);
                let inputs = Inputs {
                    scratch: ctx.scratch,
                    env: ctx.env,
                    presence: ctx.presence()?,
                };
                // Inject the competing lifecycle operation at the exact same clock tick.
                let successor = hook_registration::open(
                    ctx.owner,
                    &mut ctx.fence,
                    Open::Repeat(&c),
                    prompt.harness,
                    None,
                    c.registered_at(),
                    inputs,
                    ctx.deadline,
                )?
                .unwrap()
                .consumer;
                assert_eq!(successor.registered_at(), c.registered_at());
                assert!(successor.generation() != &g);
                ctx.adopt(successor)?;
                Ok(squeal_json::object! {})
            },
        )
        .unwrap();
    let vote = Hook {
        action: Action::Verdict {
            report,
            accepted: true,
        },
        ..prompt
    };
    let result = history.admit(
        &f.settings,
        &vote,
        HistoryRequest::Bound(&epoch),
        end(),
        |h| Ok(hooks::drive(h.call()?, &vote)?.encode()?),
    );
    assert_eq!(result, Err(Refusal::Conflict));
    assert_eq!(owed(&f, "main"), Some(false));
}
