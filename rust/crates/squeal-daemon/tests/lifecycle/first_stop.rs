use super::*;

#[test]
fn a_committed_prefix_is_not_a_restorable_consumer() {
    with_owner(|owner, writers, scratch, k| {
        let plan = owner.plan_stop_sides(&k, 77, policy(), deadline()).unwrap();
        counted(writers, &k);
        let raced = k.clone();
        assert!(matches!(
            plan.register("sq", move |tx, _| register(tx, &raced)),
            Err(Refusal::Conflict)
        ));
        assert_eq!(scalar(scratch, Main, "SELECT count(*) FROM consumers"), 1);
        writer::snapshot(scratch, Main, |tx| {
            assert!(k.resolve(tx).is_err());
            assert!(k.absence(tx)?.is_none());
            Ok(())
        })
        .unwrap();
    });
}
