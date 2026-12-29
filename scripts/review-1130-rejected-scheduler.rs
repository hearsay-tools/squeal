use squeal_scheduler::*;
#[test]
fn review_rejected_is_scoped_to_the_current_key_and_run() {
    let id=FileId{project:0,path:0};let mut s=Scheduler::new(Policy::new(2,10,None));
    s.enqueue(0,Work::new(id,"key-1".into(),1,Lane(0)),Origin::Backlog);
    s.rejected(id,"key-old","run-old".into());assert_eq!(s.share(id,"key-1",0),Some((true,None)));
    s.rejected(id,"key-1","run-1".into());assert_eq!(s.share(id,"key-1",0),Some((true,Some("run-1"))));
    s.enqueue(1,Work::new(id,"key-2".into(),2,Lane(0)),Origin::Backlog);
    assert_eq!(s.share(id,"key-2",1),Some((true,None)));
    s.rejected(id,"key-1","run-1".into());assert_eq!(s.share(id,"key-2",1),Some((true,None)));
    s.rejected(id,"key-2","run-2".into());assert_eq!(s.share(id,"key-2",1),Some((true,Some("run-2"))));
    s.rejected(id,"key-2","run-3".into());assert_eq!(s.share(id,"key-2",1),Some((true,Some("run-3"))));
    println!("RAW_REJECTED key_change=clears old_key=ignored new_run=recorded");
}
#[test]
fn review_rejected_cannot_rewrite_an_active_claim() {
    let id=FileId{project:0,path:0};let mut s=Scheduler::new(Policy::new(2,10,None));
    s.enqueue(0,Work::new(id,"key".into(),1,Lane(0)),Origin::Backlog);
    s.rejected(id,"key","before".into());
    let Step::Start(_)=s.step(0,|a|Some(Grant::local(a.want))) else {panic!("no tier")};
    assert_eq!(s.share(id,"key",0),Some((true,Some("before"))));
    s.rejected(id,"key","during".into());
    assert_eq!(s.share(id,"key",0),Some((true,Some("before"))));
    println!("RAW_REJECTED active_claim=not_rewritten");
}
