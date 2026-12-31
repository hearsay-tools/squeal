fn fixture(mode:&str)->Idle{
 let t=Scratch::new("window");let repo=t.0.join("repo");
 t.write(".gitignore","made/\nnode_modules/\n");
 write(&repo.join("made/item.mjs"),"export default 1;");
 let dep=match mode {
 "linked"=>{package(&t.0.join("dep"),"dep","export default 1;");npm(&repo,"dep");"dep"},
 "package"=>{install4(&repo,1);"dep"},
 "ignored"=>"./made/item.mjs",
 _=>"./n.mjs"};
 t.write("late-a.mjs","export default 1;");
 let body=format!(r#"import test from 'node:test';import n from '{dep}';
 test('works',async()=>{{const file='a'; await import(['.','late-'+file+'.mjs'].join('/')); if(n!==1)throw Error('wrong')}})"#);
 t.write("a.test.mjs",&body);commit(&t);
 git(&t,&["branch","older"]);commit(&t);
 t.write("other.txt","extra");
 let e=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();
 let mut idle=Idle{t,e,now:0,ahead:1000,grants:0,looks:0};idle.settle();idle.sleep();idle.e.review_reset();idle
}
fn install4(repo:&Path,n:u8){let m=repo.join("node_modules");let dep=m.join("dep");
 write(&dep.join("index.js"),&format!("export default {n};"));
 write(&dep.join("package.json"),&format!(r#"{{"name":"dep","version":"{n}.0.0","type":"module"}}"#));
 write(&m.join(".package-lock.json"),&format!(r#"{{"packages":{{"node_modules/dep":{{"version":"{n}.0.0"}}}}}}"#));}
fn mutate4(e:&mut WorktreeEngine,root:&Path,mode:&str){
 let repo=root.join("repo");
 let git=|args:&[&str]|assert!(Command::new("/usr/bin/git").current_dir(&repo).args(args).status().unwrap().success());
 match mode {
 "mmap"=>{let m=Command::new("/usr/bin/python3").args(["-c","import mmap,sys; f=open(sys.argv[1],'r+b'); m=mmap.mmap(f.fileno(),0);m[15:16]=b'2';m.flush();m.close();f.close()"])
                    .arg(repo.join("n.mjs")).status().unwrap();assert!(m.success());assert_eq!(fs::read_to_string(repo.join("n.mjs")).unwrap(),"export default 2;");},
 "ignored"=>write(&repo.join("made/item.mjs"),"export default 2;"),
 "linked"=>write(&root.join("dep/index.js"),"export default 2;"),
 "package"=>install4(&repo,2),
 "head"=>git(&["symbolic-ref","HEAD","refs/heads/older"]),
 "index"=>git(&["update-index","--assume-unchanged","n.mjs"]),
 "exclude"=>write(&repo.join(".git/info/exclude"),"other.txt\n"),
 _=>panic!()};
 let n=e.review_drop();fs::write(root.join("fired"),format!("{n}")).unwrap();
}
fn race4(mode:&'static str,early:bool) {
 let mut idle=if mode=="head" {
 let t=Scratch::new("headreader");
 crate::scratch::project(&t,"",&[],&[],r#"const n='a'; await import(['.','late-'+n+'.mjs'].join('/')); const branch=fs.readFileSync('.git/HEAD','utf8');if(branch.includes('older')) throw Error('new branch');"#);
 t.write("late-a.mjs","export default 1;");commit(&t);git(&t,&["branch","older"]);commit(&t);
 let e=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();
 let mut i=Idle{t,e,now:0,ahead:1000,grants:0,looks:0};i.settle();i.sleep();i.e.review_reset();i
 }else{fixture(mode)};let root=idle.t.0.clone();let rev=idle.e.ledger().number();let key=idle.e.status().files[0].key.clone();
 let changed=matches!(mode,"head"|"mmap"|"ignored"|"linked"|"package");
 idle.e.review_arm(early,Box::new(move|e|mutate4(e,&root,mode)));
 let mut decisions=vec![];let mut wrong=false;let mut published=false;let mut tried=false;
 for _ in 0..1800 {
  idle.now+=5;
  if let Some(b)=pump(&mut idle.e,idle.now){for f in b.files {
    let state=f.states.first().map(|s|s.outcome);
    let accepted=f.decision==Decision::Accepted;
    if changed && accepted && state==Some(Outcome::Pass) {wrong=true;}
    decisions.push((f.decision,state,key==f.key));
  }}
  let s=idle.e.status();let f=s.files.first();let fired=idle.t.0.join("fired").exists();
  if fired && s.ready && f.is_some_and(|f|f.current && f.known.as_ref().is_some_and(|k|k.states[0].outcome==Outcome::Pass)) && changed {published=true;}
  if s.ready && !s.running && f.is_some_and(|f|f.current) {tried=true;break;}
  std::thread::sleep(Duration::from_millis(4));
 }
 let s=idle.e.status();let fired=fs::read_to_string(idle.t.0.join("fired")).unwrap_or("never".into());
 let outcome=s.files.first().and_then(|f|f.known.as_ref()).and_then(|k|k.states.first()).map(|s|s.outcome);
 eprintln!("WINDOW {mode} early={early} cleared={fired} counts={:?} decisions={decisions:?} published_pass={published} wrong={wrong} ready={tried} outcome={outcome:?} rev={rev}->{} problem={:?}",idle.e.review_stats(),s.revision,s.problem);
 eprintln!("STAMP {mode} early={early} head_index={} dirty={}",idle.e.review_stamped(),idle.e.ledger().head().unwrap().dirty);
 assert!(idle.e.review_stamped());if mode=="exclude"{assert!(!idle.e.ledger().head().unwrap().dirty);}
 idle.e.shutdown().unwrap();assert_ne!(fired,"never");assert!(!wrong && !published && tried);assert_eq!(outcome,Some(if changed {Outcome::Fail}else{Outcome::Pass}));
}
#[test] fn review_head_true(){race4("head",true);}
#[test] fn review_head_false(){race4("head",false);}
#[test] fn review_index_true(){race4("index",true);}
#[test] fn review_index_false(){race4("index",false);}
#[test] fn review_exclude_true(){race4("exclude",true);}
#[test] fn review_exclude_false(){race4("exclude",false);}
