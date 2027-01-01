import json, os, sys, shutil, time, uuid, traceback, sqlite3, contextlib, collections, subprocess as sp
from pathlib import Path
kind,place,case=sys.argv[1:]
T=Path(os.environ['TMPDIR']); B=T/(kind[0]+place[-1]+case[0]); H=B/'h'; P=B/'p'; W=B/'w'; log=B/'events'; SQ=T/kind/'bin/squeal'; session=str(uuid.uuid4()); start=time.time()
for d in (P,H/'there',H/'.config/squeal',B/'t',B/'r'): d.mkdir(parents=True)
(B/'r').chmod(0o700);log.write_text('')
def say(*args):print('OBS',kind,place,case,round(time.time()-start,2),*args,flush=True)
node=shutil.which('node');pnpm=shutil.which('pnpm')
env=dict(HOME=str(H),PATH=f'{H}:{Path(node).parent}:{Path(pnpm).parent}:/usr/bin:/bin',TMPDIR=str(B/'t'), XDG_RUNTIME_DIR=str(B/'r'),LANG='C.UTF-8',GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1',**{f'GIT_{a}_{b}':'test@example.org' for a in ('AUTHOR','COMMITTER') for b in ('NAME','EMAIL')})
def run(*args,root=P,data=None,show=False,timeout=80):
 p=sp.run(args,cwd=root,env=dict(env,CLAUDE_PROJECT_DIR=str(root)),input=data,text=True,capture_output=True,timeout=timeout)
 out=(p.stdout+' '+p.stderr).strip()
 if show or p.returncode:say('CMD',*args[1:],p.returncode,out[:1800])
 return p.stdout

def hook(label,first=False):
 event,name=('SessionStart','session-start') if first else ('PostToolBatch','post-tool-batch')
 args=[SQ,'hook','claude-code',name] if kind!='stable' else [node,'--disable-warning=ExperimentalWarning',T/kind/'dist'/f'{name}.mjs']
 data=dict(cwd=str(P),session_id=session,transcript_path=str(B/'s.jsonl'),permission_mode='default',hook_event_name=event)
 if first:data['source']='startup'
 else:data['tool_calls']=[dict(tool_name='Read',tool_input={'file_path':str(P/'src.mjs')},tool_use_id=str(uuid.uuid4()),tool_output='ok',tool_output_error=False)]
 s=run(*args,data=json.dumps(data))
 if s.strip():
  try: s=json.loads(s)['hookSpecificOutput']['additionalContext']
  except Exception:pass
  say('HOOK',label,json.dumps(s)[:5000])

def put(p,text,root=P):
 f=root/p; f.parent.mkdir(exist_ok=True,parents=True); f.write_text(text)

def conf():
 if not (P/'.gitignore').exists():put('.gitignore','node_modules\nout\n')
 put('package.json',json.dumps(dict(name='app',type='module',private=True,packageManager=os.environ['PNPM'],devDependencies=dict(vitest='5.0.3'))))
 put('squeal.config.json',json.dumps(dict(baseline=dict(onStart='lookup-only'),nodeTest=[dict(name='nt',include=['nt/*.test.mjs'])])))
 put('vitest.config.mjs',"export default {test:{include:['vt/*.test.mjs'],testTimeout:15000}};\n")
 if place=='loop':
  (H/'ssh').write_text('#!/bin/sh\nset -eu\nHOME="${0%/*}/there"\nexport HOME\ncd "$HOME"\nfor cmd; do :; done\nexec sh -c "$cmd"\n');(H/'ssh').chmod(0o755)
  (H/'.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(P):dict(target='fake',runners='all',lanes='all',start='eager',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))})))
 run('pnpm','install','--no-frozen-lockfile','--ignore-scripts',show=True);run('git','init','-qb','main');run('git','add','-A');run('git','commit','-qm','initial');time.sleep(2)
 say('BIN',run(SQ,'--version').strip());run(SQ,'start',show=True);time.sleep(8);hook('open',True)

def rows():return log.read_text().splitlines()
def events():return [json.loads(r) for r in rows() if r]
lastid=0;laststart=0

def stats(label,status=True):
 global lastid,laststart
 try:
  with contextlib.closing(sqlite3.connect(f'file:{P}/.git/squeal/store.sqlite?mode=ro',uri=True)) as db:
   q=lambda s:db.execute(s).fetchall()
   news=q(f'select t.id,test_path,full_name,t.kind,t.revision from transitions t join checks c on t.check_id=c.id where t.id>{lastid} order by t.id')
   if news:lastid=news[-1][0]
   current=q("select test_path,full_name,outcome,validity,observed_at,substr(summary,1,65) from known_states k join checks c on k.check_id=c.id order by 1,2")
   saved=q(f"select test_path,full_name,outcome,revision from results k join checks c on k.check_id=c.id where k.recorded_at>{laststart} order by 4,1,2")
   laststart=q('select coalesce(max(recorded_at),0) from results')[0][0]
   say('SQL',label,'news',news,'saved',saved,'known',current)
   if case=='mixed':say('RUNS',label,q('select revision,end_state,json_array_length(test_files) from runs order by started_at desc limit 8'))
 except Exception as e:say('SQL error',e)
 if status:
  s=run(SQ,'status','vt','nt','--json');
  try:s=[(x.get('path'),x.get('verdict')) for x in json.loads(s)['selection']['testFiles']]
  except Exception:s=s[:550]
  say('STATUS',label,s)

def text(suite,name,body,extra=''):
 mod='vitest' if suite=='vt' else 'node:test'
 x=f'''import {{test}} from '{mod}';import fs from 'node:fs'; import {{execFileSync}} from 'node:child_process';
 const dir='out/{suite}-{name}', id='{suite}-{name}';
 const mark=(...a)=>fs.appendFileSync('{log}',JSON.stringify([id,Date.now(),process.cwd(),...a])+'\\n');
 const delay=ms=>new Promise(r=>setTimeout(r,ms));
 function shot(){{fs.mkdirSync(dir,{{recursive:true}});fs.readdirSync(dir);const p=dir+'/shot'+process.hrtime.bigint();fs.writeFileSync(p,'x');fs.readFileSync(p)}}
 '''+body+'\n'+extra+'\n';put(f'{suite}/{name}.test.mjs',x);put(f'out/{suite}-{name}/old','old')

def watch(label,secs,first=0):
 t=time.time(); n=0
 while time.time()-t<secs:
  hook(label);n+=1;time.sleep(.65 if kind!='stable' else .85)
 hook(label); hook(label);say('CHECK',label,'calls',n+2,'events',[(r[0],r[3:]) for r in events()[first:]])
 stats(label)

def mixed():
 def flag(i):put('src.mjs',f'export const mode={i};\n')
 flag(0)
 for suite in ['vt','nt']:
  text(suite,'blend',"""import {mode} from '../src.mjs';
 const bad=[1,3,4,5,7].includes(mode);
 test('primary',async()=>{mark('begin',mode);if(bad){shot();await delay(400);mark('done',mode)}if([1,3,4,7].includes(mode))throw Error('RED-A')});
 test('sibling',()=>{if([4,5].includes(mode))throw Error('RED-B')});
 if(mode!==1&&mode!==3)test('sometimes',()=>{if(mode===5)throw Error('RED-C')});
 (mode===1||mode===3?test.skip:test)('skippable',()=>{if(mode===5)throw Error('RED-D')});
 test('always',()=>{});""")
  text(suite,'control',"import {mode} from '../src.mjs';test('independent',()=>{mark('green',mode)});")
 conf();run(SQ,'run','--all','--wait','20000',show=True);watch('baseline',4)
 for phase in range(1,9):
  n=len(events());flag(phase);watch('edit'+str(phase),10 if place=='loop' else 8,n)
  s=run(SQ,'status','vt/blend.test.mjs'); say('ONE',phase,json.dumps(s)[:2200]);
  if phase in (1,2,4,5,6):
   say('WHY',phase,json.dumps(run(SQ,'why','vt/blend.test.mjs > sibling'))[:1200])
  if phase in (1,2):
   say('PHASE',phase,'named verdicts')
   run(SQ,'status','vt/blend.test.mjs',show=True)
   run(SQ,'status','--wait','7000','vt/blend.test.mjs',show=True)
   run(SQ,'run','tests','vt/blend.test.mjs','--wait','10000',show=True)
   run(SQ,'status','vt/blend.test.mjs',show=True)
   hook('asked'+str(phase));stats('asked'+str(phase))
  if phase==3:
   n=len(events());run(SQ,'stop',show=True);run(SQ,'start',show=True);watch('restart',10,n)
 with contextlib.closing(sqlite3.connect(f'file:{P}/.git/squeal/store.sqlite?mode=ro',uri=True)) as db:
  say('INTEGRITY',db.execute('pragma quick_check').fetchall(),db.execute('pragma foreign_key_check').fetchall())
try:mixed()
finally:run(SQ,'stop',show=True)
