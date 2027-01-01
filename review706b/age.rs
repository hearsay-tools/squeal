#[test]
fn review706b_abandoned_beside_active() {
    let mut c=Case::new();
    snapshot(&c.scratch,&c.b);
    snapshot(&c.scratch,&c.a);
    commit(&c, Effect::no_result);
    // Equivalent to regular use by A but no further use by B: age the timestamp
    // and let A refresh it before the writer's next age pass.
    let refresh = |c:&Case| writer::snapshot(&c.scratch,Main,|tx| {
        let e=writer::epoch(tx).unwrap();
        e.images.older();
        e.images.used(c.a.key());
        Ok(())
    }).unwrap();
    for _ in 0..3 {
        refresh(&c);
        c.action(end());
        println!("VANISHED A ended, B silent, warm={}",warm(&c));
    }
    writer::snapshot(&c.scratch,Main,|tx|{writer::epoch(tx).unwrap().images.older();Ok(())}).unwrap();
    commit(&c, Effect::no_result);
    println!("VANISHED idle, warm={}",warm(&c));
    assert!(!warm(&c));
}
