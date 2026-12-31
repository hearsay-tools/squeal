#[test]
#[ignore]
fn review_first_walk() {
    use std::os::unix::fs::symlink;
    for case in ["same", "local-change", "guest-change", "ignored-here", "empty-here", "control-fault"] {
        let guest = case != "local-change" && case != "control-fault";
        let log = tempfile::tempdir().unwrap();
        let trace = log.path().join("reads");
        let repo = Repo::init(|root| {
            world::put(root, "package.json", r#"{"type":"module","private":true}"#);
            world::put(root, "package-lock.json", r#"{"lockfileVersion":3}"#);
            world::put(root, "squeal.config.json", r#"{"baseline":{"onStart":"lookup-then-run-missing"},"lint":{"enabled":false},"coverage":{"enabled":false}}"#);
            world::put(root, "vitest.config.mjs", &world::config(2));
            world::put(root, ".gitignore", "node_modules\n*.out\n");
            world::put(root, "walk/a/file", "x");
            if case == "ignored-here" {world::put(root, "walk/a/extra.out", "local");}
            if case == "empty-here" {fs::create_dir(root.join("walk/a/empty")).unwrap();}
            fs::create_dir(root.join("node_modules")).unwrap();
            symlink(world::vitest(), root.join("node_modules/vitest")).unwrap();
            world::put(root,"walk.test.mjs", &world::test("test('t',()=>{fs.readdirSync('walk');fs.readdirSync('walk/a')});"));
        });
        let machine = guest.then(||Rc::new(Machine::new()));
        let mut life = Life::new(&repo, &repo.root, "engine", machine);
        assert!(life.settle(1), "{case} no warm up");
        let waiting = matches!(case,"guest-change"|"local-change");
        let gate = log.path().join("gate");
        let seen = log.path().join("seen");
        let ready = log.path().join("ready");
        let proceed = log.path().join("go");
        let condition = if waiting || case=="control-fault" {"!names.includes('a/extra.out')"} else {"names.length!==2"};
        let js = format!(r#"test('t',{{timeout:15000}},async()=>{{
          const wait=async(file)=>{{while(!fs.existsSync(file))await new Promise(r=>setTimeout(r,10))}};
          fs.writeFileSync({ready:?},process.cwd());
          if({waiting})await wait({proceed:?});
          const names=fs.readdirSync('walk',{{recursive:true}});
          fs.appendFileSync({trace:?},JSON.stringify(names)+'\n');
          fs.writeFileSync({seen:?},'');
          if({waiting})await wait({gate:?});
          if({condition})throw Error('wrong '+names);
        }});"#);
        world::put(&repo.root, "walk.test.mjs", &world::test(&js));
        let cap = Instant::now()+Duration::from_secs(40);
        life.look();
        if waiting {
            let wait = |life: &mut Life, path:&Path| {while !path.exists() || fs::read(&ready).unwrap_or_default().is_empty(){assert!(Instant::now()<cap,"{case} gate {path:?}");life.turn();}};
            wait(&mut life,&ready);
            let cwd = PathBuf::from(fs::read_to_string(&ready).unwrap());
            assert_eq!(cwd != repo.root,guest);
            let extra=cwd.join("walk/a/extra.out");
            fs::write(&extra,"temporary").unwrap();
            fs::write(&proceed,"").unwrap();
            wait(&mut life,&seen);
            fs::remove_file(extra).unwrap();
            fs::write(&gate,"").unwrap();
        }
        for _ in 0..40000 {
            life.turn();
            if trace.exists() && life.engine().status().files.iter().any(|f| f.current) {break;}
            if Instant::now()>cap {break;}
        }
        let rows=repo.read(|tx|tx.prepare("SELECT c.test_path,s.validity,s.outcome,k.key,r.outcome FROM known_states s JOIN checks c ON c.id=s.check_id JOIN test_file_keys k ON k.path=c.test_path AND k.worktree_id=s.worktree_id LEFT JOIN results r ON r.key=k.key AND r.check_id=c.id")?.query_map([], |r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,Option<String>>(3)?,r.get::<_,Option<String>>(4)?)))?.collect::<rusqlite::Result<Vec<_>>>());
        let runs: i64=repo.read(|tx|tx.query_row("SELECT count(*) FROM runs",[],|r|r.get(0)));
        let names=fs::read_to_string(&trace).unwrap_or_default();
        let plain=world::plain(&repo.root);
        let here=fs::read_to_string(&trace).unwrap().strip_prefix(&names).unwrap().to_owned();
        let stored=rows.iter().any(|r| r.1=="current" && r.2=="pass" && r.4.as_deref()==Some("pass"));
        let bad=(stored || case=="control-fault") && !plain["walk.test.mjs"];
        eprintln!("ROW {case} machine={guest} producer={names:?} plain={here:?} verdict={plain:?} runs_including_flat={runs} stored={rows:?} mismatch={bad}");
        life.end();repo.close().unwrap();
    }
}
