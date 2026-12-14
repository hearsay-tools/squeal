//! Same admission seam under a private lifetime or a service pin.
use super::*;
use crate::{receipts::Private, socket::native::Prior};
use squeal_hooks::{Answer, Reply as HookReply};

#[test]
fn private_collects_only_the_exact_paired_generation() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let (_tmp, scratch, settings, g) = private::offline();
    let mut owner = Private::<hooks::Continuation>::open(&scratch, &settings.root, end()).unwrap();
    let hook = prepare("main", Some(g.clone()));
    let (pin, report) = owner
        .with_call(&settings, &hook, None, |ctx| {
            let reply = ctx.admit_native(&hook, &Prior::Paired)?;
            let HookReply::Answer {
                report: Some(report),
                generation: Some(actual),
                answer: Answer::Context(_),
            } = reply
            else {
                panic!("expected a held registration")
            };
            assert!(actual == g);
            Ok((ctx.pins.as_ref().unwrap().1.clone(), report))
        })
        .unwrap();
    // Dropping a suspended operation is not a successful vote.
    drop(owner.suspend(pin, report).unwrap());
    writer::snapshot(&scratch, StoreKind::Main, |tx| {
        let wt = squeal_store::layout::worktree_id_of_real_path(settings.root.to_str().unwrap());
        let c = crate::consumers::Key::new(&wt, "s", "main")?
            .resolve(tx)?
            .unwrap();
        assert!(crate::context::owed(tx, &c)?.is_some());
        Ok(())
    })
    .unwrap();
}

#[test]
fn a_kept_primer_cannot_escape_an_inflight_writer_even_without_a_lease() {
    let f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    let g = open(s, &f.settings);
    let mut hook = prepare("main", Some(g));
    let Action::Prepare(mut p) = hook.action else {
        unreachable!()
    };
    p.event = Event::Start {
        source: Some("compact".into()),
    };
    hook.action = Action::PrepareKept(p);
    s.event(&f.settings.root, &id, &hook, end(), |ctx, hook| {
        let pin = ctx.pins.as_ref().unwrap().1.clone();
        let in_flight = ctx.book.writing(&pin, None, true, end()).unwrap();
        assert_eq!(
            ctx.admit_native(hook, &Prior::Paired).err(),
            Some(Refusal::Busy)
        );
        in_flight.finish(false).unwrap();
        Ok(HookReply::Miss)
    })
    .unwrap();
    s.event(&f.settings.root, &id, &hook, end(), |ctx, hook| {
        let answer = ctx.admit_native(hook, &Prior::Paired)?;
        assert!(matches!(
            answer,
            HookReply::Answer {
                report: None,
                answer: Answer::Context(_),
                ..
            }
        ));
        Ok(answer)
    })
    .unwrap();
}
