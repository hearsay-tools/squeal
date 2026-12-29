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
