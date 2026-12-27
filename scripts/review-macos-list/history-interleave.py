"""One GitHub macOS runner, paired prebuilt test images, exactly100 interleaved rounds each."""
import json,os,pathlib,re,signal,subprocess,time
root=pathlib.Path.cwd();out=root/'review-history-interleave';out.mkdir()
assert os.environ.get('GITHUB_ACTIONS')=='true' and os.environ.get('RUNNER_OS')=='macOS'
head='c3dc0f9a710bfdb22d4ed5c24d4a447c9d1d331b';base='07755cbf39c8f8811c896975a275228c2e1066b0'
assert subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()==head
subprocess.run(['git','fetch','--depth=1','origin',base],check=True)
name='registration::far_failure::the_old_text_ends_a_far_failure_without_a_run'
watch=root/'rust/crates/squeal-watch/src/fsevents.rs';test=root/'rust/crates/squeal-daemon/tests/registration/far_failure.rs'
writer=root/'rust/crates/squeal-engine/src/assembly/writer.rs';launch=root/'rust/crates/squeal-engine/src/assembly/run/launch.rs'
original={p:p.read_text() for p in (watch,test,writer,launch)}
env=dict(os.environ,SQUEAL_REVIEW_HISTORY_TRACE='1',CARGO_TERM_COLOR='never',GIT_NO_REPLACE_OBJECTS='1')
def change(p,a,b):
 s=p.read_text();assert s.count(a)==1,(str(p),a,s.count(a));p.write_text(s.replace(a,b))
def run(cmd,path,timeout):
 t=time.monotonic()
 with path.open('w') as f:
  p=subprocess.Popen(cmd,cwd=root/'rust',env=env,stdout=f,stderr=subprocess.STDOUT,start_new_session=True)
  try:c=p.wait(timeout=timeout);timed=False
  except subprocess.TimeoutExpired:os.killpg(p.pid,signal.SIGKILL);p.wait();c=None;timed=True
 return dict(code=c,timed=timed,seconds=round(time.monotonic()-t,3))
