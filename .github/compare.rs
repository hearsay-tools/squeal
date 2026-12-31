#[test]
#[ignore]
fn review_compare_in_fence() {
    use squeal_engine::assembly::Standing;
    use std::os::unix::fs::symlink;
    for variant in ["external", "worktree", "exclude"] {
        let repo = Repo::init(|root| {
            world::put(root, "package.json", r#"{"type":"module","private":true}"#);
            world::put(root, "package-lock.json", r#"{"lockfileVersion":3}"#);
            world::put(root, ".gitignore", "node_modules/\n");
            world::put(root, "squeal.config.json", r#"{"inputs":["data/**"],"baseline":{"onStart":"lookup-then-run-missing"},"lint":{"enabled":false},"coverage":{"enabled":false}}"#);
            world::put(root, "vitest.config.mjs", &world::config(2));
            fs::create_dir_all(root.join("node_modules")).unwrap();
            symlink(world::vitest(), root.join("node_modules/vitest")).unwrap();
            world::put(root,"pick.txt","0");
            world::put(root,"d0.txt","2");world::put(root,"d1.txt","4");
            world::put(root,"data/keep","yes");
            world::put(root,"a.test.mjs", &world::test("test('pick',()=>{const n=fs.readFileSync('pick.txt','utf8');even(fs.readFileSync('d'+n+'.txt','utf8'))})"));
            world::put(root,"b.test.mjs", &world::test("test('data',()=>{even(fs.globSync('data/*.extra').length)})"));
        });
        let root=&repo.root;
        let list=if variant=="exclude" {root.join(".git/info/exclude")} else {root.parent().unwrap().join("ignored")};
        let git=|args:&[&str]| {let o=Command::new("git").current_dir(root).args(args).output().unwrap(); assert!(o.status.success(),"{o:?}");};
        fs::write(&list,"*.extra\n").unwrap();
        if variant!="exclude" {git(&["config","core.excludesFile",list.to_str().unwrap()]);}
        if variant=="worktree" {git(&["config","extensions.worktreeConfig","true"]);}
        world::put(root,"data/x.extra","new");git(&["check-ignore","data/x.extra"]);
        let machine=Rc::new(Machine::new());
        let mut t=Life::new(&repo,root,"review",Some(machine.clone()));
        let sample=|t:&Life| {
            let files=t.engine().status().files;
            let f=files.iter().find(|f| f.file.path=="b.test.mjs").unwrap();
            let said=f.known.as_ref().map(|k|k.states[0].outcome);
            (f.key.clone(),said, t.engine().hook_view().files().any(|f|f.path=="b.test.mjs" && f.current))
        };
        let init=t.settle(2);let old=sample(&t);
        eprintln!("INIT {variant} settled={init} {old:?}");
        world::put(root,"pick.txt","1");t.look();
        let since=Instant::now();let mut found=false;let mut earlier=false;
        while since.elapsed().as_secs()<10 {
            t.turn();let e=t.engine();let c=e.control();
            if c.settling && c.standing==Standing::Yes {earlier=true;}
            if e.review_at_fence() {
                eprintln!("FENCE {variant} standing={:?} settling={} hook={:?}",c.standing,c.settling,sample(&t));
                if c.standing==Standing::Yes { found=true; break; }
            }
        }
        eprintln!("FOUND {variant} {found} earlier={earlier}");
        if variant=="worktree" {git(&["config","--worktree","core.excludesFile","/dev/null"]);} else {fs::write(&list,"").unwrap();}
        let now=Command::new("git").current_dir(root).args(["ls-files","--others","--exclude-standard","data"]).output().unwrap();
        assert_eq!(now.stdout,b"data/x.extra\n");
        if found {
            let yes=t.journal().engine_mut().confirm_inputs(life::epoch()).unwrap();
            eprintln!("SAYS {variant} confirmed={yes} pending={} hook={:?}",t.engine().pending().is_some(),sample(&t));
        }
        let done=t.settle(2);eprintln!("DONE {variant} settled={done} {:?}",sample(&t));t.end();
        let mut again=Life::new(&repo,root,"again",Some(machine));
        let fresh=again.settle(2);eprintln!("FRESH {variant} settled={fresh} {:?}",sample(&again));again.end();
    }
}
