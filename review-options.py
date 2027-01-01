import os,sys,random,json,subprocess as sp,sqlite3,time,shutil,tempfile,collections,threading
from pathlib import Path as P
root=P.cwd();temp=P(os.environ['TMPDIR']);seed=1380267
forms=['fs.promises.rm','cb','fs.rmSync']
reads={
 'stat':"!!fs.statSync(b,{throwIfNoEntry:false})",
 'exists':"fs.existsSync(b)",
 'access':"succeeds(()=>fs.accessSync(b))",
 'realpath':"succeeds(()=>fs.realpathSync(b))",
 'open':"succeeds(()=>fs.closeSync(fs.openSync(b,'r')))",
 'watch':"succeeds(()=>fs.watch(b,()=>{}).close())",
 'glob':"fs.globSync(d+'/*').includes(b)",
 'symlink':"fs.readdirSync(x+'/link').includes('bad')",
 'dot':"fs.readdirSync(x+'/./side/../d').includes('bad')",
 'slash':"fs.readdirSync(d+'/').includes('bad')",
 'url':"fs.readdirSync(require('node:url').pathToFileURL(d)).includes('bad')",
 'buffer':"fs.readdirSync(Buffer.from(d)).includes('bad')",
 'parentRecursive':"fs.readdirSync('out/'+id,{recursive:true}).includes('d/bad')",
 'beforeAll':"found",
 'module':"found",
 'setup':"globalThis.found!==false",
 'ls':"require('node:child_process').execFileSync('/bin/ls',[d],{encoding:'utf8'}).split('\\n').includes('bad')",
 'child':"require('node:child_process').execFileSync(process.execPath,['-e',`process.stdout.write(String(require('fs').readdirSync('${d}').includes('bad')))`],{encoding:'utf8'})==='true'",
 'worker':"await new Promise((ok,no)=>new (require('node:worker_threads').Worker)(`require('node:worker_threads').parentPort.postMessage(require('fs').readdirSync('${d}').includes('bad'))`,{eval:true}).once('message',ok).once('error',no))",
}
rootReads={
 'folderStat':"!fs.statSync(d,{throwIfNoEntry:false})",
 'folderExists':"!fs.existsSync(d)",
 'folderAccess':"!succeeds(()=>fs.accessSync(d))",
 'folderRealpath':"!succeeds(()=>fs.realpathSync(d))",
 'folderOpen':"!succeeds(()=>fs.closeSync(fs.openSync(d,'r')))",
 'folderWatch':"!succeeds(()=>fs.watch(d,()=>{}).close())",
 'folderGlob':"!fs.globSync(x+'/*').includes(d)",
 'mkdirExisting':"fs.mkdirSync(d,{recursive:true})!==undefined",
}
normal='await go(d);fs.mkdirSync(d);'
bodies={k:'if('+v+")throw Error('"+k+"');"+normal for k,v in (reads|rootReads).items()}
for k in list(reads)[:12]:bodies[k+'Beside']='const pending=go(d);const hit='+reads[k]+";await pending;fs.mkdirSync(d);if(hit)throw Error('"+k+" beside');"
for k in ['force','recursive','maxRetries']:
 bodies[k+'Getter']="let found=false;await go(d,{recursive:true,force:true,get "+k+"(){found=fs.readdirSync(d).includes('bad');return "+('0' if k=='maxRetries' else 'true')+";}});fs.mkdirSync(d);if(found)throw Error('getter');"
