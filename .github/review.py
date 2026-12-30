import json, tempfile, time, subprocess as sp, threading, os, sys, sqlite3, contextlib, traceback
from pathlib import Path
ws=Path.cwd()
tmp=Path(os.environ['TMPDIR'])
if sys.argv[1]=='add':
 d=Path('rust/crates/squeal-daemon')
 def append(file,s):
  with (d/file).open('a') as f:f.write('\n'+s)
 append('src/registration/remote/mod.rs',r'''
#[cfg(test)] pub(super) fn exercise_hold(o:&Owner) {
 let store=Store::new(o);
 assert_eq!(store.holds().unwrap().len(),1);
 assert!(store.place("keep".into(),"there".into()).unwrap());
}
''')
 append('src/registration/drive/retries.rs',r'''
#[cfg(test)] pub(super) fn exercise_retry(o:&Owner,e:&mut WorktreeEngine) {
 let mut d=Drain::default(); d.check(o,e).unwrap();
 assert_eq!(d.write.take().expect("claim").wait(&o.pool.writer).unwrap(),1);
}
''')
 append('tests/registration/checkpoint.rs',r'''
#[test]
fn review1219() {
 use crate::{writer::{Effect,Job,Priority},consumers::{self,Key,Opened,Facts},lifecycle,hook_presence};
 use rusqlite::Transaction;
 let mut r=Rig::completing(Repo::live(PASS,true));
 let owner=&r.owner; let repo=&r.repo; let wt=owner.id.clone(); let writer=&repo.writer;
 let side="other";
 let end=||Instant::now()+std::time::Duration::from_secs(8);
 let row=|key:String|repo.read(|tx| tx.query_row("SELECT value FROM meta WHERE key=?",[key],|r|r.get::<_,String>(0)));
 let mark=format!("states-marker.{wt}"); let before=row(mark.clone());
 let both=|what:&str|{
  assert_eq!(row(mark.clone()),before);
  for id in [&wt[..],side] {
   let read=Job::journal(id,Priority::Ledger,|_,ok|Ok((ok,Effect::Unchanged)));
   assert!(Request::new(read).wait(writer).unwrap(),"{what} {id}");
  }
  eprintln!("BOTH PROOFS AND MARKER: {what}");
 };
 let own=wt.clone();
 let setup=Job::new(wt.clone(),Priority::Edit,move |tx| {
   tx.execute("INSERT OR REPLACE INTO meta VALUES (?,?)",(format!("daemon-stopped:{own}"),r#"{"at":1,"tree":null}"#))?;
   tx.execute("INSERT OR REPLACE INTO meta VALUES (?,?)",(format!("command-hold:{own}"),r#"{"v":1,"entries":[{"token":"keep","since":1,"until":8000000000000,"command":"hi","wrapper":null,"child":null},{"token":"bad","until":1}]}"#))?;
   tx.execute("INSERT OR REPLACE INTO meta SELECT 'retries',json_array(json_object('testFile',json_object('project',project,'path',path),'key',key,'askedIn',worktree_id,'reason','environment','end',NULL)) FROM test_file_keys WHERE worktree_id=? LIMIT 1",[&own])?;
   Ok(())
 });
 Request::new(setup).wait(writer).unwrap();
 for id in [&wt[..],side] {Request::new(Job::journal(id,Priority::Ledger,|_,_|Ok(((),Effect::Verified)))).wait(writer).unwrap();}
 both("setup");
 crate::registration::remote::exercise_hold(owner);
 let h=row(format!("command-hold:{wt}"));assert!(h.contains("there")&&!h.contains("bad"));both("hold prune + place");
 super::super::retries::exercise_retry(owner,r.j.engine_mut());
 assert!(row("retries".into()).contains("claim"));both("retry CAS");
 let Slot::Closing(active,_)=r.slot else {panic!("fixture")};
 Tracker{owner:Slot::Running(active),..Default::default()}.stop(owner).unwrap();
 assert!(row(format!("checkpoint.{wt}")).contains("owed"));both("save checkpoint");
 let mut t=Tracker::default();t.load(owner).unwrap();assert!(t.debt.is_some());
 t.resume(owner,r.j.engine()).unwrap();assert!(t.owner.busy());
 t.owner.drain(owner).unwrap();assert_eq!(row(format!("checkpoint.{wt}")),"");both("consume checkpoint");
 struct Header;
 impl lifecycle::Seed for Header {
   type Data=();
   fn read(&self,_:&Transaction<'_>,_:&Key)->rusqlite::Result<(Facts,())>{Ok((Facts::new(1,squeal_hooks::Harness::ClaudeCode),()))}
   fn save(&self,_:&Transaction<'_>,_:&Opened,_:&())->rusqlite::Result<()>{Ok(())}
 }
 let life=lifecycle::Owner::new(&repo.scratch,&repo.writers,crate::context::forget);
 let k=Key::new(&wt,"first","main").unwrap();
 let missing=repo.read(|tx| k.absence(tx)).unwrap();
 for deny in [true,false] {
  let sides=lifecycle::Sides{code:None,lint:false,not_measured:vec![]};
  let res=life.first_stop(&repo.root,&k,&missing,1,"squeal",sides,&mut lifecycle::Offline,end(),|_| Ok((Header,move |_:&Transaction<'_>,_:&Header,_:&Opened,_:&(),_:&lifecycle::Lines| {
    if deny {Err(lifecycle::Lines::refused_answer())} else {Ok(())}
  })));
  if deny {assert!(res.is_err());assert!(repo.read(|tx|k.absence(tx)).is_some());both("first Stop savepoint refusal");continue;}
  let (opened,())=res.unwrap();both("accepted first Stop");
  assert!(life.expire(&repo.root,&opened.consumer,50_000_000,consumers::Cleanup::default(),&mut lifecycle::Offline,end()).unwrap());both("session expiry");
 }
 let s=settings(&repo.root);
 let git=hook_presence::Git{scratch:&repo.scratch,settings:&s};
 git.preflight(100_000,end(),|change|Request::new(change.job()).wait(writer)).unwrap();
 assert!(!row(format!("daemon-stopped:{wt}")).contains("null"));both("legacy mark");
}
''')
 sys.exit()
