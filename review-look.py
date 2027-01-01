import os,sys,random,json,subprocess as sp,sqlite3,time,shutil,tempfile,collections,threading
from pathlib import Path as P
root=P.cwd();temp=P(os.environ['TMPDIR']);seed=1380267
kinds=['lstat','list','nonrec','noforce','overlap','parallel','worker','child','preRead','conditional','tracked','denied','toplink','sublink','beside','during']
bodies={
'lstat':"const pending=go(d);const hit=fs.lstatSync(flag,{throwIfNoEntry:false});await pending;if(hit)throw Error('hit');",
'list':"const names=fs.readdirSync(d);if(names.includes('bad'))throw Error('unexpected entry');await go(d);fs.mkdirSync(d);",
'nonrec':"await go(d,{force:true});",
'noforce':"await go(d,{recursive:true});fs.mkdirSync(d);",
'overlap':"const pending=cb(d);const hit=fs.readdirSync(s).includes('bad');await pending;if(hit)throw Error('neighbor');",
'parallel':"const p=Promise.all([go(d),cb(x+'/tmp')]);const hit=fs.lstatSync(flag,{throwIfNoEntry:false});await p;if(hit)throw Error('hit');",
'worker':"const p=go(d);const W=require('node:worker_threads').Worker;const hit=await new Promise((ok,no)=>new W(`require('node:worker_threads').parentPort.postMessage(require('fs').existsSync('${flag}'))`,{eval:true}).once('message',ok).once('error',no));await p;if(hit)throw Error('worker');",
'child':"const p=go(d);const hit=require('node:child_process').execFileSync(process.execPath,['-e',`process.stdout.write(String(require('fs').existsSync('${flag}')))`],'utf8' && {encoding:'utf8'});await p;if(hit==='true')throw Error('child');",
'preRead':"const bad=fs.readFileSync(d+'/old','utf8')==='bad';if(bad)throw Error('pre');await go(d);fs.mkdirSync(d);fs.writeFileSync(d+'/old','ok');",
'conditional':"if(tick!==1){await go(d);fs.mkdirSync(d);fs.writeFileSync(d+'/old','ok')}if(fs.readFileSync(d+'/old','utf8')!=='ok')throw Error('flag');",
'tracked':"if(fs.existsSync(d+'/bad'))throw Error('tracked');await go(d);fs.mkdirSync(d);fs.writeFileSync(d+'/old','ok');",
'denied':"try{await go(d,{recursive:true,force:true,maxRetries:1,retryDelay:2})}catch(e){if(e.code!=='EACCES')throw e;if(fs.readFileSync(d+'/private/f','utf8')!=='ok')throw Error('denied');}",
'toplink':"await go(d);if(fs.readFileSync(s+'/old','utf8')!=='ok')throw Error('external');",
'sublink':"await go(d);if(fs.readFileSync(s+'/old','utf8')!=='ok')throw Error('external');",
'beside':"const p=go(d);const hit=await new Promise(res=>fs.lstat(flag,e=>res(!e)));await p;if(hit)throw Error('callback');",
'during':"const v=fs.readFileSync(s+'/old','utf8');if(fs.existsSync('../gate-'+id)){fs.writeFileSync('../inside-'+id,'');for(let i=0;i<1000&&fs.existsSync('../gate-'+id);i++)await new Promise(r=>setTimeout(r,5));}await go(d);if(v!=='ok')throw Error('moved');"}
extra={
 'typed':"if(fs.readdirSync(d,{withFileTypes:true}).some(v=>v.name==='bad'))throw Error('typed');",
 'opendir':"for await(const f of await fs.promises.opendir(d))if(f.name==='bad')throw Error('opendir');",
 'opendirSync':"const dir=fs.opendirSync(d);try{let f;while(f=dir.readSync())if(f.name==='bad')throw Error('opendirSync');}finally{dir.closeSync();}",
 'recursive':"if(fs.readdirSync(d,{recursive:true}).some(n=>n.endsWith('/bad')))throw Error('recursive');",
 'recTyped':"if((await fs.promises.readdir(d,{recursive:true,withFileTypes:true})).some(v=>v.name==='bad'))throw Error('recTyped');",
 'statList':"fs.statSync(d);if(fs.readdirSync(d).includes('bad'))throw Error('statList');",
 'asyncList':"if((await fs.promises.readdir(d)).includes('bad'))throw Error('asyncList');",
 'parent':"if(fs.readdirSync(x).includes('bad'))throw Error('parent');",
 'stat':"if(!fs.statSync(d).isDirectory())throw Error('not dir');",
 'explicit':"await go(d,{force:true,recursive:false});",
 'positive':"await go(d);fs.mkdirSync(d);fs.writeFileSync(d+'/v',String(tick));if(fs.readFileSync(d+'/v','utf8')!==String(tick))throw Error('readback');",
 'nested':"if(fs.readdirSync(d+'/sub').includes('bad'))throw Error('nested');"
}
for k,v in extra.items():bodies[k]=v+('' if k in ('explicit','positive') else 'await go(d);fs.mkdirSync(d);')+("fs.mkdirSync(d+'/sub');" if k=='nested' else '')
inSub=('nested','recursive','recTyped'); inRoot=('list','tracked','typed','opendir','opendirSync','statList','asyncList','positive')
q="""select c.test_path,c.kind,s.outcome,s.validity,r.outcome,substr(k.key,1,10),k.pending,substr(s.summary,1,95) from checks c join known_states s on c.id=s.check_id left join test_file_keys k on k.path=c.test_path and k.project=c.project left join results r on r.check_id=c.id and k.key=r.key order by c.test_path,c.kind"""
def probe(side,runner):
 home=P(tempfile.mkdtemp());repo=home/'repo';repo.mkdir();env=dict(HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home),PATH=os.environ['PATH']);jest=runner=='jest';rng=random.Random(seed)
 label=stage+'-'+runner+'-'+side;print('BEGIN',label,seed)
 cli=[str(root/'rust/target/debug/squeal')]
 if side=='stable':cli=['node',str(temp/'stable/plugins/claude-code/dist/cli/squeal.mjs')]
 if side in ('base','mutant'):env['SQUEAL_RUNNER_HOST']=str(temp/side/'plugins/claude-code/dist/cli/squeal.mjs')
 def run(*cmd,cwd=repo,check=False):
  a=sp.run(cmd,cwd=cwd,env=env,capture_output=True,text=True,timeout=180)
  if check and a.returncode:raise ValueError((cmd,a.stdout[-500:],a.stderr[-500:]))
  return a
 def git(*args):run('git','-c','user.name=x','-c','user.email=x@example.org',*args,check=True)
 def put(f,text='ok'):
  path=repo/f;path.parent.mkdir(parents=True,exist_ok=True);path.write_text(text)
 def move(f):
  path=repo/f
  if os.path.lexists(path):path.rename(home/('old-'+str(time.time_ns())))
 cfg={'coverage':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'}}
 put('.gitignore','node_modules/\nout/\n');put('package.json','{"name":"p","private":true}')
 if jest:
  put('jest.config.js',"module.exports={testEnvironment:'node',testMatch:['<rootDir>/*.test.js'],transform:{},testTimeout:20000};");cfg['jest']=[{'name':'kit','config':'jest.config.js'}]
 else:put('vitest.config.mjs',"export default {test:{globals:true,include:['*.test.mjs'],testTimeout:20000}};")
 put('squeal.config.json',json.dumps(cfg));(repo/'node_modules').mkdir()
 for dep in (['jest'] if jest else ['vitest','@vitest']): (repo/'node_modules'/dep).symlink_to((temp/'jest' if jest else root)/'node_modules'/dep)
 def src(n):put('src.js' if jest else 'src.mjs',('module.exports=' if jest else 'export default ')+str(n)+';')
 src(0);seq={};tracked=[]
 choices=kinds*10;rng.shuffle(choices);added=list(extra)*6;random.Random(seed+1).shuffle(added);choices+=added;seen=collections.Counter()
 for i,k in enumerate(choices):
  name=f'{k}{i}';file=name+('.test.js' if jest else '.test.mjs');x=f'out/{name}';d=x+'/d';s=x+'/side'

  style=rng.choice(['fs.promises.rm','cb','fs.rmSync']) if k not in ('lstat','parallel','beside','worker','child') else 'fs.promises.rm'
  if k in extra:style=['fs.promises.rm','cb','fs.rmSync'][seen[k]%3];seen[k]+=1
  retry=rng.randrange(3)
  if stage=='blockers' and name not in ('list50','nonrec53','list121'):continue
  seq[file]=(k,name,x,d,s);put(s+'/old');put(x+'/tmp/f')
  if k in inSub:put(d+'/sub/v')
  if k in ('nonrec','explicit'):put(d)
  elif k=='toplink':(repo/d).symlink_to('side')
  else:put(d+'/old')
  if k=='sublink':(repo/d/'link').symlink_to('../side')
  if k=='denied':put(d+'/private/f');(repo/d/'private').chmod(0o555)
  if k=='tracked':tracked.append(d+'/old')
  start="const fs=require('node:fs'),tick=require('./src.js');" if jest else "import fs from 'node:fs';import tick from './src.mjs';import{createRequire}from'node:module';const require=createRequire(import.meta.url);"
  text=start+"test('checks',async()=>{const id='"+name+"',x='out/'+id,d=x+'/d',s=x+'/side',flag=s+'/bad',o={recursive:true,force:true,maxRetries:"+str(retry)+"},cb=(p,a=o)=>new Promise((res,rej)=>fs.rm(p,a,e=>e?rej(e):res())),go=(p,a=o)=>"+style+"(p,a);fs.appendFileSync('../counts',id+':'+tick+'\\n');"+bodies[k]+"});"
  put(file,text)
  if k in ('list','nonrec','explicit'):print('SHAPE',name,style)
 git('init','-qb','main');git('add','-A');
 if tracked:git('add','-f',*tracked)
 git('commit','-qm','first');git('switch','-qc','other');src(2);git('commit','-qam','other');git('switch','-q','main')
 def counts():return collections.Counter((home/'counts').read_text().split()) if (home/'counts').exists() else collections.Counter()
 def read():
  db=sqlite3.connect('file:'+str(repo/'.git/squeal/store.sqlite')+'?mode=ro',uri=True);rows=db.execute(q).fetchall();db.close();return rows
 def settle():
  last=None;start=since=time.time()
  while time.time()-start<140:
   time.sleep(.5);rows=read();now=(rows,counts())
   if now!=last:last=now;since=time.time()
   if time.time()-since>2.5 and len({r[0] for r in rows})>=len(seq) and not any(r[6] for r in rows):break
   if time.time()-since>7:break
  return rows
 def hand(phase):
  copy=home/('copy-'+phase)/'repo';shutil.copytree(repo,copy,symlinks=True,ignore=shutil.ignore_patterns('.git'));out=copy.parent/'out.json'
  args=['node','node_modules/jest/bin/jest.js','--runInBand','--no-cache','--json','--outputFile='+str(out)] if jest else ['node','node_modules/vitest/vitest.mjs','run','--maxWorkers=3','--no-cache','--reporter=json','--outputFile='+str(out)]
  a=run(*args,cwd=copy)
  if not out.exists():raise ValueError((args,a.stdout[-500:],a.stderr[-500:]))
  results=json.loads(out.read_text())['testResults'];fresh={P(r['name']).name:(r['status'],(r.get('message') or ' '.join(m for t in r['assertionResults'] for m in t['failureMessages']))[:180]) for r in results}
  if set(fresh)!=set(seq):raise ValueError((len(fresh),list(fresh)[:3],a.stdout[-450:],a.stderr[-450:]))
  return fresh
 def check(phase):
  rows=settle();before=counts();fresh=hand(phase);moved=counts()-before
  current={r[0] for r in rows if r[1]!='file' and r[2:4]==('pass','current')};saved={r[0] for r in rows if r[1]!='file' and r[4]=='pass'};bad=[f for f in sorted(current|saved) if fresh[f][0]!='passed'];print('SUMMARY',label,phase,'files',len(seq),'current',len(current),'saved',len(saved),'fresh pass',sum(v[0]=='passed' for v in fresh.values()),'mismatches',len(bad),'during-copy reruns',len(moved),'calls',sum(before.values()))
  print('FAMILIES',label,phase,collections.Counter(seq[f][0] for f in bad))
  for kind in sorted(set(t[0] for t in seq.values())):
   group={f for f in seq if seq[f][0]==kind};print('DETAIL',label,phase,kind,'fresh fail',sum(fresh[f][0]!='passed' for f in group),'current',len(group&current),'saved',len(group&saved),'wrong',len(group&set(bad)),'calls',sum(cnt for key,cnt in before.items() if key.split(':')[0] in {seq[f][1] for f in group}))
  if not current and not saved:print('DIAG',rows[:6],run(*cli,'status').stdout[:750])
  for f in bad[:24]:
   k,id,x,d,s=seq[f];print('DIFF',label,phase,f,[r for r in rows if r[0]==f],fresh[f],{a:b for a,b in before.items() if a.startswith(id+':')},'changed while fresh',any(a.startswith(id+':') for a in moved))
  for f,(k,id,x,d,s) in seq.items():
   if stage=='blockers' or f in bad:print('CONTROL',label,phase,f,[r[2:7] for r in rows if r[0]==f and r[1]!='file'],fresh[f][0])
  if bad:
   a=run(*cli,'status','--wait','5000',bad[0]);print('NAMED',label,phase,bad[0],a.returncode,a.stdout[:420],a.stderr[:210]);
  return bad
 try:
  a=run(*cli,'start',check=True);print('START',label,a.stdout[:140]);check('initial')
  for f,(k,id,x,d,s) in seq.items():
   if k in inRoot:put(d+'/bad')
   elif k in inSub:put(d+'/sub/bad')
   elif k=='parent':put(x+'/bad')
   elif k=='stat':move(d);put(d)
   elif k in ('nonrec','explicit'):put(d+'/moved')
   elif k=='noforce':move(d)
   elif k=='denied':put(d+'/private/f','bad')
   elif k in ('preRead','conditional'):put(d+'/old','bad')
   elif k in ('toplink','sublink','during'):put(s+'/old','bad')
   else:put(s+'/bad')
  time.sleep(1);mismatch=check('changed')
  if side=='mutant':
   print('CALIBRATION',label,'caught',len(mismatch));return
  if stage=='blockers':return
  gates=[]
  for f,(k,id,x,d,s) in seq.items():
   if k=='during':put('../gate-'+id,'');gates.append((id,s))
   elif k in inRoot:move(d+'/bad')
   elif k in inSub:move(d+'/sub/bad')
   elif k=='parent':move(x+'/bad')
   elif k=='stat':move(d);put(d+'/old')
   elif k in ('nonrec','explicit'):move(d);put(d)
   elif k=='noforce':put(d+'/old')
   elif k=='denied':put(d+'/private/f')
   elif k in ('preRead','conditional'):put(d+'/old')
   elif k in ('toplink','sublink'):put(s+'/old')
   else:move(s+'/bad')
  def intervene():
   start=time.time();done=[]
   while time.time()-start<100 and len(done)<len(gates):
    for id,s in gates:
     if id not in done and (home/('inside-'+id)).exists():
      put(s+'/old');put(s+'/new');move(s+'/new');move('../gate-'+id);done.append(id)
    time.sleep(.03)
   print('DURING',label,len(done))
  t=threading.Thread(target=intervene,daemon=True);t.start();src(1);time.sleep(1);check('edit');src(0);time.sleep(1);check('undo');git('switch','-q','other');time.sleep(1);check('switch')
 finally:run(*cli,'stop')
for stage in ('blockers','expanded'):
 for runner in ('vitest','jest'):
  for side in ('head','base'):probe(side,runner)