bodies.update({
 'mkdirList':"fs.mkdirSync(d,{recursive:true});if(fs.readdirSync(d).includes('bad'))throw Error('existing');"+normal,
 'madeAfter':"if(fs.readdirSync(d).includes('bad'))throw Error('before');"+normal+normal,
 'madeAfterParent':"if(fs.readdirSync(x).includes('bad'))throw Error('before');"+normal+normal,
 'madeAfterMissing':"if(fs.existsSync(d))throw Error('exists');fs.mkdirSync(d);await go(d);",
 'madeAfterSub':"if(fs.readdirSync(d).includes('bad'))throw Error('before');fs.mkdirSync(d+'/sub',{recursive:true});"+normal,
 'forceOnly':"await go(d,{force:true});",
 'notEnumerable':"await go(d,Object.defineProperty({force:true},'recursive',{value:true}));",
 'forceOption':"await go(d,{recursive:true,get force(){return true}});fs.mkdirSync(d);",
 'recursiveOption':"await go(d,{force:true,get recursive(){return false}});",
})
bodies.update({
 'classGetter':"class Opt{force=true;get recursive(){throw Error('inherited getter read')}}await go(d,new Opt());",
 'protoProxy':"const proto=new Proxy({recursive:true},{getPrototypeOf(){throw Error('prototype trap')},getOwnPropertyDescriptor(){throw Error('descriptor trap')}});await go(d,{__proto__:proto,force:true});",
 'vmOption':"const opts=require('node:vm').runInNewContext(`Object.defineProperty(Object.prototype,'recursive',{get(){throw Error('foreign getter read')},enumerable:true});({force:true})`);await go(d,opts);",
})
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
  put('jest.config.js',"module.exports={testEnvironment:'node',testMatch:['<rootDir>/*.test.js'],transform:{},setupFilesAfterEnv:['<rootDir>/setup.js'],testTimeout:20000};");cfg['jest']=[{'name':'kit','config':'jest.config.js'}]
 else:put('vitest.config.mjs',"export default {test:{globals:true,setupFiles:['./setup.mjs'],include:['*.test.mjs'],testTimeout:20000}};")
 put('squeal.config.json',json.dumps(cfg));(repo/'node_modules').mkdir()
 for dep in (['jest'] if jest else ['vitest','@vitest']): (repo/'node_modules'/dep).symlink_to((temp/'jest' if jest else root)/'node_modules'/dep)
 def src(n):put('src.js' if jest else 'src.mjs',('module.exports=' if jest else 'export default ')+str(n)+';')
 src(0);seq={};tracked=[]
 setup=("const fs=require('node:fs');" if jest else "import fs from 'node:fs';")+"const at=(expect.getState().testPath||globalThis.__vitest_worker__?.filepath||'unknown').split('/').pop().split('.')[0];if(at.startsWith('setup'))globalThis.found=fs.readdirSync('out/'+at+'/d').includes('bad');"
 put('setup.js' if jest else 'setup.mjs',setup)
 for i,(k,style) in enumerate([(k,style) for k in bodies for style in forms if not (k.endswith('Beside') and style=='fs.rmSync')]):
  if k not in ("maxRetriesGetter", "notEnumerable", "classGetter", "protoProxy", "vmOption"): continue
  name=f'{k}{i}';file=name+('.test.js' if jest else '.test.mjs');x=f'out/{name}';d=x+'/d';s=x+'/side';retry=0
  seq[file]=(k,name,x,d,s);put(s+'/old');put(x+'/tmp/f')
  if k in ('forceOnly','notEnumerable','recursiveOption','classGetter','protoProxy','vmOption'):put(d)
  elif k!='madeAfterMissing':put(d+'/old')
  if k.startswith('symlink'):(repo/x/'link').symlink_to('d')
  start="const fs=require('node:fs'),tick=require('./src.js');" if jest else "import fs from 'node:fs';import tick from './src.mjs';import{createRequire}from'node:module';const require=createRequire(import.meta.url);"
  inspect="fs.readdirSync('"+d+"').includes('bad')"
  if k=='beforeAll':start+="let found;beforeAll(()=>{found="+inspect+";});"
  if k=='module':
   helper=name+('.js' if jest else '.mjs');put(helper,("const fs=require('fs');module.exports=" if jest else "import fs from 'node:fs';export default ")+inspect+';')
   start+=("const found=require('./"+helper+"');" if jest else "import found from './"+helper+"';")
  text=start+"test('checks',async()=>{const id='"+name+"',x='out/'+id,d=x+'/d',s=x+'/side',flag=s+'/bad',o={recursive:true,force:true,maxRetries:"+str(retry)+"},cb=(p,a=o)=>new Promise((res,rej)=>fs.rm(p,a,e=>e?rej(e):res())),go=(p,a=o)=>"+style+"(p,a);fs.appendFileSync('../counts',id+':'+tick+'\\n');"+"const b=d+'/bad',succeeds=f=>{try{f();return true}catch(e){if(e.code==='ENOENT')return false;throw e;}};"+bodies[k]+"});"
  put(file,text)
  if True:print('SHAPE',name,style)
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
   if time.time()-since>6 and len({r[0] for r in rows})>=len(seq) and not any(r[6] for r in rows):break
   if time.time()-since>12:break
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
  for f in bad:
   k,id,x,d,s=seq[f];print('DIFF',label,phase,f,[r for r in rows if r[0]==f],fresh[f],{a:b for a,b in before.items() if a.startswith(id+':')},'changed while fresh',any(a.startswith(id+':') for a in moved))
  for f,(k,id,x,d,s) in seq.items():
   if True:print('CONTROL',label,phase,f,[r[2:7] for r in rows if r[0]==f and r[1]!='file'],fresh[f][0])
  if bad:
   a=run(*cli,'status','--wait','5000',bad[0]);print('NAMED',label,phase,bad[0],a.returncode,a.stdout[:420],a.stderr[:210]);
  return bad
 try:
  a=run(*cli,'start',check=True);print('START',label,a.stdout[:140]);check('initial')
  for f,(k,id,x,d,s) in seq.items():
   if k in rootReads:move(d)
   elif k=='madeAfterParent':put(x+'/bad')
   elif k=='madeAfterMissing':put(d+'/old')
   elif k in ('forceOnly','notEnumerable','recursiveOption','classGetter','protoProxy','vmOption'):move(d);put(d+'/moved')
   else:put(d+'/bad')
  time.sleep(1);mismatch=check('changed')
 finally:run(*cli,'stop')
stage='options'
for runner in ('vitest','jest'):
 for side in ('head',):probe(side,runner)
