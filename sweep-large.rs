//! 032-1150, Linux only. One clone, 90 worktrees' walks for 2,600 files.
use super::*;
fn meter() -> (u64, f64) {
    let counters = std::fs::read_to_string("/proc/thread-self/io").unwrap();
    let bytes = counters.lines().find_map(|s|s.strip_prefix("rchar: ")).unwrap().parse().unwrap();
    let cpu = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    (bytes, cpu.tv_sec as f64 + cpu.tv_nsec as f64*1e-9)
}
#[test]
fn large_sweep() {
    let mut store = Store::new();
    let mut a = listing("a",2600);
    let bytes = vec![0;860];
    let hash = squeal_keys::digest::sha256_hex(&[&bytes]);
    a.files.get_mut(&file(7)).unwrap().walk = Some(Arc::new(Packed{bytes,hash}));
    store.publish(&a);
    let tx = store.db.transaction().unwrap();
    // Pseudorandom keys keep the secondary B-tree reads scattered.
    let mut key = tx.prepare("INSERT INTO test_file_keys VALUES(?1,'app',?2,?3,1,NULL)").unwrap();
    let mut walk = tx.prepare("INSERT INTO test_file_imports VALUES('app',?1,?2,'env',zeroblob(860),1)").unwrap();
    for t in 1..90 {
        let tree = format!("{t:016x}");
        for f in 0..2600 {
            let path = format!("t{f}");
            let k = squeal_keys::digest::sha256_hex(&[tree.as_bytes(),path.as_bytes()]);
            key.execute([&tree,&path,&k]).unwrap();
            walk.execute([&path,&k]).unwrap();
        }
    }
    drop((key,walk)); tx.commit().unwrap();
    store.db.execute_batch("PRAGMA synchronous=NORMAL; PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
    println!("SEED db_pages={} cache={} walks={}",store.count("PRAGMA page_count"),store.count("PRAGMA cache_size"),store.count(WALKS));
    let mut total=(0,0.,0,0.);
    for step in 0..=10 {
        // Step 0 is a forced ten-minute pass. Measure separately.
        if step == 0 { mirror::age(); }
        let tx = store.db.transaction().unwrap();
        let before=meter();
        let n=tx.execute("UPDATE test_file_keys SET key=NULL WHERE worktree_id='a' AND cast(substr(path,2) as integer)<2330",[]).unwrap();
        assert_eq!(n,2330);
        rekey(&mut a,7,&format!("step-{step}"));
        a.replace_tracked(&tx).unwrap();
        LOOKED.take();
        let started=meter();
        a.sweep_all(&tx).unwrap();
        let after=meter();
        let (whole,loose)=LOOKED.take();
        tx.commit().unwrap();
        let end=meter();
        println!("EDIT {step} whole_rows={whole} loose={loose} sweep_bytes={} sweep_CPU_s={:.5} total_bytes={} total_CPU_s={:.5}", after.0-started.0,after.1-started.1,end.0-before.0,end.1-before.1);
        if step>0 {
            total.0+=after.0-started.0; total.1+=after.1-started.1; total.2+=end.0-before.0; total.3+=end.1-before.1;
        }
    }
    println!("MEAN sweep_bytes={} sweep_CPU_s={:.5} total_bytes={} total_CPU_s={:.5}",total.0/10,total.1/10.,total.2/10,total.3/10.);

    if std::env::var_os("RUN_200").is_some() {
        let mut passes=0;
        for step in 0..200 {
            if step%10==9 { forget(); }
            let tx = store.db.transaction().unwrap();
            tx.execute("UPDATE test_file_keys SET key=NULL WHERE worktree_id='a' AND cast(substr(path,2) as integer)<2330",[]).unwrap();
            rekey(&mut a,7,&format!("edit-{step}"));
            LOOKED.take();
            a.replace(&tx).unwrap();
            passes+=usize::from(LOOKED.take().0>0);
            tx.commit().unwrap();
        }
        let size=store.count("SELECT coalesce(sum(length(imports)),0) FROM test_file_imports i WHERE NOT EXISTS (SELECT 1 FROM test_file_keys k WHERE k.key=i.key AND k.project=i.project AND k.path=i.path)");
        println!("RETAINED passes={passes} extra={} bytes={size}",store.count(WALKS)-234000);
        mirror::age();
        store.publish(&a);
        println!("CLEANED extra={}",store.count(WALKS)-234000);
    }
}
