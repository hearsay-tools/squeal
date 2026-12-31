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
 let mut idle=fixture(mode);let root=idle.t.0.clone();let rev=idle.e.ledger().number();let key=idle.e.status().files[0].key.clone();
 let changed=matches!(mode,"mmap"|"ignored"|"linked"|"package");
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
 idle.e.shutdown().unwrap();assert_ne!(fired,"never");assert!(!wrong && !published && tried);assert_eq!(outcome,Some(if changed {Outcome::Fail}else{Outcome::Pass}));
}
fn unjudged(start:u64){
 let mut idle=fixture("mmap");let zero=idle.now;let rev=idle.e.ledger().number();let judge=idle.e.judging_looks();
 mutate4(&mut idle.e,&idle.t.0,"mmap");
 while idle.now+TICK<=zero+start {idle.tick();}
 idle.now=zero+start;idle.e.review_hold(true);
 until(||{assert!(pump(&mut idle.e,idle.now).is_none());idle.e.review_stats().0!=0 || idle.e.ledger().number()>rev});
 let after=idle.e.kit_watch_due();let open=idle.e.control().settling;
 while idle.e.ledger().number()==rev && idle.now<zero+330000 {
   let next=idle.e.kit_watch_due().max(idle.now+1);idle.now=next.min(idle.now+1000);
   for _ in 0..5 {assert!(pump(&mut idle.e,idle.now).is_none());if idle.e.ledger().number()>rev {break;}}
 }
 let elapsed=idle.now-zero;let judges=idle.e.judging_looks()-judge;
 eprintln!("UNJUDGED start={start} open={open} next={} elapsed={elapsed} judges={judges} counts={:?} rev={rev}->{}",after-zero,idle.e.review_stats(),idle.e.ledger().number());
 idle.e.review_hold(false);idle.e.shutdown().unwrap();assert!(elapsed<=300000);assert_eq!(judges,0);
}
#[test] fn review_mmap_true(){race4("mmap",true);}
#[test] fn review_mmap_false(){race4("mmap",false);}
#[test] fn review_ignored_true(){race4("ignored",true);}
#[test] fn review_ignored_false(){race4("ignored",false);}
#[test] fn review_linked_true(){race4("linked",true);}
#[test] fn review_linked_false(){race4("linked",false);}
#[test] fn review_package_true(){race4("package",true);}
#[test] fn review_package_false(){race4("package",false);}
#[test] fn review_head_true(){race4("head",true);}
#[test] fn review_head_false(){race4("head",false);}
#[test] fn review_index_true(){race4("index",true);}
#[test] fn review_index_false(){race4("index",false);}
#[test] fn review_exclude_true(){race4("exclude",true);}
#[test] fn review_exclude_false(){race4("exclude",false);}
#[test] fn review_unjudged_16500(){unjudged(16500);}
#[test] fn review_unjudged_269500(){unjudged(269500);}
#[test] fn review_unjudged_270500(){unjudged(270500);}
#[test] fn review_unjudged_298000(){unjudged(298000);}
fn change_mount(root:&Path, add:bool) {
 let target=root.join("repo/src");let source=root.join("replacement");
 let mut cmd=Command::new("/usr/bin/sudo");cmd.arg("-n");
 if add {cmd.args(["/usr/bin/mount","--bind"]).arg(source);} else {cmd.args(["/usr/bin/umount","--lazy"]);}
 assert!(cmd.arg(target).status().unwrap().success());
}
struct Bound(PathBuf);
impl Drop for Bound {fn drop(&mut self){if Command::new("mountpoint").arg("-q").arg(self.0.join("repo/src")).status().is_ok_and(|s|s.success()){change_mount(&self.0,false);}}}
fn mount4(add:bool,during_run:bool){
 let t=Scratch::new("remount");let root=t.0.clone();let repo=root.join("repo");
 write(&repo.join("src/v.mjs"),if add {"export default 1;"}else{"export default 2;"});
 write(&root.join("replacement/v.mjs"),if add {"export default 2;"}else{"export default 1;"});
 t.write("late-a.mjs","export default 1;");
 t.write("a.test.mjs",r#"import test from 'node:test';import n from './src/v.mjs';import fs from 'node:fs';
 test('works',async()=>{const file='a'; await import(['.','late-'+file+'.mjs'].join('/')); fs.writeFileSync('../entered',''); while(fs.existsSync('../gate'))await new Promise(r=>setTimeout(r,5));if(n!==1)throw Error('wrong')})"#);
 let guard=Bound(root.clone());if !add {change_mount(&root,true);}
 commit(&t);let e=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();
 let mut idle=Idle{t,e,now:0,ahead:1000,grants:0,looks:0};idle.settle();idle.sleep();idle.e.review_reset();
 let rev=idle.e.ledger().number();let key=idle.e.status().files[0].key.clone();
 let intervene=move |_:&mut WorktreeEngine|{change_mount(&root,add);assert_eq!(fs::read_to_string(root.join("repo/src/v.mjs")).unwrap(),"export default 2;");fs::write(root.join("changed"),"").unwrap();};
 if during_run {let gate=idle.t.0.join("gate");fs::write(&gate,"").unwrap();
 until(||{idle.now+=5;assert!(pump(&mut idle.e,idle.now).is_none());idle.t.0.join("entered").exists()});assert!(idle.e.control().executing);
 intervene(&mut idle.e);fs::remove_file(gate).unwrap();} else {idle.e.review_arm(false,Box::new(intervene));}
 let mut decisions=vec![];let mut wrong=false;
 until(||{idle.now+=5;if let Some(b)=pump(&mut idle.e,idle.now){for f in b.files {let state=f.states.first().map(|s|s.outcome);wrong|=f.decision==Decision::Accepted && state==Some(Outcome::Pass);decisions.push((f.decision,state));}}
 let s=idle.e.status();s.ready && !s.running && s.files.first().is_some_and(|f|f.current)});
 let s=idle.e.status();let f=&s.files[0];let fired=idle.t.0.join("changed").exists();
 eprintln!("MOUNT add={add} run={during_run} fired={fired} counts={:?} decisions={decisions:?} key_changed={} rev={rev}->{} problem={:?}",idle.e.review_stats(),f.key!=key,s.revision,s.problem);
 idle.e.shutdown().unwrap();drop(guard);assert!(fired && !wrong);assert_eq!(f.known.as_ref().unwrap().states[0].outcome,Outcome::Fail);
}
#[test] fn review_mount_while_running(){mount4(true,true);}
#[test] fn review_mount_while_listing(){mount4(true,false);}
#[test] fn review_unmount_while_running(){mount4(false,true);}
#[test] fn review_unmount_while_listing(){mount4(false,false);}
