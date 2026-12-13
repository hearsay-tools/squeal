use super::*;
use squeal_daemon::consumers::Opened;
use squeal_daemon::lifecycle::{Owner, Registered};

fn sides() -> Sides {
    Sides {
        code: Some(Complexity {
            threshold: 20,
            max_file_bytes: 524288,
        }),
        lint: true,
        not_measured: vec![],
    }
}

const COMMAND: &str = "'my 🐷'";

#[test]
fn first_empty_sides_predict_the_committed_probe_without_setting_awaited() {
    let (_tmp, s, _guard, w, e) = fixture();
    fs::write(
        e.root().join("squeal.config.json"),
        r#"{"lint":{"enabled":true,"blocking":true},"complexity":{"blocking":true}}"#,
    )
    .unwrap();
    let root = e.root().to_str().unwrap().to_owned();
    let key = write(&w, move |tx| {
        let id = ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
        Key::new(&id, "s", "main")
    });
    let owner = Owner::new(&s, &w, |_, _| Ok(()));
    let ext = external(&s, &e);
    let policy = Policy::read(&e, &ext, &sides()).unwrap();
    owner
        .exclusive(deadline(), || {
            let plan = owner.plan_stop_sides(&key, 50, sides(), deadline())?;
            let evidence = std::sync::Arc::new(plan.decision_evidence(&s, COMMAND)?);
            writer::snapshot(&s, StoreKind::Code, |tx| {
                assert_eq!(
                    tx.query_row("SELECT count(*) FROM meta", [], |r| r.get::<_, i64>(0))?,
                    0
                );
                Ok(())
            })
            .unwrap();
            let check_ext = external(&s, &e);
            let check_policy = Policy::read(&e, &check_ext, &sides()).unwrap();
            let result = plan.register(COMMAND, move |tx, _| {
                let consumer =
                    consumers::open_at_stop(tx, &key, &consumers::Facts::new(50, Harness::Codex))?
                        .unwrap();
                let mut facts = history(tx, &consumer, &check_ext, &check_policy)?;
                facts.attach_sides(&evidence)?;
                assert!(!facts.fast.newly_over);
                Ok(Registered {
                    opened: Opened {
                        consumer,
                        kept: false,
                        removed: vec![],
                    },
                    data: Some(evidence.clone()),
                })
            })?;
            let evidence = result.data.unwrap();
            let mut facts = writer::snapshot(&s, StoreKind::Main, |tx| {
                history(tx, &result.opened.consumer, &ext, &policy)
            })
            .unwrap();
            facts.attach_sides(&evidence).unwrap();
            assert!(facts.recheck_sides(&s, 50, COMMAND).unwrap());
            Ok(())
        })
        .unwrap();
    w.close().unwrap();
}
