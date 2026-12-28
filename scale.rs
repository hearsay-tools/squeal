#[test]
fn cost_46k() {
    let tmp=tempfile::tempdir().unwrap();
    let mut db=Connection::open(tmp.path().join("cost.sqlite")).unwrap();
    let sql = include_str!("../../../../../../../test/contracts/store/schema.sql");
    db.execute_batch("PRAGMA journal_mode=WAL;PRAGMA synchronous=NORMAL;").unwrap();
    db.execute_batch(sql.split("-- database: code.sqlite").next().unwrap()).unwrap();
    let tx=db.transaction().unwrap();
    for n in 0..2000 {
        let mut b=late("idle.js").with_run(&format!("0123456789abcdef0123456789abcdef-{}",n+1));
        let c=&mut b.changes[0];c.file=TestFileRef::new("app",format!("{n}.js")); c.remote=Some("fake".into());
        c.states.extend((0..21).map(|k|state(Check::Test(format!("test number {k}").into()))));
        b.selection=to_string(&Value::Array(vec![stored::recorded(&c.file,[(K,c.states.as_slice())].into_iter())]));
        tx.execute("INSERT INTO test_file_keys VALUES ('root','app',?,?,3,NULL)", [c.file.path.as_str(), K]).unwrap();
        apply(&tx,&b).unwrap();
    }
    tx.commit().unwrap();
    assert_eq!(db.query_row("SELECT count(*) FROM results",[],|r|r.get::<_,usize>(0)).unwrap(),46000);
    for n in 0..2 {
      let now=std::time::Instant::now();let tx=db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).unwrap();upgrade(&tx,false).unwrap();tx.commit().unwrap();
      println!("cost_ms {n} {}", now.elapsed().as_secs_f64()*1000.);
    }
    assert_eq!(db.query_row("SELECT count(*) FROM results",[],|r|r.get::<_,usize>(0)).unwrap(),0);
}
