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
 if show or p.returncode:say('CMD',*args[1:],p.returncode,out[-470:])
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
  say('HOOK',label,json.dumps(s)[:2300])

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
   if case=='story':say('RUNS',label,q('select revision,end_state,json_array_length(test_files) from runs order by started_at desc limit 8'))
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

def story():
 def flag(i):put('src.mjs',f'export const mode={i};\n')
 flag(0)
 for suite in ['vt','nt']:
  text(suite,'story',"""import {mode} from '../src.mjs';
 test('primary',async()=>{mark('begin',mode);if(mode%2){shot();await delay(400);mark('done',mode);throw Error('RED-'+mode)} });
 test('sibling',()=>{});""")
  text(suite,'other',"import {mode} from '../src.mjs';test('independent',()=>{mark('green',mode)});")
 conf();run(SQ,'run','--all','--wait','20000',show=True);watch('baseline',5)
 for phase in [1,2,3]:
  n=len(events());flag(phase);watch('edit'+str(phase),14 if place=='loop' else 10,n)
  if phase==1:
   t=time.time();n=len(events())
   for bound in (30,60,120,155):
    time.sleep(max(0,bound-time.time()+t));say('IDLE',bound,[(r[0],round(r[1]/1000-t,1),r[3:]) for r in events()[n:]]);hook('idle'+str(bound));stats('idle'+str(bound),False)
 if place=='loop':return
 run('git','worktree','add','-q','-b','branch',W);shutil.copytree(P/'node_modules',W/'node_modules',symlinks=True);shutil.copytree(P/'out',W/'out');shutil.copyfile(P/'src.mjs',W/'src.mjs');n=len(events());run(SQ,'start',root=W,show=True);time.sleep(4);run(SQ,'run','vt/story.test.mjs','--wait','10000',root=W,show=True);time.sleep(4);say('PEER',[(r[0],r[2]==str(W),r[3:]) for r in events()[n:]]);run(SQ,'stop',root=W,show=True)
 n=len(events());run(SQ,'retry','vt/story.test.mjs','--reason','environment',show=True);watch('retry',5,n)
 n=len(events());run(SQ,'run','nt/story.test.mjs','--wait','10000',show=True);watch('run',4,n)
 n=len(events());run(SQ,'stop',show=True);run(SQ,'start',show=True);watch('restart',9,n)
 n=len(events());(P/'nt/story.test.mjs').unlink();(P/'vt/story.test.mjs').rename(P/'vt/renamed.test.mjs');watch('delete+rename',9,n)
 n=len(events());flag(4);watch('fix',7,n)

