use super::*;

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
            let clear = owed().unwrap().clear;
            assert!(run(&hook)? == LifecycleReply::Kept(g.clone()));
            assert!(matches!(run(&in_turn), Err(Refusal::Conflict)));
            assert!(owed().is_some());
            let paid = pin.clone();
            write(&w, StoreKind::Main, move |tx| {
                assert!(consumers::apply(tx, std::slice::from_ref(&clear))?);
                context::forget(tx, &paid)?;
                lifecycle::forget_lines(tx, &paid)
            });
            assert!(run(&hook)? == LifecycleReply::Kept(g));
            assert!(matches!(run(&in_turn), Err(Refusal::Conflict)));
            assert!(owed().is_none());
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