trace=r'''
fn review_trace(repo: &Repo, stage: &str) {
    eprintln!("HISTORY_STAGE {stage}");
    repo.read(|tx| {
        for sql in [
            "SELECT id,revision,test_files,started_at,ended_at,end_state FROM runs ORDER BY rowid",
            "SELECT project,path,key,revision,pending FROM test_file_keys ORDER BY project,path",
            "SELECT c.test_path,c.full_name,s.outcome,s.validity,s.pending_phase,s.summary FROM known_states s JOIN checks c ON c.id=s.check_id ORDER BY c.test_path,c.full_name",
            "SELECT key,value FROM meta WHERE key LIKE 'dev.results.%' ORDER BY key",
        ] {
            let mut query = tx.prepare(sql)?;
            let columns = query.column_count();
            let rows = query.query_map([], |r| {
                (0..columns).map(|i| r.get_ref(i).map(|v| format!("{v:?}"))).collect::<rusqlite::Result<Vec<_>>>()
            })?;
            for row in rows { eprintln!("HISTORY_STORE {stage} {sql} {:?}",row?); }
        }
        Ok(())
    });
}
'''
rows=[];builds=[];bins={}
try:
 test.write_text(original[test]+trace)
 change(test,'fn write(repo: &Repo, text: &str) {','fn write(repo: &Repo, text: &str) {\n    eprintln!("HISTORY_WRITE {text}");')
 change(test,'    let ran = runs(&repo);','    let ran = runs(&repo);\n    review_trace(&repo, "initial-broken");')
 change(test,'        if restart {','        eprintln!("HISTORY_RESTART {restart}");\n        review_trace(&repo, "before-restart");\n        if restart {')
 change(test,'            h = pool.start(settings(&repo.root)).unwrap();','            h = pool.start(settings(&repo.root)).unwrap();\n            review_trace(&repo, "after-restart");')
 change(test,'        wait(|| state(&h) == (true, vec![]));','        wait(|| state(&h) == (true, vec![]));\n        review_trace(&repo, "restored-pass");')
 change(test,'        assert_eq!(runs(&repo), ran, "restart {restart}");','        review_trace(&repo, "restored-failure");\n        assert_eq!(runs(&repo), ran, "restart {restart}");')
 change(writer,'        let numbered = rev.number().is_some();','        eprintln!("HISTORY_ACCEPT force={} changed={} withdrawals={} revision={:?} paths={:?}", batch.force_withdrawal, changed, self.withdrawals, rev.number(), rev.changes().iter().map(|c| c.path).collect::<Vec<_>>());\n        let numbered = rev.number().is_some();')
 change(writer,'    pub(super) fn note_withdrawal(&mut self) -> io::Result<()> {','    pub(super) fn note_withdrawal(&mut self) -> io::Result<()> {\n        eprintln!("HISTORY_WITHDRAW before={}", self.withdrawals);')
 change(launch,'            let key = self.inventory.key(&self.ledger, &file);','            let key = self.inventory.key(&self.ledger, &file);\n            eprintln!("HISTORY_SELECT run={} tier={:?} file={:?} key={} withdrawals={}", run, tier.kind, file, key, self.withdrawals);')
 for leg,sha in [('base',base),('head',head)]:
  watch.write_text(subprocess.check_output(['git','show',sha+':rust/crates/squeal-watch/src/fsevents.rs'],text=True))
  change(watch,'            feed.hint(feed.now, &path);','            eprintln!("HISTORY_NATIVE {}",path.display());\n            feed.hint(feed.now, &path);')
  cmd=['cargo','test','--locked','-j','2','-p','squeal-daemon','--features','dev-harness','--test','store_and_engine','--no-run','--message-format=json']
  b=run(cmd,out/f'{leg}-build.log',1800);builds.append(dict(leg=leg,**b));assert b['code']==0,builds
  artifacts=[]
  for line in (out/f'{leg}-build.log').read_text().splitlines():
   try:v=json.loads(line)
   except ValueError:continue
   if v.get('reason')=='compiler-artifact' and v.get('target',{}).get('name')=='store_and_engine' and v.get('executable'):artifacts.append(v['executable'])
  assert len(artifacts)==1,artifacts
  p=out/f'{leg}-test-image';p.write_bytes(pathlib.Path(artifacts[0]).read_bytes());p.chmod(0o755);bins[leg]=p
 # Same scratch root, instrumentation, built bridge and machine. No Cargo rebuild between trials.
 for n in range(1,101):
  for leg in (('base','head') if n%2 else ('head','base')):
   log=out/f'{leg}-{n:03d}.log';r=run([str(bins[leg]),name,'--exact','--ignored','--nocapture','--test-threads=1'],log,180)
   text=log.read_text();executed=bool(re.search(r'^running 1 test$',text,re.M));passed=r['code']==0 and 'test result: ok. 1 passed; 0 failed;' in text
   row=dict(leg=leg,round=n,executed=int(executed),passed=passed,**r);rows.append(row);print(json.dumps(row),flush=True);(out/'rows.json').write_text(json.dumps(rows,indent=2))
finally:
 for p,s in original.items():p.write_text(s)
 (out/'builds.json').write_text(json.dumps(builds,indent=2));(out/'sources.json').write_text(json.dumps(dict(base=base,head=head,instrumented=True,interleave='odd base-head; even head-base',instrumentation='DB snapshots at existing boundaries; watcher paths, withdrawal/accept/selection traces; no additional owner requests'),indent=2))
summary={leg:dict(attempted=sum(r['leg']==leg for r in rows),executed=sum(r['executed'] for r in rows if r['leg']==leg),passed=sum(r['passed'] for r in rows if r['leg']==leg)) for leg in ('base','head')}
(out/'summary.json').write_text(json.dumps(summary,indent=2));print(json.dumps(summary))
raise SystemExit(any(v['attempted']!=100 or v['passed']!=100 for v in summary.values()))