def gate():
 cases=['source','outside','same','pass','module','dynamic','fs','child','mixed','late','rule','aba','nested','exclude'] if place=='local' else ['source','same','pass','mixed']
 cases=os.environ['CASES'].split(',')
 for ci,name in enumerate(cases):
  for suite in ['vt','nt']:
   dir=f'out/{suite}-{name}'; src=f'{suite}-{name}.mjs';put(src,'export const mode=0;\n')
   path=dir+'/flag' if name!='outside' else f'out/{suite}-separate/flag';val='good' if name=='pass' else 'bad'; put(path,val)
   gen=dir+'/generated.mjs';put(gen,"export const value='bad';\n")
   if name=='nested':
    run('git','init','-qb','work',root=P/dir)
   intro=f"import {{mode}} from '../{src}';\n";read=f"fs.readFileSync('{path}','utf8')"
   if name=='source':read="mode===1?'bad':'good'"
   if name=='module':intro+=f"import {{value}} from '../{gen}';\n";read='value'
   if name=='dynamic':read="(await import(/* @vite-ignore */ '../'+dir+'/generated.mjs')).value"
   if name=='fs':read="fs.readFileSync(dir+'/generated.mjs','utf8').includes('bad')?'bad':'good'"
   if name=='child':read="execFileSync(process.execPath,['-e',`import('./${dir}/generated.mjs').then(m=>process.stdout.write(m.value))`],{encoding:'utf8'})"
   setup=''
   if place=='loop' and name!='source':setup=f"fs.mkdirSync(dir,{{recursive:true}});if(!fs.existsSync('{path}'))fs.writeFileSync('{path}','{val}');"
   warm='true' if name in ['dynamic','child'] else 'false'
   body=intro+f"""test('signal',async()=>{{
    if(mode===0 && {warm})return;
    {setup}
    const val={read};
    if(mode===0){{if('{name}'==='mixed')throw Error('A-FAIL');return}}
    if(val==='bad' || '{name}'==='pass' || '{name}'==='mixed')shot();
    mark('read',val,mode); await delay('{name}'==='late'?300:2100);mark('end',val,mode);
    if('{name}'==='mixed'){{if(val==='good')throw Error('A-FAIL');return}}
    if(val==='bad')throw Error('OLD-'+id);
   }});"""
   if name=='aba':
    body=intro+f"""test('signal',async()=>{{
     if(mode===0){{fs.readFileSync('{path}');throw Error('ALWAYS-RED')}}
     mark('waiting');await delay(350);const val={read};mark('read',val);await delay(350);shot();mark('end',val);
     if(val!=='good')throw Error('ALWAYS-RED');
    }});test('other',()=>{{if(mode)throw Error('ALSO-RED')}});"""
   if name=='mixed':body+="test('other',()=>{if(mode===1)throw Error('B-FAIL')});"
   text(suite,name,body)
 if place=='local':
  (B/'excludes').write_text('/out/*-exclude/\n')
  # The baseline has both external and internal ignore rules.
  run('git','init','-qb','main');run('git','config','core.excludesFile',str(B/'excludes'))
  put('.gitignore','node_modules\n'+''.join('/out/'+d.name+'/\n' for d in (P/'out').iterdir() if not d.name.endswith('-exclude')))
 conf();run(SQ,'run','--all','--wait','30000',show=True);time.sleep(5);hook('baseline');stats('baseline');
 for name in cases:
  n=len(events()); begin=time.time();todo={'vt','nt'}
  for suite in todo:put(f'{suite}-{name}.mjs','export const mode=1;\n')
  if name=='aba':
   handled=n
   while time.time()-begin<11:
    for r in events()[handled:]:
     handled+=1
     if not r[0].endswith('-aba') or r[3]=='end':continue
     put('out/'+r[0]+'/flag','good' if r[3]=='waiting' else 'bad');say('ABA',r[0],r[3:],int(time.time()*1000)-r[1]);todo.discard(r[0][:2])
    time.sleep(.018)
  while todo and time.time()-begin<23:
   for r in events()[n:]:
    suite=r[0][:2];dir='out/'+r[0];target=Path(r[2]);
    if suite not in todo or r[0]!=f'{suite}-{name}' or r[3]!=('end' if name=='late' else 'read'):continue
    assert target.is_relative_to(B),target
    if name=='rule':put('.gitignore',(P/'.gitignore').read_text().replace('/'+dir+'/\n',''))
    if name=='exclude':(B/'excludes').write_text('')
    if name=='source':put(f'{suite}-{name}.mjs','export const mode=2;\n')
    elif name in ['module','dynamic','fs','child']:put(dir+'/generated.mjs',"export const value='good';\n",target)
    else:put(dir+'/flag' if name!='outside' else f'out/{suite}-separate/flag','bad' if name=='pass' else 'good',target)
    say('EDIT',name,suite,r[3:],int(time.time()*1000)-r[1],target==P);todo.remove(suite)
   time.sleep(.025)
  if todo:say('NO MARK',name,todo)
  watch(name,12 if place=='loop' else 9,n)
 say('TRACES',[(r[0],r[1],r[3:]) for r in events()]);say('FULL',run(SQ,'status','--full')[:3200])
try:
 (story if case=='story' else gate)()
finally:
 run(SQ,'stop',show=True)
