
mod review8 {
use super::*;
use std::collections::BTreeMap;
fn side()->String { std::env::var("SIDE").unwrap() }
type Answer=(Decision,Option<Outcome>,Option<String>,bool);
fn go(n:usize,k:usize,kind:&str,same:bool,only:Option<usize>,action:&str,seam:&str) -> BTreeMap<String,Answer> {
 let t=Scratch::new("p8");
 t.write("squeal.config.json",r#"{"runner":{"tierSize":24,"backlogTierSize":24},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
 let mut files=vec![];
 let mut reads=squeal_json::Object::new(); let mut guest=squeal_json::Object::new();
 t.write(".git/info/exclude",if action=="ignore" { "shots/1/\nshots/2/\nshots/3/\n" }else{"shots/\n"});
 let mut readers=vec![];
 for i in 0..n {
  let file=format!("t{i:02}.test.mjs");
  t.write(&file,"");
  let dir=format!("shots/{i}");
  fs::create_dir_all(t.0.join("repo").join(&dir)).unwrap();
  let mut paths=(0..k).map(|j|format!("{dir}/img {j}.png")).collect::<Vec<_>>();
  if same || (i==0 && action=="delete") { for p in &paths {t.write(p,"here");} }
  if only.is_some_and(|x|x!=i){continue;}
  let other=match kind {"first" if i%4==0 => Some(i+1), "last" if i%4==3 =>Some(i-1),"shared" if i%4==3 =>Some(i-1),_=>None};
  if let Some(owner)=other {paths.insert(0,format!("shots/{owner}/img 0.png"));readers.push(file.clone());}
  for p in &paths { guest.insert(p.as_str(),same); }
  let wrote=if kind=="shared" { "shots" }else{dir.as_str()};
  reads.insert(file.clone(),object!{"paths"=>paths,"written"=>array![wrote]});
  files.push(file);
 }
 fs::write(t.0.join("reads"),to_string(&reads.into())).unwrap();fs::write(t.0.join("guest"),to_string(&guest.into())).unwrap();
 let change=match action {
  "create"=>"echo different > 'shots/0/img 0.png'",
  "add"=>"echo different > 'shots/0/img 0.png'; /usr/bin/git add -f -- 'shots/0/img 0.png'",
  "delete"=>"/usr/bin/unlink 'shots/0/img 0.png'",
  "unignore"=>"printf 'shots/1/\\nshots/2/\\nshots/3/\\n' > .git/info/exclude",
  "ignore"=>"echo shots/ > .git/info/exclude",
  _=>":"};
 let git=t.0.join("git");
 script(&git,&format!(r#"set -e
echo "$*" >> "$HOME/git.log"
case "$*" in
 *':(literal)shots/0/img 0.png'*) when=ls; echo x >> "$HOME/pass"; if [ '{seam}' = report ] && [ "$(/usr/bin/wc -l < "$HOME/pass")" = 2 ]; then when=report; fi;;
 *'check-ignore --no-index'*) when=ignore;;
 *) when=other;;
esac
if [ "$when" = '{seam}' ] && [ -f "$HOME/replied" ] && [ ! -f "$HOME/changed" ]; then
 cd "$HOME/repo"
 {change}
 echo "$when" > "$HOME/changed"
fi
exec /usr/bin/git "$@""#));
 let peer=object!{"files"=>files.clone(),"trace"=>true};
 let start=Instant::now();let mut e=configured(&t,lane("box","not-run"),peer,None,t.reg_with(git));
 e.wake_remote(true).unwrap();
 let batch=result(&mut e,0);let elapsed=start.elapsed().as_millis();
 let log=fs::read_to_string(t.0.join("git.log")).unwrap();
 let after=log.split_once("END ").expect("no guest answer").1;
 let order=after.lines().next().unwrap();
 let ls=after.lines().filter(|s|s.contains("ls-files -z --cached --others --exclude-standard")).count();
 let literal=after.lines().filter(|s|s.contains(":(literal)shots/")).count();
 let ignores=after.lines().filter(|s|s.contains("check-ignore --no-index")).count();
 let mut out=BTreeMap::new();
 let status=e.status();
 for f in &batch.files {
  let current=status.files.iter().any(|r| r.file.path==f.file.path && r.current);
  out.insert(f.file.path.clone(),(f.decision,f.states.first().map(|s|s.outcome),f.remote.clone(),current));
 }
 let changed=fs::read_to_string(t.0.join("changed")).unwrap_or_default();
 let accepted=out.values().filter(|r| r.0==Decision::Accepted).count();
 let decisions=out.values().map(|r|format!("{:?}/{:?}/{:?}/{}",r.0,r.1,r.2,r.3)).collect::<Vec<_>>();
 let bits=out.values().map(|r| if r.0==Decision::Accepted {'Y'}else{'-'}).collect::<String>();
 let tag=format!("{} n={n} k={k} kind={kind} same={same} only={only:?} action={action} seam={seam}",side());
 let total=log.lines().filter(|s|!s.starts_with("END ")).count();
 eprintln!("ROW {tag} fired={} ms={elapsed} total={total} ls={ls} lit={literal} ci={ignores} ok={accepted} bits={bits} runs={} order={} decisions={decisions:?}",changed.trim(),log.matches("END ").count(),order);
 if n==1 || (n==20 && k==1 && kind=="none") {eprintln!("COMMANDS {tag} {:?}",log.lines().map(|s|s.chars().take(76).collect::<String>()).collect::<Vec<_>>());}
 e.shutdown().unwrap();
 assert_eq!(out.len(),files.len(),"{tag}");
 if action!="none" {assert_eq!(changed.trim(),seam,"{tag}");}
 if action=="none" && kind!="shared" {
 for f in &files {let r=&out[f]; assert_eq!(r.0==Decision::Accepted,!readers.contains(f),"{tag} {f} {r:?}"); if r.0==Decision::Accepted {assert_eq!(r.1,Some(Outcome::Pass));assert_eq!(r.2.as_deref(),Some("box"));assert!(r.3);}}
 }
 out
}
#[test]
fn mixed(){for kind in ["first","last"] {for same in [false,true] {
 let together=go(20,1,kind,same,None,"none","none");
 let mut singles=BTreeMap::new();for i in 0..20 {singles.extend(go(20,1,kind,same,Some(i),"none","none"));}
 eprintln!("MATCH {} {kind} {same} exact={} grouped={together:?}",side(),together==singles);
 assert_eq!(together,singles);
}}}
#[test]
fn counts() {for (n,k) in [(1,1),(5,1),(20,1),(20,5),(20,6),(20,101)] {for _ in 0..3 {go(n,k,"none",false,None,"none","none");}}}
#[test]
fn wide(){for kind in ["first","last"] {go(20,6,kind,false,None,"none","none");}}
#[test]
fn shared_dir(){go(20,1,"shared",false,None,"none","none");}
#[test]
fn moving() { for seam in ["ls","ignore","report"] {for action in ["create","add","ignore","unignore","delete"] {
 go(4,1,"last",false,None,action,seam);
}}}
#[test]
fn simultaneous(){
 use super::super::lanes::{held,release};
 let names=["a.test.mjs","v.spec.mjs"];
 for writer in 0..2 {
 let t=crate::lanes::both("same8",r#", "runner":{"tierSize":2}"#);
 t.write(".gitignore","shots/\n");
 let mut reads=squeal_json::Object::new();
 for (i,p) in names.iter().enumerate(){t.write(p,"");fs::write(t.0.join(format!("hold-run-{p}")),"").unwrap();
 let dir=if i==writer {"shots"}else{"else"};
 reads.insert(*p,object!{"paths"=>array!["shots/a"],"written"=>array![dir]});}
 fs::write(t.0.join("reads"),to_string(&reads.into())).unwrap();fs::write(t.0.join("guest"),r#"{"shots/a":false}"#).unwrap();
 let mut e=setup(&t,lane("box","not-run"),object!{"split"=>true,"files"=>array!["a.test.mjs","v.spec.mjs"]});
 e.wake_remote(true).unwrap();until(|| {assert!(pump(&mut e,0).is_none());held(&t).len()==2});
 let open=held(&t);assert_ne!(open[0].0,open[1].0);for path in names {release(&t,path);}
 let mut first=BTreeMap::new();until(||{if let Some(batch)=pump(&mut e,0) {for f in batch.files {first.entry(f.file.path).or_insert(f.decision);}}first.len()==2});
 eprintln!("PAIR {} writer={writer} open={open:?} first={first:?}",side());
 e.shutdown().unwrap();assert_eq!(first[names[writer]],Decision::Accepted);assert_ne!(first[names[1-writer]],Decision::Accepted);
 }
}
}
