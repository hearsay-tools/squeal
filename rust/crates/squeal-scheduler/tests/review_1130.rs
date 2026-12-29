use squeal_scheduler::*;
#[test]
fn commit_request_releases_existing_peer_wait() {
    for stored in [false,true] {
        let mut s=Scheduler::new(Policy::new(2,10,None));
        s.configure_group(1,Group::slow(Moment::Commit,2));
        let f=Work{group:Some(1),..Work::new(FileId{project:0,path:0},"k".into(),1,Lane(1))};let id=f.id;
        s.enqueue(0,f,Origin::Backlog);
        assert!(s.wait_on_peer(2,id,"k",Some(if stored{Peer::Stored("run".into())}else{Peer::Running("other".into())})));
        s.ask_commit(id,"k");
        let answer=s.step(3,|ask|Some(Grant::local(ask.want)));
        println!("RAW_COMMIT stored={stored} answer={answer:?}");
        assert!(matches!(answer,Step::Start(_)),"commit waited on a peer");
    }
}

#[test]
fn expired_claims_release_crossed_and_ten_waiter_queues() {
    for roots in [2,10] {for (timeout,bound) in [(Some(50),6050),(None,600000)] {for repeat in 0..20 {
        let mut schedulers=(0..roots).map(|_|Scheduler::new(Policy::new(2,10,timeout))).collect::<Vec<_>>();
        for (i,s) in schedulers.iter_mut().enumerate(){for n in 0..roots {
            let w=Work::new(FileId{project:0,path:n as u32},format!("k{n}"),1,Lane(0));let id=w.id;
            s.enqueue(0,w,Origin::Backlog);assert!(s.wait_on_peer(2,id,&format!("k{n}"),Some(Peer::Running(format!("owner-{}",(i+1)%roots)))));
        }}
        for (i,s) in schedulers.iter_mut().enumerate(){
            for n in 0..roots{assert!(!s.wait_on_peer(bound+2,FileId{project:0,path:n as u32},&format!("k{n}"),Some(Peer::Running(format!("owner-{}",(i+1)%roots)))));}
            assert!(matches!(s.step(bound+2,|a|Some(Grant::local(a.want))),Step::Start(_)));
        }
        println!("RAW_EXPIRY roots={roots} repeat={repeat} timeout={timeout:?} eligibility_ms={bound} started={roots}");
    }}}
}
