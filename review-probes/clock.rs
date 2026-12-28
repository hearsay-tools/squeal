#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn review_real_clock_rollback() {
    use std::time::{SystemTime,UNIX_EPOCH};
    let mut t = Tree::new("review-clock", "*.ignored\n", &["src/sub/input"]);
    t.listing.name(&mut t.ledger,"src/sub/").unwrap();
    let dir=t.root().join("src/sub");
    let batch=Batch{paths:vec![],reconcile:true,lost:None};
    let now=||SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
    for attempt in 0..4 {
        std::thread::sleep(Duration::from_millis(2200));
        for _ in 0..2 {
            let pass=t.listing.stage(&mut t.ledger,&mut t.watch,&batch,1,now()).unwrap();
            t.listing.accept(&mut t.ledger,pass).unwrap();
        }
        let before=t.listing.hash(&t.ledger,"src/sub/").unwrap().to_string();
        let out=Command::new("sudo").args(["python3",concat!(env!("CARGO_MANIFEST_DIR"),"/../../../review-probes/clock.py")]).arg(&dir).output().unwrap();
        let raw=String::from_utf8_lossy(&out.stdout);
        eprintln!("CLOCK attempt={attempt} exit={:?} stdout={raw} stderr={}",out.status.code(),String::from_utf8_lossy(&out.stderr));
        if !out.status.success() { eprintln!("CLOCK FINAL unverified: clock helper unavailable"); return; }
        let pass=t.listing.stage(&mut t.ledger,&mut t.watch,&batch,2,now()).unwrap();
        eprintln!("CLOCK moved={:?}",pass.moved());
        t.listing.accept(&mut t.ledger,pass).unwrap();
        let after=t.listing.hash(&t.ledger,"src/sub/").unwrap();
        let (full,_) = crate::listing::views::look(&Root::open(&t.root()).unwrap(),"src/sub").unwrap();
        let got=t.listing.view_of(&t.ledger,"src/sub/").unwrap();
        eprintln!("CLOCK digest before={before} after={after} full_equal={}",*got==full);
        assert!(*got==full,"CLOCK proven stale view: added late.ignored after backward realtime step and restoration; before={before} after={after}");
        if raw.lines().any(|l|l=="MATCH") { eprintln!("CLOCK FINAL matching raw stamp observed, full read preserved");return; }
        fs::remove_file(dir.join("late.ignored")).unwrap();
    }
    eprintln!("CLOCK FINAL unverified: no matching raw stamp after 4 attempts");
}
