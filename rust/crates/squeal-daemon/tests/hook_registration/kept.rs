use super::*;
use squeal_daemon::{
    receipts::{Authority, Route},
    settlement::{Bundle, Held},
};

#[test]
fn main_keep_preserves_both_paid_and_unpaid_and_in_turn_refuses_the_race() {
    for (harness, source) in [(Harness::ClaudeCode, "compact"), (Harness::Pi, "reload")] {
        let (_tmp, s, settings) = fixture();
        let _guard = ServerGuard::acquire(&s).unwrap();
        let w = Writers::open(&s).unwrap();
        let owner = Owner::new(&s, &w, context::forget);
        before_engine(&s, &settings, |env| {
            let run = |hook: &Hook<Lifecycle>| {
                handle(
                    &owner,
                    &mut Offline,
                    &settings.root,
                    hook,
                    12,
                    Some(inputs(&s, env)),
                    end(),
                )
            };
            let hook = Hook {
                harness,
                ..start(source)
            };
            let in_turn = Hook {
                action: Lifecycle::Open {
                    process: None,
                    origin: Origin::InTurn { primed: false },
                },
                ..hook.clone()
            };
            let LifecycleReply::Opened(g) = run(&hook)? else {
                panic!("first start")
            };
            let pin = resolve(&s, &key(&settings, "main"));
            assert!(pin.generation() == &g);
            let owed =
                || writer::snapshot(&s, StoreKind::Main, |tx| context::owed(tx, &pin)).unwrap();
            let book = Authority::<Held, ()>::new(
                Route {
                    server: "a".repeat(32),
                    registration: "b".repeat(32),
                    root: settings.root.to_str().unwrap().into(),
                },
                &w,
            );
            let receipt = book
                .enroll(Hook {
                    harness,
                    session: hook.session.clone(),
                    agent: hook.agent.clone(),
                    action: g.clone(),
                })
                .unwrap();
            // The kept start has no receipt. Only the original header can pay this debt.
            let offer = || {
                let lease = book.reserve(&receipt, end()).unwrap();
                let bundle = Bundle::new(&pin)
                    .registration(owed().unwrap().clear, |tx, c| {
                        context::forget(tx, c)?;
                        lifecycle::forget_lines(tx, c)
                    })
                    .unwrap();
                book.offer(lease, bundle).unwrap()
            };
            let rejected = offer();
            assert!(
                book.verdict(&receipt, &rejected, false, 12, end())
                    .unwrap()
                    .is_none()
            );
            assert!(run(&hook)? == LifecycleReply::Kept(g.clone()));
            assert!(matches!(run(&in_turn), Err(Refusal::Conflict)));
            assert!(owed().is_some());
            assert!(book.verdict(&receipt, &rejected, true, 12, end()).is_err());
            assert!(
                book.verdict(&receipt, &offer(), true, 12, end())
                    .unwrap()
                    .is_some()
            );
            assert!(run(&hook)? == LifecycleReply::Kept(g));
            assert!(matches!(run(&in_turn), Err(Refusal::Conflict)));
            assert!(owed().is_none());
            book.retire();
            book.fence().unwrap();
            // Same-ms replacement before a missing-prompt open: never return its pin.
            let LifecycleReply::Opened(next) = run(&Hook {
                harness,
                ..start("resume")
            })?
            else {
                panic!("replacement")
            };
            assert!(matches!(run(&in_turn), Err(Refusal::Conflict)));
            let current = resolve(&s, &key(&settings, "main"));
            assert!(current.generation() == &next && current.generation() != pin.generation());
            assert!(
                writer::snapshot(&s, StoreKind::Main, |tx| context::owed(tx, &current))
                    .unwrap()
                    .is_some()
            );
            Ok(())
        })
        .unwrap();
        w.close().unwrap();
    }
}
