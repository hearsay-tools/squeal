#[test]
fn review_drains(){
    for with_loss in [true,false]{for first in [true,false] {for update in [true,false]{
        let tmp=tempfile::tempdir().unwrap();
        let root=tmp.path().canonicalize().unwrap();
        let mut watch=Watch::start(&root,WatchSpec::default(),0).unwrap();
        watch.drain(0).unwrap();
        let run=|watch:&mut Watch|{
            if update{let mut spec=WatchSpec::default();spec.extra_files.insert("gen/input".into());watch.update_for_run(spec).unwrap();}
            watch.look_after_run();
        };
        if first{run(&mut watch);}
        fs::write(root.join("edit"),"new").unwrap();
        if with_loss{watch.review_drop(true);}else if !first{assert!(watch.drain(1).is_none());}
        if !first{run(&mut watch);}
        let b=watch.drain(2).unwrap();
        println!("FEED loss={with_loss} first={first} update={update} is_run={} time={} {b:?}",watch.is_for_run(),watch.may_wait());
        assert!(b.reconcile && !watch.may_wait());
        if with_loss{assert!(b.lost.is_some() && !watch.is_for_run());}
        else if !update || first {assert!(!b.paths.is_empty() && !watch.is_for_run());}
        assert!(watch.drain(30002).unwrap().reconcile);assert!(!watch.is_for_run());
    }}}
}
