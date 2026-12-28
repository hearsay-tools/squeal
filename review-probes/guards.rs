#[cfg(target_os = "linux")]
fn review_guard_setup(name: &str) -> (Tree, super::super::views::Read, rustix::fs::Stat, i64) {
    let t = Tree::new(name, "*.ignored\n", &["src/sub/input"]);
    let r = Root::open(&t.root()).unwrap();
    let (read, _) = crate::listing::views::look(&r, "src/sub").unwrap();
    let s = rustix::fs::statat(&r.fd, "src/sub", rustix::fs::AtFlags::empty()).unwrap();
    let ms = (s.st_mtime*1000+s.st_mtime_nsec as i64/1_000_000).max(s.st_ctime*1000+s.st_ctime_nsec as i64/1_000_000);
    (t,read,s,ms)
}
#[cfg(target_os = "linux")]
#[test]
fn review_guard_recent_stamp() {
    let (_t, read, s, ms)=review_guard_setup("review-recent");
    assert!(!read.holds(&s,ms+2040), "unsettled 40ms stamp was reused");
}
#[cfg(target_os = "linux")]
#[test]
fn review_guard_two_second_margin() {
    let (_t, read, s, ms)=review_guard_setup("review-margin");
    assert!(!read.holds(&s,ms+1500), "1.5 second stamp was reused");
}
#[cfg(target_os = "linux")]
#[test]
fn review_guard_ctime() {
    let (_t, read, mut s, ms)=review_guard_setup("review-ctime");
    assert!(read.holds(&s,ms+10_000));
    s.st_ctime+=1;
    assert!(!read.holds(&s,ms+10_000), "changed ctime was ignored");
}
#[cfg(target_os = "linux")]
#[test]
fn review_guard_untrusted_fs() {
    assert!(!Root::open(Path::new("/proc")).unwrap().trusts_times(), "unknown filesystem was trusted");
}
#[cfg(target_os = "linux")]
#[test]
fn review_guard_verify_after_view() {
    let mut t = Tree::new("review-verify", "*.ignored\n", &["src/sub/input"]);
    t.listing.name(&mut t.ledger,"src/sub/").unwrap();
    let (_,_,_,ms)=review_guard_setup("review-verify-time");
    let at=ms+10_000;
    let batch=Batch{paths:vec![],reconcile:true,lost:None};
    for _ in 0..2 {
        let pass=t.listing.stage(&mut t.ledger,&mut t.watch,&batch,1,at).unwrap();
        t.listing.accept(&mut t.ledger,pass).unwrap();
    }
    crate::listing::views::VERIFY_MUTATE.set(true);
    let pass=t.listing.stage(&mut t.ledger,&mut t.watch,&batch,2,at);
    crate::listing::views::VERIFY_MUTATE.set(false);
    assert!(pass.is_err(), "late directory change escaped verify");
}
