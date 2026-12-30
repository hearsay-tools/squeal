
#[test]
#[ignore]
fn audit_pair() {
    use squeal_json::Value;
    use squeal_wire::runner as wire;
    let list = |v: &Value| match v {Value::Array(a) => a.iter().cloned().collect::<Vec<_>>(), _ => panic!("expected array")};
    let parse = |v: &Value| {
        let shared = wire::Shared::default();
        let root = PathBuf::from(v["root"].as_str().unwrap());
        let envs: Vec<_> = list(&v["environments"]).iter().map(|e| wire::environment_entry(e, &shared).unwrap()).collect();
        let mut projects: Vec<_> = envs.iter().filter_map(Project::of).collect();
        if std::env::var("PLANT").as_deref()==Ok("yes") { for p in &mut projects { p.aliases=Arc::new(Aliases::of("[]")); } }
        let walks: Vec<_> = list(&v["closures"]).into_iter().map(|c| {
            let file = TestFileRef::from_json(&c["testFile"]).unwrap();
            wire::closure(c, file, &shared).unwrap()
        }).collect();
        (root,projects,walks)
    };
    for line in std::io::stdin().lines() {
        let v = squeal_json::parse(&line.unwrap()).unwrap();
        let (a, pa, wa) = parse(&v[0]);
        let (b, pb, wb) = parse(&v[1]);
        let files = wa.iter().map(|w| w.test_file.clone()).collect::<Vec<_>>();
        let mem = Memory::default();
        let mut codes = vec!['N';files.len()];
        if let (Some((mut ta,sa)),Some((mut tb,sb)))=(look(&a,&pa),look(&b,&pb)) {
            let kept = keepable(&mut ta,(&sa,&sa),&pa,wa.into_iter().map(|w|(w,LATER)).collect());
            for (_,_,w) in &kept { codes[files.iter().position(|f| f==&w.test_file).unwrap()]='R'; }
            mem.write(&kept).unwrap();
            for w in take(&mem,&mut tb,&sb,&pb,&files).walks {
                let i=files.iter().position(|f| f==&w.test_file).unwrap();
                codes[i]=if wb.is_empty() {'C'} else if same(&w,&wb[i]) && !wb[i].own_walk {'T'} else {'W'};
            }
        } else { codes.fill('U'); }
        println!("JUDGED {}",codes.into_iter().collect::<String>());
    }
}
