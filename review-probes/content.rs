#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn review_content_rollback() {
    use std::time::{SystemTime,UNIX_EPOCH};
    let mut t = Tree::new("review-content", "", &["src/sub/input"]);
    let file=t.root().join("src/sub/input");
    let now=||SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
    let mut matched=0;
    for attempt in 0..12 {
        // one write: mtime == ctime
        let f=fs::OpenOptions::new().write(true).open(&file).unwrap();
        std::os::unix::fs::FileExt::write_at(&f,b"x",0).unwrap(); drop(f);
        std::thread::sleep(Duration::from_millis(2200));
        let mut look=|t:&mut Tree,hint:bool| {
            let batch=Batch{paths: if hint {vec!["src/sub/input".into()]} else {vec![]},reconcile:true,lost:None};
            let pass=t.listing.stage(&mut t.ledger,&mut t.watch,&batch,1,now()).unwrap();
            t.listing.accept(&mut t.ledger,pass).unwrap();
            let id=t.ledger.paths().lookup(b"src/sub/input").unwrap();
            format!("{:?}",t.ledger.hash(id))
        };
        look(&mut t,false); let before=look(&mut t,false);
        let out=Command::new("sudo").args(["python3",concat!(env!("CARGO_MANIFEST_DIR"),"/../../../review-probes/content.py")]).arg(&file).arg("z").output().unwrap();
        assert!(out.status.success(),"{out:?}");
        let raw=String::from_utf8_lossy(&out.stdout).to_string();
        let plain=look(&mut t,false); let hinted=look(&mut t,true);
        eprintln!("CONTENT attempt={attempt} {} before={before} reconcile={plain} hinted={hinted} hidden={} hidden_with_hint={}",raw.trim(),plain==before,hinted==before);
        if raw.starts_with("MATCH") { matched+=1; }
        else { assert_ne!(plain,before,"a different stamp must be read"); }
    }
    eprintln!("CONTENT FINAL matched={matched}");
}
