//! 032-1176: optional writer intent and progress caches cannot hold quiet hooks.
use super::*;

fn cursor(f: &Fixture, t: &Tree) {
    let id = squeal_store::layout::worktree_id_of_real_path(t.root.to_str().unwrap());
    let slot = format!("{}\nmain", t.session);
    let path = format!("$.{}", squeal_json::to_string(&slot.into()));
    let job = Job::new(id.clone(), Priority::Edit, move |tx| {
        // As after the queued message, while its run has not yet been consumed.
        tx.execute(
            "UPDATE meta SET value=json_set(value,?,json(?)) WHERE key=?",
            (
                &path,
                r#"{"since":0,"said":true,"write":[0,null]}"#,
                format!("edits:{id}"),
            ),
        )?;
        tx.execute(
            "DELETE FROM meta WHERE key=?",
            [format!("edit-progress:{id}")],
        )?;
        Ok(())
    });
    let done = f.service.writers[0].submit(job).unwrap();
    assert!(matches!(
        done.wait_until(end()),
        writer::Completion::Committed(())
    ));
}

#[test]
#[ignore = "requires paired Node executables"]
fn bookkeeping_hook_times_with_free_and_held_store() {
    for kind in ["Before", "PostToolUse", "PostToolBatch"] {
        let (f, mut t) = begun();
        let h = if kind == "PostToolUse" {
            let source = Some("startup".into());
            let opened = disposition_in(
                &f,
                Harness::Codex,
                ("codex", "main"),
                Origin::Start {
                    source: source.clone(),
                },
            )
            .unwrap();
            let LifecycleReply::Opened(g) = opened else {
                panic!("expected registration")
            };
            t.session = "codex".into();
            let mut hook = event(Harness::Codex, "main", Some(g), Event::Start { source });
            hook.session = t.session.as_str().into();
            let Reply::Answer {
                report: Some(report),
                ..
            } = t.hook(&f, &hook).unwrap()
            else {
                panic!("expected primer")
            };
            t.accept(&f, &hook, report);
            Harness::Codex
        } else {
            Harness::ClaudeCode
        };
        t.edit(&f, B, "bookkeeping", "pass");
        for held in [false, true] {
            cursor(&f, &t);
            let lock = held.then(|| Held::new(&f));
            let mut valid = true;
            for sample in 1..=20 {
                let next = match kind {
                    "Before" => Event::Before {
                        tool: "Edit".into(),
                        command: None,
                        cwd: t.root.to_str().unwrap().into(),
                        stays: false,
                    },
                    "PostToolUse" => Event::PostToolUse,
                    _ => Event::PostToolBatch { edited: false },
                };
                let mut hook = event(h, "main", None, next);
                hook.session = t.session.as_str().into();
                let began = Instant::now();
                let reply = t.hook(&f, &hook);
                let us = began.elapsed().as_micros();
                let result = match &reply {
                    Ok(reply) => squeal_json::to_string(&reply.encode().unwrap()),
                    Err(err) => format!("REFUSAL:{err:?}"),
                };
                eprintln!("HOOK_COST\t{kind}\t{held}\t{sample}\t{us}\t{result}");
                valid &= us < 500_000
                    && matches!(
                        reply,
                        Ok(Reply::Answer {
                            report: None,
                            answer: Answer::Silent,
                            ..
                        })
                    );
            }
            if let Some(lock) = lock {
                lock.release(&f, &t);
            }
            assert!(
                valid,
                "quiet {kind}, store held={held}, must not wait on bookkeeping"
            );
        }
    }
}
