// Reviewer-only append to src/results/inventory/tests/first.rs.
fn review1133_cpu_ns() -> i128 {
    let t = rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime);
    t.tv_sec as i128 * 1_000_000_000 + t.tv_nsec as i128
}

#[test]
fn review1133_one_adoption_of_2600_files_and_the_hour_guard() {
    let mut db=database();
    let tx=db.transaction().unwrap();
    let files: Vec<_>=(0..2600).map(|i|(TestFileRef::new("app",format!("test/{i:04}.js")),format!("key-{i:04}"))).collect();
    let mut captured=late(&files[0].0.path).with_run("review1133-scale");
    let template=captured.changes[0].clone();
    captured.changes=files.iter().map(|(f,k)| {
        let mut c=template.clone();c.file=f.clone();c.key=Some(k.clone());c
    }).collect();
    captured.selection=to_string(&Value::Array(captured.changes.iter().map(|c| crate::results::stored::recorded(&c.file,std::iter::once((c.key.as_deref().unwrap(),c.states.as_slice())))).collect()));
    for (f,key) in &files {
        tx.execute("INSERT INTO test_file_keys VALUES (?,'app',?,?,3,NULL)",params![ROOT,f.path,key]).unwrap();
    }
    apply(&tx,&captured).unwrap();
    tx.commit().unwrap();
    assert_eq!(db.query_row("SELECT count(*) FROM results",[],|r|r.get::<_,i64>(0)).unwrap(),5200);
    let mut counts=vec![];
    for (peer,at) in [("review-peer-1",3_600_100i64),("review-peer-2",3_600_101),("review-peer-3",7_200_101)] {
        let tx=db.transaction().unwrap();
        let start=std::time::Instant::now();
        let cpu=review1133_cpu_ns();
        let found=dormant::lookup(&tx,peer,&files).unwrap();
        let lookup_ns=start.elapsed().as_nanos();
        let lookup_cpu=review1133_cpu_ns()-cpu;
        assert_eq!(found.len(),2600);
        for (f,key) in &files {
            tx.execute("INSERT INTO test_file_keys VALUES (?,'app',?,?,3,NULL)",params![peer,f.path,key]).unwrap();
        }
        let start=std::time::Instant::now();
        let cpu=review1133_cpu_ns();
        let before=tx.total_changes();
        let adopted=dormant::adopt(&tx,peer,&found,4,at).unwrap();
        let writes=tx.total_changes()-before;
        let adoption_ns=start.elapsed().as_nanos();
        let adoption_cpu=review1133_cpu_ns()-cpu;
        assert!(adopted.0.is_empty());
        let used:(i64,i64,i64)=tx.query_row("SELECT min(last_used_at),max(last_used_at),max(recorded_at) FROM results",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
        let expected=if peer=="review-peer-2" {3_600_100} else {at};
        assert_eq!(used,(expected,expected,50));
        let n:i64=tx.query_row("SELECT count(*) FROM known_states WHERE worktree_id=? AND validity='current'",[peer],|r|r.get(0)).unwrap();
        assert_eq!(n,5200);
        // Their current keys remain materialized; a later cap/age protects the same keys.
        assert_eq!(tx.query_row("SELECT count(DISTINCT r.key) FROM results r JOIN test_file_keys k ON k.key=r.key WHERE k.worktree_id=?",[peer],|r|r.get::<_,i64>(0)).unwrap(),2600);
        tx.commit().unwrap();
        counts.push(writes);
        println!("{{\"review1133\":\"adoption\",\"peer\":\"{peer}\",\"files\":2600,\"result_rows\":5200,\"writes\":{writes},\"lookup_wall_ns\":{lookup_ns},\"lookup_cpu_ns\":{lookup_cpu},\"adopt_wall_ns\":{adoption_ns},\"adopt_cpu_ns\":{adoption_cpu}}}");
    }
    // Only the two out-of-hour adoption batches warm result rows.
    // Other per-peer state/witness writes are identical in all three batches.
    assert_eq!(counts[0],counts[1]+5200);
    assert_eq!(counts[2],counts[1]+5200);
}

#[test]
fn review1133_adoption_does_not_touch_a_new_producer_at_the_key() {
    let mut db=database();
    let tx=db.transaction().unwrap();
    let file=TestFileRef::new("app","idle.js");
    tx.execute("INSERT INTO test_file_keys VALUES (?,'app','idle.js',?,3,NULL)",[ROOT,K]).unwrap();
    apply(&tx,&late("idle.js")).unwrap();
    let found=dormant::lookup(&tx,PEER,&[(file,K.into())]).unwrap();
    assert_eq!(found.len(),1);
    tx.execute("INSERT INTO test_file_keys VALUES (?,'app','idle.js',?,3,NULL)",[PEER,K]).unwrap();
    tx.execute("UPDATE results SET run_id='new-producer' WHERE key=?",[K]).unwrap();
    assert!(dormant::adopt(&tx,PEER,&found,4,3_600_100).unwrap().0.is_empty());
    assert_eq!(tx.query_row("SELECT min(last_used_at) FROM results",[],|r|r.get::<_,i64>(0)).unwrap(),50);
}
