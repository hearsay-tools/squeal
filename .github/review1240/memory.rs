    #[test]
    fn memory_review1240() {
        let (tx,rx)=mpsc::channel();
        let mut walks=Walks::default();
        let mut names=vec![];
        for i in 0..2000 {
            let c=walk(&format!("q{i}.test.mjs"));
            names.push(Arc::downgrade(&c.paths[0]));
            walks.files.push(c.test_file.clone());walks.closures.push(Some(c));
        }
        let call=Discovery{rx,progress:Arc::new(Mutex::new(Progress{method:Method::Closure,since:Instant::now(),moved:false,walks})),budget:Duration::from_secs(2)};
        tx.send(Ok(Discovered{projects:vec![],closures:vec![],native:None,peer:None,reached:None,left_out:false})).unwrap();
        let measure=||{let p=call.progress.lock().unwrap();let w=&p.walks;
            (w.closures.len(), w.closures.capacity()*std::mem::size_of::<Option<Closure>>()+w.files.capacity()*std::mem::size_of::<TestFileRef>(), names.iter().filter(|n| n.strong_count()>0).count())};
        let before=measure();let reply=call.try_take().unwrap().unwrap();let after=measure();let taken=reply.closures.len();drop(reply);let freed=measure();
        println!("MEM (slots,vector_bytes,live_names) before={before:?} after={after:?} owned={taken} after_drop={freed:?}");
        assert_eq!((before.0,after,taken,freed),(2000,(0,0,2000),2000,(0,0,0)));
    }
