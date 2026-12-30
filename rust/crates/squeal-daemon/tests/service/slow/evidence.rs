use super::*;
use crate::{
    context,
    hook_read::Owner,
    hook_read::{Mode, News, Plan, Request},
};

// A slow silence is not a transition acknowledgement. Observe and accept the
// exact recovery via the next ordinary delivery read, not a second slow plan.
pub(super) fn recovery(c: &Case) {
    for first in [true, false, false] {
        let mut report = None;
        c.event(|ctx| {
            let (consumer, pin) = ctx.pins.as_ref().unwrap();
            let lease = ctx.book.reserve(pin, end()).unwrap();
            let owner =
                Owner::bind(ctx.scratch, ctx.engine().unwrap(), ctx.settings, &c.id).unwrap();
            let req = Request {
                writing: None,
                pin: consumer,
                turn: pin.turn(),
                harness: c.harness,
                process: None,
                at: hooks::now().unwrap(),
                end: end(),
                command: &"sq".into(),
                endpoint: true,
            };
            let plan = Plan::News(News {
                event: context::Event::Stop,
                edited: false,
                at_revision: None,
                handed: None,
            });
            let (delta, guard) = req
                .observe_with(
                    ctx.scratch,
                    Mode::Fresh(&owner),
                    || ctx.presence().map(|p| (p, ())),
                    plan,
                    |s, ()| {
                        s.recheck()?;
                        Ok((s.delta.unwrap(), s.guard))
                    },
                )
                .unwrap()
                .unwrap();
            let prepared = delta.prepared;
            assert_eq!(prepared.vote, first);
            if first {
                let text = prepared.text.unwrap();
                let text = text.as_str().unwrap();
                assert!(
                    text.contains("FAIL -> PASS") && text.contains("owed"),
                    "{text}"
                );
                report = Some(ctx.book.offer(lease, prepared.bundle).unwrap());
            } else {
                assert!(prepared.text.is_none());
                let settled = ctx
                    .book
                    .silent(
                        lease,
                        prepared.bundle,
                        hooks::now().unwrap(),
                        end(),
                        move |tx| guard.revalidate(tx),
                    )
                    .unwrap();
                ctx.advance(settled.pin).unwrap();
            }
        });
        if let Some(report) = report {
            c.vote(report, true);
        }
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn clean_registered_head_skips_open_checks_without_claiming_a_run() {
    let f = fixture(0, RED);
    let root = &f.settings.root;
    repo::git(root, &["add", "squeal.config.json", "x.test.mjs"]);
    repo::git(
        root,
        &[
            "-c",
            "user.email=t@example.org",
            "-c",
            "user.name=T",
            "commit",
            "-qm",
            "suite",
        ],
    );
    let mut c = Case::new(f, Harness::ClaudeCode);
    c.event(|ctx| {
        assert!(!ctx.engine().unwrap().evidence(end()).unwrap().files[0].current);
    });
    c.g = open(&c.f.service, &c.f.settings);
    c.handoff(hooks::now().unwrap());
    c.event(|ctx| {
        let proof = ctx.engine().unwrap().evidence(end()).unwrap();
        let edits = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
            crate::stop_facts::edit_proof(tx, &ctx.key)
        })
        .unwrap();
        let view = squeal_hooks::stop::View {
            revision: proof.revision as u64,
            edits: edits.edits(None),
            ..Default::default()
        };
        assert!(view.needs_tree());
    });
    silent(c.start());
    let (turn, recorded, _) = c.state();
    assert!(recorded && turn.idle.is_some());
    assert_eq!(turn.holds, 0);
    fs::write(c.f.settings.root.join("new-file"), "untracked").unwrap();
    assert!(matches!(
        another_stop(&c),
        Reply::Answer {
            answer: Answer::Block(_),
            ..
        }
    ));
    c.event(|ctx| {
        assert!(!ctx.engine().unwrap().evidence(end()).unwrap().files[0].current);
        assert_eq!(ctx.engine().unwrap().last().unwrap().notifications, 0);
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn fresh_does_not_override_a_pinned_presence_refusal() {
    let c = live(Harness::Codex, 0, RED);
    c.event(|ctx| {
        let (consumer, pin) = ctx.pins.as_ref().unwrap();
        let owner = Owner::bind(ctx.scratch, ctx.engine().unwrap(), ctx.settings, &c.id).unwrap();
        let req = Request {
            writing: None,
            pin: consumer,
            turn: pin.turn(),
            harness: c.harness,
            process: None,
            at: hooks::now().unwrap(),
            end: end(),
            command: &"sq".into(),
            endpoint: true,
        };
        for refusal in [Refusal::Busy, Refusal::Unavailable, Refusal::Conflict] {
            let result = req.observe_with(
                ctx.scratch,
                Mode::Fresh(&owner),
                || Err(refusal),
                Plan::Facts,
                |_, ()| -> std::io::Result<()> { panic!("decided without presence") },
            );
            assert_eq!(result.unwrap(), Err(refusal));
        }
    });
}
