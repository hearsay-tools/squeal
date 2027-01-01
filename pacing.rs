
fn reviewed_move(label:&str) {
    let t = Scratch::new(label);
    let extra=match label {
      "commit"=>crate::git_look::TOOL,
      "switch"=>"fs.readFileSync('.git/HEAD','utf8');",
      "install"=>"const mod=await import('dep');if(mod.default<0)throw Error('wrong');fs.appendFileSync('../version',String(mod.default));",
      _=>""
    };
    let body=format!("{SHOT}{FIXED}{extra}fs.appendFileSync('../count','x');");
    crate::scratch::project(&t,"out/\n",&[],&["out/d/old"],&body);
    let install=|n:u8| {
        let modules=t.0.join("repo/node_modules");
        crate::linked_folders::package(&modules.join("dep"),"dep", &format!("export default {n};"));
        let lock=format!(r#"{{"packages":{{"node_modules/dep":{{"version":"{n}.0.0"}}}}}}"#);
        t.write("node_modules/.package-lock.json",&lock);
    };
    if label=="install" {install(1);}
    crate::git_look::commit(&t,"first");
    let mut e=WorktreeEngine::start(t.reg(), Seed::default(),0).unwrap();
    let mut now=0;
    slow(&mut e,&mut now);
    let count=||fs::read(t.0.join("count")).unwrap().len();
    let msg=|e:&WorktreeEngine| e.status().files[0].known.as_ref().unwrap().states[0].summary.as_ref().unwrap().to_string_lossy().to_string();
    println!("PACE {label} before {} {}",count(),msg(&e));
    assert!(msg(&e).contains("next try in 1 hour"));
    if label=="ladder" {
        for h in [1,2,4,8,16,24,24] {
            let start=now;let want=start+h*3_600_000;
            let advertised=msg(&e);
            let mut premature=false;
            for i in 0..45 {if pump(&mut e,want-1).is_some(){premature=true;} if i%2==0{std::thread::sleep(Duration::from_millis(4));}}
            let old=count(); let b=result(&mut e,want);
            now=want;
            println!("PACE {label} waited {h}h early={premature} count={old}->{} before={advertised} after={}",count(),summary(&b));
            assert!(advertised.contains(&format!("next try in {h} hour")) && !premature && hours(&b));
        }
        e.shutdown().unwrap();return;
    }
    if label=="restart" {
        let owed=e.handover().queued.into_iter().map(|(f,_)|f).collect();
        let seed=crate::owed::seed_of(&e,true);e.shutdown().unwrap();
        let mut r=crate::owed::restart(&t,seed,owed); now=0;slow(&mut r,&mut now);
        let after=count();let (b,w)=next(&mut r,&mut now);
        println!("PACE restart after short={} waited={} count={} next={}",after,w,count(),summary(&b));
        assert_eq!(after,8);assert_eq!(count(),9);assert_eq!(w/3600,1);r.shutdown().unwrap();return;
    }
    now+=900_000;
    for _ in 0..25 {assert!(pump(&mut e,now).is_none());std::thread::sleep(Duration::from_millis(4));}
    assert_eq!(count(),4);
    let previous=e.status().files[0].key.clone();
    match label {
        "edit"=>spec(&t,"a.test.mjs",&format!("{body}/* edit */")),
        "import"=>{t.write("fresh.mjs","export default 7;"); spec(&t,"a.test.mjs",&format!("if((await import('./fresh.mjs')).default!==7)throw Error('missing');{body}"));},
        "own"=>t.write("out/d/fixed","from outside"),
        "commit"=>crate::git_look::commit(&t,"second"),
        "switch"=>crate::scratch::git(&t,&["switch","-qc","another"]),
        "install"=>install(2),
        _=>unreachable!()
    }
    e.reconcile(); let at=now; let mut first=None;
    until_in(18,|| {first=pump(&mut e,now);now+=1;first.is_some()});
    let b=first.unwrap();
    let versions=fs::read_to_string(t.0.join("version")).unwrap_or_default();
    println!("PACE {label} elapsed={}ms runs={} moved={} versions={versions} failure={} next={}",now-at,count(),previous!=e.status().files[0].key,failed(&b.files[0]),summary(&b));
    assert!(now-at<5000 && count()==5 && !failed(&b.files[0]) && !summary(&b).contains("next try in "));
    if label=="install" {assert!(versions.ends_with('2'));}
    for i in 2..=4 {let (b,w)=next(&mut e,&mut now);println!("PACE {label} retry={i} wait={w} next={}",summary(&b));assert!(w<40);}
    e.shutdown().unwrap();
}
#[test] #[ignore] fn reviewed_edit(){ reviewed_move("edit"); }
#[test] #[ignore] fn reviewed_import(){ reviewed_move("import"); }
#[test] #[ignore] fn reviewed_commit(){ reviewed_move("commit"); }
#[test] #[ignore] fn reviewed_switch(){ reviewed_move("switch"); }
#[test] #[ignore] fn reviewed_install(){ reviewed_move("install"); }
#[test] #[ignore] fn reviewed_own(){ reviewed_move("own"); }
#[test] #[ignore] fn reviewed_restart(){ reviewed_move("restart"); }
#[test] #[ignore] fn reviewed_ladder(){ reviewed_move("ladder"); }