base=Path(tempfile.mkdtemp(dir=tmp)); a=base/'a'; b=base/'b'; home=base/'h'; rt=base/'r'; run=base/'t'
for x in [a,home,rt,run]:x.mkdir(mode=0o700)
env=dict(HOME=str(home),XDG_RUNTIME_DIR=str(rt),TMPDIR=str(run),PATH=os.environ['PATH'],LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',GIT_AUTHOR_NAME='test',GIT_AUTHOR_EMAIL='test@example.org',GIT_COMMITTER_NAME='test',GIT_COMMITTER_EMAIL='test@example.org')
old=tmp/'old/bin/squeal'; exe=ws/'rust/target/debug/squeal'; store=a/'.git/squeal/store.sqlite'; bundle=base/'ci.json.gz'
def call(tree,*args,ok=(0,),input=None):
 p=sp.run(args,cwd=tree,env=env,input=input,capture_output=True,text=True,timeout=100)
 s=p.stdout+' '+p.stderr
 print(tree.name,Path(args[0]).name,*args[1:4],p.returncode,s[:380].strip(),flush=True)
 if p.returncode not in ok:raise RuntimeError(s[-1200:])
 return s

def sql(q,*args):
 with contextlib.closing(sqlite3.connect(f'file:{store}?mode=ro',uri=True)) as db:return db.execute(q,args).fetchall()
def until(f,sec=70):
 end=time.monotonic()+sec
 while time.monotonic()<end:
  try:
   if f(): return
  except sqlite3.OperationalError:pass
  time.sleep(.04)
 raise AssertionError(str(f))
def hook(t,event,session=None):
 ev={'session-start':'SessionStart','user-prompt-submit':'UserPromptSubmit','stop':'Stop','post-tool-batch':'PostToolBatch','session-end':'SessionEnd'}[event]
 data=dict(cwd=str(t),session_id=session or 's'+t.name,hook_event_name=ev,source='startup',prompt='work',stop_hook_active=False,tool_calls=[dict(tool_name='Read',tool_use_id='t1',tool_input=dict(file_path=str(t/'m0.js')))])
 return call(t,exe,'hook','claude-code',event,input=json.dumps(data),ok=(0,2))
N=16
(a/'.gitignore').write_text('node_modules/\n')
(a/'package.json').write_text('{"type":"module","private":true}')
(a/'package-lock.json').write_text('{"lockfileVersion":3}')
(a/'squeal.config.json').write_text('{"baseline":{"onStart":"lookup-then-run-missing"},"lint":{"enabled":false},"coverage":{"enabled":false}}')
(a/'vitest.config.mjs').write_text('export default {test:{include:["*.test.mjs"],cache:false,maxWorkers:2}};\n')
for i in range(N):
 (a/f'm{i}.js').write_text('export default 0;\n')
 (a/f't{i}.test.mjs').write_text(f"import {{it,expect}} from 'vitest';import x from './m{i}.js';it('case{i}',async()=>{{if(x===7)await new Promise(r=>setTimeout(r,600));expect(x%2).toBe(0)}});\n")
for args in (['init','-q','-b','main'],['add','.'],['commit','-qm','base'],['worktree','add','-q','--detach',b]):call(a,'git',*args)
for tree in [a,b]:
 (tree/'node_modules').mkdir();(tree/'node_modules/vitest').symlink_to((ws/'node_modules/vitest').resolve())

def data(t=a):
 return sql("select c.test_path,s.outcome,k.key,k.pending from known_states s join checks c on s.check_id=c.id join worktrees w on s.worktree_id=w.id join test_file_keys k on w.id=k.worktree_id and c.test_path=k.path and k.project=c.project where c.kind='test' and s.validity='current' and w.root=?",str(t))
def compare(label,t=a):
 report=base/'report.json'
 call(t,'node','node_modules/vitest/vitest.mjs','run','--reporter=json','--no-isolate','--maxWorkers=1',f'--outputFile={report}',ok=(0,1))
 expected={Path(r['name']).name:('pass' if r['status']=='passed' else 'fail') for r in json.loads(report.read_text())['testResults']}
 assert len(expected)==N
 def ready():
  rows=data(t)
  return len(rows)==N and {path:o for path,o,key,p in rows if key and not p}==expected
 try:until(ready,45)
 except Exception:
  print('BAD',label,expected,[(path,o,p) for path,o,key,p in data(t)]);call(t,exe,'status','--full',ok=range(6));raise
 print('MATCH',label,len(expected),[k for k,v in expected.items() if v=='fail'])
def edit(n): (a/'m0.js').write_text('export default %d;\n'%n)
def race(n,f):
 gate=threading.Barrier(2);errs=[]
 def go():
  gate.wait()
  try:f()
  except Exception as e:errs.append(e)
 child=threading.Thread(target=go);child.start();gate.wait();edit(n);child.join();assert not errs,errs

time.sleep(3)
try:
 call(a,old,'--version');call(a,old,'start');compare('beta.257')
 call(a,old,'run','--all','--wait','60000');call(a,old,'export','--out',bundle);call(a,old,'stop');time.sleep(2)
 call(a,exe,'--version');call(a,exe,'start');call(b,exe,'start');compare('takeover');compare('peer',b)
 hook(a,'session-start');hook(b,'session-start');hook(b,'stop','missing-main')
 print('CONSUMERS',sql('select session_id from consumers'))
 race(1,lambda:hook(a,'user-prompt-submit'));compare('same-prompt')
 hook(a,'stop');hook(a,'post-tool-batch');hook(a,'post-tool-batch');compare('after Stop')
 race(2,lambda:hook(b,'user-prompt-submit'));compare('peer-prompt');hook(a,'post-tool-batch');hook(a,'post-tool-batch')
 call(a,exe,'run','--all','--force','--wait','60000');edit(7);compare('after full');hook(a,'post-tool-batch')
 call(a,exe,'retry','t0.test.mjs','--reason','environment',ok=range(5))
 try:until(lambda:sql("select 1 from meta where key='retries' and value like '%worktreeId%'"),10)
 except AssertionError:print('NO CLAIM')
 print('claimed',sql("select value from meta where key='retries'"));edit(4);compare('retry claim overtaken')
 call(a,exe,'import',bundle,ok=range(5));print('IMPORTS',sql('select count(*) from imports'));edit(5);compare('import');hook(a,'post-tool-batch')
 call(b,exe,'stop');call(a,exe,'stop');time.sleep(2);edit(6);call(a,exe,'start');compare('restart');hook(a,'user-prompt-submit')
 call(b,exe,'start');compare('peer restarted',b);call(b,exe,'stop');time.sleep(.4)
 race(9,lambda:call(a,'git','worktree','remove','--force',b));compare('peer removed');edit(8);compare('repair');print('integrity',sql('pragma integrity_check'))
finally:
 for tree in [b,a]:
  if tree.exists():call(tree,exe,'stop',ok=range(6))
