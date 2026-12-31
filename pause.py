import os,subprocess as sp,signal,sqlite3,time,json
from pathlib import Path
root=Path(os.environ['TMPDIR'])/'idle'
root.mkdir(mode=0o700)
repo=root/'repo';repo.mkdir()
bin=Path(os.environ['TMPDIR'])/'bins'/os.environ['SIDE']/'squeal'
held=os.environ['HELD']=='yes'
def watches():
 count=0
 for f in Path(f'/proc/{p.pid}/fd').glob('*'):
  try: count+=int('inotify' in os.readlink(f))
  except FileNotFoundError:continue # transient fd closed after directory iteration
 return count
shim=root/'git';shim.write_text(f'''#!/bin/sh
case " $* " in *' status '*) date +%s.%N >> '{root}/scans';; esac
exec /usr/bin/git "$@"
''');shim.chmod(0o755)
env=dict(HOME=str(root),TMPDIR=str(root),XDG_RUNTIME_DIR=str(root),PATH=f"{root}:"+os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(Path.cwd()/'plugins/claude-code/dist/cli/squeal.mjs'))
def run(*args):return sp.run(args,cwd=repo,env=env,timeout=40,check=True)
run('git','init','-q')
(repo/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}],'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}))
(repo/'a.test.mjs').write_text("import test from 'node:test';import n from 'dep';test('works',()=>{if(n!==1)throw Error('wrong '+n)})")
(repo/'.gitignore').write_text('node_modules/\n')
lib=root/'dep';lib.mkdir(); (lib/'package.json').write_text('{"name":"dep","version":"1.0.0","type":"module"}')
source=lib/'index.js';source.write_text('export default 1;');(repo/'node_modules').mkdir();(repo/'node_modules/dep').symlink_to('../../dep');(repo/'node_modules/.package-lock.json').write_text('{"packages":{"../dep":{"version":"1.0.0"},"node_modules/dep":{"resolved":"../dep","link":true}}}')
run('git','add','.');run('git','-c','user.name=t','-c','user.email=t@example.org','commit','-qm','initial')
def facts():
 with sqlite3.connect(f'file:{repo}/.git/squeal/store.sqlite?mode=ro',uri=True) as db:
  return db.execute('select outcome,revision from results order by recorded_at').fetchall()
def scans():
 return [round(float(s)-start,2) for s in (root/'scans').read_text().split()] if (root/'scans').exists() else []
start=time.time();p=sp.Popen([bin,'daemon','.'],cwd=repo,env=env)
try:
 time.sleep(2);assert p.poll() is None
 run(bin,'start');run(bin,'status','--wait','20000','a.test.mjs');print('INITIAL',facts(),scans());assert ('pass',0) in facts() or any(v=='pass' for v,_ in facts())
 if held:
  h=sp.run([bin,'hook','codex','session-start'],cwd=repo,env={**env,'SQUEAL_HOOK_DEBUG':'1'},input=json.dumps(dict(cwd=str(repo),session_id='session',hook_event_name='SessionStart',source='startup')),text=True,timeout=30);print('SESSION',h.returncode)
 print('WATCH BEFORE',watches());time.sleep(458);print('BEFORE STOP',facts(),scans());assert p.poll() is None
 p.send_signal(signal.SIGSTOP);a=time.monotonic();time.sleep(0.1);print('STOP STATE',Path(f'/proc/{p.pid}/status').read_text().split('State:')[1].splitlines()[0]);source.write_text('export default 222;');direct=sp.run(['node','a.test.mjs'],cwd=repo,env=env);assert direct.returncode==1
 time.sleep(305);print('STOPPED',time.monotonic()-a,facts(),scans());print('RESUME at',time.time()-start);p.send_signal(signal.SIGCONT);b=time.monotonic()
 for n in (1,4,26):
  time.sleep(n);print('AFTER CONT',time.monotonic()-b,facts(),scans(),p.poll());
  if any(v=='fail' for v,_ in facts()):break
 print('FINAL',facts(),scans(),watches());before=any(v=='fail' for v,_ in facts());run(bin,'status','--full');print('AFTER STATUS',facts(),scans(),watches())
 if held:assert p.poll() is None and before
finally:
 if p.poll() is None:
  p.send_signal(signal.SIGCONT);p.terminate();p.wait(timeout=15)
