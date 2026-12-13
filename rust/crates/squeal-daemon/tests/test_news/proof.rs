use super::*;

#[test]
fn no_partial_or_torn_proofs_even_at_same_revision() {
    let (_tmp, scratch, _guard) = fixture();
    let w = Writers::open(&scratch).unwrap();
    let (a, _) = start(&w, &scratch);
    let first = history(&scratch).unwrap();
    let current = publish(&w, &scratch, "current", Some("F"));
    write(&w, move |tx| {
        let read = live(tx, &a, &current)?;
        let guard = read.guard();
        assert!(guard.revalidate(tx)?);
        assert!(live(tx, &a, &first).is_err());
        assert!(
            test_news::read(
                tx,
                &a,
                40,
                Some(Proof {
                    growth: 0,
                    worktree: "root",
                    revision: 1,
                    files: &[]
                })
            )
            .is_err()
        );
        let mut partial = current.clone();
        partial.states.pop();
        assert!(live(tx, &a, &partial).is_err());
        let mut torn = current.clone();
        torn.states[0].outcome = outcomes::Outcome::Pass;
        assert!(live(tx, &a, &torn).is_err());
        let mut peer = current.clone();
        peer.run.worktree = "peer".into();
        assert!(live(tx, &a, &peer).is_err());
        tx.execute("UPDATE test_file_keys SET pending='queued'", [])?;
        assert!(live(tx, &a, &current).is_err());
        let roots = news::TempRoots::new(&["/tmp"]);
        let pending = test_news::read(tx, &a, 40, None)?;
        assert!(
            pending
                .snapshot(&roots)
                .states
                .iter()
                .all(|s| s.validity == Validity::Pending)
        );
        tx.execute("UPDATE test_file_keys SET pending=NULL,key=NULL", [])?;
        assert!(!guard.revalidate(tx)?);
        assert!(live(tx, &a, &current).is_err());
        let stale = test_news::read(tx, &a, 40, None)?;
        assert!(
            stale
                .snapshot(&roots)
                .states
                .iter()
                .all(|s| s.validity == Validity::Stale)
        );
        tx.execute("UPDATE test_file_keys SET key='K'", [])?;
        // Even a withdraw-restore cycle changed the durable marker.
        assert!(!guard.revalidate(tx)?);
        assert!(live(tx, &a, &current).is_ok());
        let before_growth = live(tx, &a, &current)?;
        tx.execute("INSERT INTO meta VALUES('dev.inventory.growth','1')", [])?;
        assert!(!before_growth.guard().revalidate(tx)?);
        assert!(live(tx, &a, &current).is_err());
        tx.execute("DELETE FROM known_states WHERE outcome='fail'", [])?;
        assert!(live(tx, &a, &current).is_err());
        assert!(test_news::read(tx, &a, 40, None).is_err());
        Ok(())
    });
    w.close().unwrap();
}

#[test]
fn accepted_failure_leaves_recovery_and_retry_only_at_the_producing_run() {
    let (_tmp, scratch, _guard) = fixture();
    let w = Writers::open(&scratch).unwrap();
    let (a, b) = start(&w, &scratch);
    let failed = publish(&w, &scratch, "failed", Some("F"));
    let held = snapshot(&scratch, StoreKind::Main, |tx| {
        let read = live(tx, &a, &failed)?;
        let roots = news::TempRoots::new(&["/tmp"]);
        let patch = news::plan(&read.snapshot(&roots), None).patch;
        read.prepare(patch)
    })
    .unwrap();
    let current = publish(&w, &scratch, "recovery", None);
    accept(&w, held);
    write(&w, move |tx| {
        tx.execute_batch(r#"INSERT INTO meta VALUES('flaky-checks','{"test\u0000app\u0000x\u0000case":{"key":"K","from":"fail","to":"pass","fromWorktreeId":"root","toWorktreeId":"root","at":11,"noEarlierPass":true}}');
        INSERT INTO meta VALUES('retries','[{"id":"n","key":"K","session":"a","testFile":{"project":"app","path":"x"},"reason":"load","askedAt":10,"askedIn":"root","claim":null,"end":{"outcome":"passed","runId":"recovery"}}]');"#)?;
        let roots = news::TempRoots::new(&["/tmp"]);
        let read = live(tx, &a, &current)?;
        let p = news::plan(&read.snapshot(&roots), None);
        assert_eq!(p.entries.len(), 1);
        let e = &p.entries[0];
        assert_eq!(e.kind, FailToPass);
        assert!(
            e.facts
                .flaky
                .is_some_and(|f| f.recovered && f.no_earlier_pass)
        );
        assert_eq!(e.facts.retry, Some(news::RetryReason::Load));
        let patch = p.patch;
        let h = read.prepare(patch)?;
        let peer = live(tx, &b, &current)?;
        assert!(news::plan(&peer.snapshot(&roots), None).entries.is_empty());
        tx.execute("UPDATE results SET worktree_id='peer' WHERE key='K'", [])?;
        assert!(!h.guard.revalidate(tx)?);
        let read = live(tx, &a, &current)?;
        let p = news::plan(&read.snapshot(&roots), None);
        assert_eq!(p.entries[0].facts.retry, None);
        assert!(h.view.commit(tx, &h.updates, &[])?);
        assert!(
            news::plan(&live(tx, &a, &current)?.snapshot(&roots), None)
                .entries
                .is_empty()
        );
        Ok(())
    });
    w.close().unwrap();
}
