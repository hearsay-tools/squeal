#[test]
fn remote_walk_1309() {
 for (mode,marked) in [("clean",false),("transient",false),("constant",false),("transient",true),("read",false)] {
    let t = Scratch::new("guest-walk");
    let body = r#"
const base='HOMEHERE/';
fs.writeFileSync(base+'at',process.cwd());
while(fs.existsSync(base+'hold'))await new Promise(r=>setTimeout(r,5));
const names=fs.readdirSync('src',{recursive:true});
const has=names.includes('inner/extra');
fs.appendFileSync(base+'saw',has?'Y':'N');
if(READ && has)fs.readFileSync('src/inner/extra');
if(!has)throw Error('missing');
"#.replace("HOMEHERE", t.0.to_str().unwrap()).replace("READ",if mode=="read" {"true"}else{"false"});
    scratch::project(&t,"",&["src/inner/item"],&[],&body);
    let trees=if marked {array!["src"]} else {array![]};
    let held = object! {"testFile"=>object!{"project"=>"","path"=>"a.test.mjs"},"paths"=>array![],"directories"=>array!["src","src/inner"],"recursive"=>trees};
    let seed = Seed {observed: Some(object! {"observed"=>array![held]}),..Seed::default()};
    let mut e=remote::loopback_with(&t,"vitest","remote",seed);
    let hold=t.0.join("hold");fs::write(&hold,"").unwrap();
    let at=t.0.join("at");
    until_in(24, ||{ let b=pump(&mut e,0); assert!(b.is_none(),"{b:?}");fs::read_to_string(&at).is_ok_and(|s|!s.is_empty()) });
    let guest=PathBuf::from(fs::read_to_string(at).unwrap());
    assert!(guest.starts_with(t.0.join("there")),"{guest:?}");
    let extra=guest.join("src/inner/extra");
    let key=e.status().files[0].key.clone();
    if mode!="clean" {fs::write(&extra,"distinct").unwrap();}
    fs::remove_file(hold).unwrap();
    for i in 1..=3 {
       let batch=result(&mut e,0);
       let f=&batch.files[0];let s=&e.status().files[0];
       let saw=fs::read_to_string(t.0.join("saw")).unwrap();
       assert!(!t.0.join("repo/src/inner/extra").exists());
       println!("GUEST {mode} marked={marked} n={i} saw={saw} decision={:?} current={} remote={:?} same_key={} result={:?}",f.decision,s.current,f.remote,s.key==key && f.key==key,f.states.iter().map(|r|&r.outcome).collect::<Vec<_>>());
       if mode=="transient" && i==1 && extra.exists(){fs::remove_file(&extra).unwrap();}
       if f.decision!=Decision::Stale {break;}
    }
    e.shutdown().unwrap();
    let out=Command::new(std::env::var_os("SQUEAL_NODE").unwrap()).args(["node_modules/vitest/vitest.mjs","run","a.test.mjs"]).current_dir(t.0.join("repo")).output().unwrap();
    let saw=fs::read_to_string(t.0.join("saw")).unwrap();
    assert!(!out.status.success() && saw.ends_with('N'),"{saw}");
    println!("ORACLE {mode} marked={marked} saw={saw} local=fail");
 }
}
