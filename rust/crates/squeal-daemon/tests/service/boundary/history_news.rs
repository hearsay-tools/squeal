use super::super::history::{context, main, peer, quiet, stop, tool};
use super::*;
use crate::{
    receipts::Private,
    service::hooks::drive::{Applied, immediate},
};

// Release the peer and all its writers. No private operation may use an engine.
struct Offline {
    _dir: tempfile::TempDir,
    scratch: Scratch,
    settings: Settings,
    key: Key,
}

impl Offline {
    fn take(mut f: Fixture) -> Self {
        Self {
            key: main(&f),
            _dir: std::mem::replace(&mut f._tmp, tempfile::tempdir().unwrap()),
            scratch: f.service.scratch.clone(),
            settings: f.settings.clone(),
        }
    }

    fn call(&self, hook: &Hook, accepted: bool) -> Reply {
        let mut private =
            Private::<hooks::Continuation>::open(&self.scratch, &self.settings.root, end())
                .unwrap();
        let (pin, answer) = private
            .with_call(&self.settings, hook, None, |ctx| {
                let reply = hooks::drive(ctx, hook)?;
                Ok((ctx.pins.as_ref().unwrap().1.clone(), reply))
            })
            .unwrap();
        match &answer {
            Reply::Answer {
                report: Some(report),
                ..
            } => {
                let settled = private
                    .suspend(pin, report.clone())
                    .unwrap()
                    .verdict(
                        report,
                        accepted,
                        hooks::now().unwrap(),
                        end(),
                        |_, _, _, _| panic!("no departure"),
                    )
                    .unwrap();
                assert_eq!(settled.is_some(), accepted);
            }
            Reply::Answer { report: None, .. } => private.close().unwrap(),
            _ => panic!("unexpected history reply"),
        }
        answer
    }

    fn consumer(&self, g: &Generation, idle: bool) {
        writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
            let c = self.key.resolve(tx)?.unwrap();
            assert!(c.generation() == g);
            assert_eq!(c.turn(tx)?.holds, 0);
            assert_eq!(c.turn(tx)?.idle.is_some(), idle);
            assert!(c.read(tx, Slot::RegistrationOwed)?.stored().is_none());
            assert!(c.read(tx, Slot::TestCommandDenied)?.stored().is_none());
            assert!(c.read(tx, Slot::Uncovered)?.stored().is_none());
            Ok(())
        })
        .unwrap();
    }
}

#[test]
fn private_stopped_tool_registers_and_renews_without_inventing_edit_evidence() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let f = Fixture::new();
    stop(&f);
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"delivery":{"uncoveredEdits":true},"testCommand":{"denyWhenCurrent":true}}"#,
    )
    .unwrap();
    let offline = Offline::take(f);
    let (a, text) = context(offline.call(&tool(), false));
    assert!(text.contains(header::OPENING) && text.contains("sq start"));
    let (b, text) = context(offline.call(&tool(), true));
    assert!(b != a && text.contains(header::OPENING));
    for _ in 0..2 {
        quiet(offline.call(&tool(), true));
        offline.consumer(&b, false);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn paid_history_resets_holds_but_keeps_idle_and_known_failure_on_loss() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let (f, id) = live();
    let g = open(&f.service, &f.settings);
    let paired = prepare("main", Some(g.clone()));
    let r = spoken(&f, &id, &paired, &["Known failures: 0"]);
    vote(&f, &id, &paired, r, true);
    f.service
        .event(&f.settings.root, &id, &paired, end(), |ctx, _| {
            let hold = settlement::Action::CountHold { holds: 0 };
            assert_eq!(immediate(ctx, hold, |_| Ok(true))?, Applied::Done);
            Ok(Miss)
        })
        .unwrap();
    run(&f, &id, FAIL);
    f.service.unregister(&f.settings.root, &id, end()).unwrap();
    stop(&f);
    let offline = Offline::take(f);
    let prompt = prepare("main", None);
    for (hook, accepted) in [(&prompt, false), (&tool(), true)] {
        let (got, text) = context(offline.call(hook, accepted));
        assert!(got == g);
        assert!(
            text.contains("PASS -> FAIL")
                && text.contains("works")
                && text.contains("stale")
                && !text.contains("as they are now")
                && !text.contains("Not validated"),
            "{text}"
        );
        offline.consumer(&g, !accepted);
    }
    quiet(offline.call(&prompt, true));
    quiet(offline.call(&tool(), true));
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_renewal_presents_recorded_inputs_without_a_live_claim() {
    let (f, id) = live();
    run(&f, &id, FAIL);
    f.service.unregister(&f.settings.root, &id, end()).unwrap();
    stop(&f);
    let initial = open(&f.service, &f.settings);
    let (got, text) = context(peer(&f, &tool(), true).unwrap());
    assert!(got != initial && !text.contains(header::OPENING));
    assert!(
        text.contains("Recorded at revision 1; workspace not confirmed.")
            && text.contains("1 of 1 test file matched recorded inputs")
            && text.contains("works")
            && !text.contains("as they are now"),
        "{text}"
    );
    quiet(peer(&f, &tool(), true).unwrap());
    quiet(peer(&f, &prepare("main", None), true).unwrap());
}
