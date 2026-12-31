#![allow(dead_code)]
use squeal_daemon as daemon;
#[path="FIX/common/mod.rs"] mod common;
#[path="FIX/common/poll.rs"] mod poll;
#[path="FIX/common/late.rs"] mod late;
#[path="FIX/common/engine/mod.rs"] mod engine;
use engine::*;
use squeal_engine::assembly::{WorktreeEngine,Seed,Write};
use squeal_store::StoreKind;
use std::{fs,path::{Path,PathBuf},os::unix::fs::PermissionsExt,process::Command,time::{Instant,Duration},thread};
const RULE:&str=r#"{"jsPlugins":["./plugin.mjs"],"rules":{"eqeqeq":"error"}}"#;
const TOOL:&str=r#"import {readFileSync as read,appendFileSync as append} from 'node:fs';
const args=process.argv.slice(2), names=args.slice(args.indexOf('--')+1);
const conf=JSON.parse(read('.oxlintrc.json','utf8'));
const enabled=conf.jsPlugins ? (await import('../../plugin.mjs')).default : false;
if(args.includes('--print-config'))console.log(JSON.stringify(conf));
else if(args.includes('--debug'))console.log(names.join('\n'));
else {
 const failures=names.filter(f=> enabled && conf.rules.eqeqeq==='error' && read(f,'utf8').includes('BAD'));
 if(args.includes('--fresh')) console.log(names.map(f=>failures.includes(f)?'fail':'pass').join(','));
 else {
  append('../started',names.join(',')+'\n');
  const id=read('../started','utf8').trim().split('\n').length;
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,conf.jsPlugins?(id===1?1500:220):1000);
  console.log(JSON.stringify({number_of_files:names.length,diagnostics:failures.map(filename=>({filename,message:'sample-'+id,severity:'error',code:'review'}))}));
 }
}"#;
fn put(root:&Path,name:&str,text:&str){fs::write(root.join(name),text).unwrap()}
fn setup(n:usize,plugin:bool,case:&str)->Repo {
 let r=Repo::live("import test from 'node:test';test('works',()=>{});",false);let root=&r.root;
 let cfg=fs::read_to_string(root.join("squeal.config.json")).unwrap();
 put(root,"squeal.config.json",&cfg.replacen('{',r#"{"lint":{"enabled":true,"tools":["oxlint"],"include":["src/*.js"]},"#,1));
 fs::create_dir_all(root.join("node_modules/oxlint")).unwrap();
 put(root,"node_modules/oxlint/package.json",r#"{"version":"1.65.0","bin":"cli.mjs"}"#);
 put(root,"node_modules/oxlint/cli.mjs",TOOL);put(root,"package.json","{}");
 put(root,".oxlintrc.json",if plugin{RULE}else{r#"{"rules":{}}"#});
 put(root,"plugin.mjs","export {default} from './flag.mjs';");put(root,"flag.mjs","export default true;");
 put(root,"other.txt","a");put(root,"note.txt","initial");put(root,"../started","");
 fs::create_dir(root.join("src")).unwrap();
 for i in 0..n {put(root,&format!("src/{i:02}.js"),"'BAD';");}
 if case=="unlink" || case=="same" {std::os::unix::fs::symlink("note.txt",root.join("prior")).unwrap();}
 if case=="tosame" {put(root,"other.txt","note.txt");}
 if case.starts_with("hidden") {
    fs::create_dir(root.join("local")).unwrap();put(root,".gitignore","node_modules/\nlocal/\n");
    put(root,"plugin.mjs","export {default} from './local/flag.mjs';");
    if case=="hidden-reverse" {put(root,"local/flag.mjs","export default true;");put(root,"off.mjs","export default false;");}else{std::os::unix::fs::symlink("../flag.mjs",root.join("local/flag.mjs")).unwrap();}
    common::git(root,&["check-ignore","-q","local/flag.mjs"]);
    if case=="hidden-input" || case=="hidden-reverse" {let text=fs::read_to_string(root.join("squeal.config.json")).unwrap();put(root,"squeal.config.json",&text.replacen('{',r#"{"inputs":["local/flag.mjs"],"#,1));}
 }
 if case=="alias" || case=="cjs" {
    fs::rename(root.join("flag.mjs"),root.join("real.mjs")).unwrap();
    std::os::unix::fs::symlink("real.mjs",root.join("flag.mjs")).unwrap();
    if case=="cjs" {put(root,"plugin.mjs","import {createRequire} from 'node:module';export default createRequire(import.meta.url)('./flag.mjs').default;");}
 }
 common::git(root,&["branch","other"]);common::git(root,&["add","."]);common::git(root,&["commit","-qm","sources"]);
 common::git(root,&["branch","-f","other"]);common::git(root,&["commit","--allow-empty","-qm","tip"]);
 put(root,"../git",r#"#!/bin/sh
set -e
case " $* " in *' status '* )
 if [ -f ../armed ] && /bin/mv ../armed ../action 2>/dev/null; then
  /bin/sh -e ../action
  echo yes > ../fired
 fi;; esac
exec /usr/bin/git "$@"
"#);fs::set_permissions(root.join("../git"),fs::Permissions::from_mode(0o700)).unwrap();r
}
fn script(case:&str)->&'static str{match case{
 "source"=>"echo \"'GOOD';\" > src/00.js",
 "config"=>r#"echo '{"jsPlugins":["./plugin.mjs"],"rules":{"eqeqeq":"off"}}' > .oxlintrc.json"#,
 "plugin"=>"echo 'export default false;' > flag.mjs",
 "restore"=>"echo \"'GOOD';\" > src/00.js; /bin/sleep 0.02; printf \"'BAD';\" > src/00.js",
 "delete"=>"echo edit > note.txt; /bin/mv other.txt ../deleted",
 "rename"=>"echo edit > note.txt; /bin/mv other.txt elsewhere.txt",
 "tosame"=>"/bin/mv other.txt ../backup; /bin/ln -s note.txt other.txt",
 "hidden-reverse"=>"/bin/ln -s ../off.mjs ../newlink; /bin/mv -f ../newlink local/flag.mjs",
 "hidden"|"hidden-input"=>"echo 'export default false;' > ../newflag; /bin/mv -f ../newflag local/flag.mjs",
 "hidden-beside"=>"echo edit > note.txt; echo 'export default false;' > ../newflag; /bin/mv -f ../newflag local/flag.mjs",
 "alias"|"cjs"=>"echo 'export default false;' > ../newflag; /bin/mv -f ../newflag flag.mjs",
 "same"=>"printf note.txt > ../replacement; /bin/mv -f ../replacement prior",
 "unlink"=>"/bin/mv prior ../waslink; echo edit > prior",
 "link"=>"echo edit > note.txt; /bin/mv other.txt ../backup; /bin/ln -s note.txt other.txt",
 "branch"=>"echo edit > note.txt; /usr/bin/git switch -q other",
 "new"=>"echo edit > note.txt; echo new > extra.txt",
 "ignore"=>"echo build/ >> .gitignore",
 "unrelated"=>"echo edit > note.txt",
 _=>panic!()}}
fn loss(root:&Path){let away=root.with_file_name("away");fs::rename(root,&away).unwrap();put(&away,"note.txt","moved");fs::rename(&away,root).unwrap();}
fn direct(case:&str){let r=setup(2,true,case);let root=&r.root;late::told(root);
 let mut reg=r.registration(root,"probe");let v=&reg.env;
 reg.env=squeal_worktree::WorktreeEnv::new(root.clone(),v.temp().into(),v.home().into(),root.with_file_name("git"),v.session_node().map(PathBuf::from),v.vars().clone()).unwrap();
 let mut e=WorktreeEngine::start(reg,Seed::default(),0).unwrap();let mut now=0;
 wait(||{e.step(now,1000).unwrap();if let Some((id,_))=e.pending(){e.ack(id).unwrap();return false}e.control().ready && !e.control().running});
 if case.starts_with("hidden"){let present=e.ledger().paths().lookup(b"local/flag.mjs").and_then(|id|e.ledger().record(id)).is_some();println!("BEFORE {case} ledger={present}");}
 if case=="lost"{loss(root)}else{put(root,"../armed",script(case));e.reconcile();}
 let mut hits=0;let start=Instant::now();while start.elapsed()<Duration::from_secs(3){now+=25;e.step(now,1000+now as i64).unwrap();
 if let Some((id,w))=e.pending(){if let Write::Revision(rev)=w{let names=e.pending_writes();if !rev.updates().is_empty() || e.pending_pass_changed(){println!("LOOK {case} trigger={:?} named={names:?} updates={} changed={}",rev.trigger(),rev.updates().len(),e.pending_pass_changed());hits+=1;}}
 e.ack(id).unwrap();}if hits>0 && start.elapsed()>Duration::from_millis(330){break}thread::sleep(Duration::from_millis(5));}
 println!("DIRECT {case} hits={hits} fired={}",root.join("../fired").exists());e.shutdown().unwrap();}
fn rows(r:&Repo,sql:&str)->Vec<String>{daemon::writer::snapshot(&r.scratch,StoreKind::Lint,|tx|{tx.prepare(sql)?.query_map([],|row|row.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()}).unwrap()}
fn states(r:&Repo)->Vec<String>{rows(r,"SELECT s.outcome FROM states s JOIN checks c ON c.id=s.check_id WHERE s.stale=0 ORDER BY c.path")}
fn fresh(r:&Repo,n:usize)->String{let out=Command::new(std::env::var("SQUEAL_NODE").unwrap()).current_dir(&r.root).args(["node_modules/oxlint/cli.mjs","--fresh","--"]).args((0..n).map(|i|format!("src/{i:02}.js"))).output().unwrap();assert!(out.status.success(),"{out:?}");String::from_utf8(out.stdout).unwrap().trim().to_owned()}
fn starts(r:&Repo)->String{fs::read_to_string(r.root.with_file_name("started")).unwrap()}
fn trial(case:&str){let r=setup(2,true,case);let root=&r.root;let (pool,_)=single_slot(&r);let mut s=settings(root);s.git=root.with_file_name("git");let h=pool.start(s).unwrap();h.refresh(false,end()).unwrap();
 wait(||!starts(&r).is_empty());if case=="lost"{loss(root);thread::sleep(Duration::from_millis(280));}else{put(root,"../armed",script(case));}
 let sync=h.refresh(false,end());let stamp=sync.as_ref().map(|x|x.observation.revision);
 let fired=root.join("../fired").exists();thread::sleep(Duration::from_millis(1700));let began=Instant::now();
 while began.elapsed()<Duration::from_secs(10){let p=h.last().unwrap().analysis[1];if !p.pending && states(&r).len()==2{break}thread::sleep(Duration::from_millis(50));}
 let known=states(&r);let current=fresh(&r,2);let cmp=|xs:&[String]|xs.join(",")==current;
 let history=rows(&r,"SELECT c.path||':'||r.outcome||':'||coalesce(json_extract(r.findings,'$[0].message'),'-') FROM results r JOIN checks c ON c.id=r.check_id ORDER BY c.path");
 let told=rows(&r,"SELECT c.path||':'||t.kind||':'||coalesce(json_extract(t.added,'$[0].message'),'-') FROM transitions t JOIN checks c ON c.id=t.check_id ORDER BY t.id");
 println!("STORE {case} fired={fired} sync={stamp:?} stored={known:?} fresh={current} equal={} results={history:?} transitions={told:?} calls={:?} status={:?}",cmp(&known),starts(&r),h.last().unwrap().analysis[1]);
 if case=="source" {let mut mutant=known.clone();mutant[0]="fail".into();println!("PLANTED substituted stale first file: {mutant:?} detected={}",!cmp(&mutant));}
 h.retire(end()).unwrap();}
fn keys(r:&Repo)->Vec<String>{rows(r,"SELECT c.path||':'||s.judged_key FROM states s JOIN checks c ON c.id=s.check_id WHERE s.outcome='pass' AND s.stale=0 ORDER BY c.path")}
fn backlog(round:usize){let r=setup(48,false,"backlog");let (pool,_)=single_slot(&r);let h=pool.start(settings(&r.root)).unwrap();h.refresh(false,end()).unwrap();wait(||keys(&r).len()==48);
 let old=keys(&r);let before=starts(&r).lines().count();let t=Instant::now();put(&r.root,".oxlintrc.json",r#"{"rules":{"eqeqeq":"off"}}"#);let mut count=0;let mut writes=0;
 for i in 0..50{put(&r.root,"note.txt",&i.to_string());writes+=1;thread::sleep((t+Duration::from_millis(writes*200)).saturating_duration_since(Instant::now()));count=keys(&r).iter().filter(|x|!old.contains(x)).count();if count==48{break}}
 let ms=t.elapsed().as_millis();let calls=starts(&r).lines().skip(before).map(|l|l.split(',').count()).collect::<Vec<_>>();println!("DRAIN round={round} writes={writes} ms={ms} new={count}/48 sizes={calls:?}");h.retire(end()).unwrap();}
fn main(){let mut errors=0;let mut run=|label:&str,f:&dyn Fn()|{if std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err(){println!("ERROR {label}");errors+=1;}};
 for c in ["alias","cjs","unlink","same","link","tosame","hidden-input","hidden-reverse","hidden","hidden-beside"]{if std::env::var("REVIEW_BASE").is_ok() && !c.starts_with("hidden") && c!="tosame"{continue;}run(&format!("direct {c}"),&||direct(c));run(&format!("trial {c}"),&||trial(c));}
 assert_eq!(errors,0);}
