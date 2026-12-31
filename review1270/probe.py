import json,time,sys,os,gzip,subprocess as sp,sqlite3,traceback,shutil
from pathlib import Path as P
T=P(os.environ['TMPDIR']); tree=P.cwd(); home=T/'h'; home.mkdir(exist_ok=True)
old=next((T/'old').rglob('bin/squeal')); dist=tree/'plugins/claude-code/dist'
cmd={'base':[T/'bins/base'],'head':[T/'bins/head'],'old':[old],'stable':['node','--disable-warning=ExperimentalWarning',T/'stable/plugins/claude-code/dist/cli/squeal.mjs']}
env=dict(PATH=os.environ['PATH'],HOME=str(home),TMPDIR=str(T),XDG_RUNTIME_DIR=str(home),GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',GIT_AUTHOR_NAME='Test',GIT_AUTHOR_EMAIL='test@example.org',GIT_COMMITTER_NAME='Test',GIT_COMMITTER_EMAIL='test@example.org',NO_COLOR='1')
work=T/'x'; work.mkdir(); basepath=env['PATH']; database={}; active={}
def call(c,a,ev={},timeout=60):
 return sp.run(a,cwd=c,env={**env,**ev},capture_output=True,timeout=timeout,text=True)
def git(c,*a):
 r=call(c,['git',*a]); assert r.returncode==0,(a,r.stdout,r.stderr); return r.stdout.strip()
def sq(c,v,*a):
 opts={'SQUEAL_CI_DIST':str(dist),'SQUEAL_RUNNER_HOST':str(dist/'cli/squeal.mjs')} if v in ['base','head'] else {}
 if a[0]=='ci': opts.update(CI='true')
 r=call(c,[*cmd[v],*a],opts,85)
 text=r.stdout.strip()
 if '--json' in a:
  try:
   obj=json.loads(text); text=json.dumps(obj.get('selection',obj),separators=(',',':'))
  except Exception: pass
 print('CMD',c.name,v,*a,'rc',r.returncode,text,r.stderr.strip(),flush=True)
 return r

def bundle(path):
 if not path.is_file(): print('MISSING',path); return
 b=json.loads(gzip.decompress(path.read_bytes()))
 print('EXPORT',path.name,b['header'],'rows',len(b['testFiles']),'results',len(b['results']),[(x['project'],x['hash'],(x.get('descriptor') or {}).get('adapterVersion')) for x in b['environments']])
 for x in b['testFiles']: print('ROW',path.name,x['path'],x.get('gitKind'),x['key'],x.get('closure'),x.get('observed'))
 return b

def db(c,phase):
 p=database[c]/'squeal/store.sqlite'
 if not p.is_file(): print('NODB',c,phase);return
 s=sqlite3.connect(p.as_uri()+'?mode=ro',uri=True)
 for k,q in [('states',"SELECT c.test_path,s.validity,s.outcome,s.origin_kind,s.origin_worktree FROM known_states s JOIN checks c ON c.id=s.check_id WHERE kind='file' ORDER BY 1"),('rekeys',"SELECT import_id,path,refused,key FROM import_rekeys ORDER BY 1,2"),('results',"SELECT test_path,r.key,r.run_id,r.outcome FROM results r JOIN checks c ON c.id=r.check_id WHERE kind='file' ORDER BY 1,2"),('imports','SELECT id,imported_at,header FROM imports'),('keys','SELECT path,key,pending FROM test_file_keys ORDER BY 1')]:
  try:
   rows=list(s.execute(q));print('DB',c.name,phase,k,len(rows),rows)
  except sqlite3.Error as err: print('DB',c.name,phase,k,err)
 s.close()
def module(c,runner):
 m=c/'node_modules';m.mkdir(exist_ok=True)
 if runner=='vitest': (m/'vitest').symlink_to(tree/'node_modules/vitest')
 elif runner=='jest': (m/'jest').symlink_to(T/'kit/node_modules/jest')
 database[c]=(c/git(c,'rev-parse','--git-common-dir')).resolve()

def commit(c,msg):
 git(c,'add','.');git(c,'commit','-qm',msg);return git(c,'rev-parse','HEAD')
def make(name,runner='vitest',linked=False,shared=False):
 d=work/name; d.mkdir(); git(d,'init','-q','-b','main');(d/'.gitignore').write_text('node_modules/\n');(d/'package.json').write_text('{"name":"fixture","private":true}'); (d/'ordinary').write_text('a')
 config={'coverage':{'enabled':False},'baseline':{'onStart':'lookup-only'}}
 if runner=='jest':
  config['jest']=[{'name':'unit','config':'jest.config.cjs'}]; (d/'jest.config.cjs').write_text("module.exports = {testMatch:['**/*.test.js'], transform:{}};")
 if runner=='node': config['nodeTest']=[{'name':'app','include':['**/*.test.mjs']}]
 if False: config['shared']={'ref':'refs/squeal','lookAgain':{'everySeconds':1,'forSeconds':25}}
 (d/'squeal.config.json').write_text(json.dumps(config))
 git(d,'config','demo.setting','yes-producer'); commit(d,'seed');git(d,'update-ref','refs/demo/onlyproducer','HEAD');git(d,'pack-refs','--all','--no-prune');git(d,'update-ref','refs/heads/onlyproducer','HEAD')
 c=d
 if linked:
  c=work/(name+'-out');git(d,'worktree','add','-qb','ci',str(c))
 module(c,runner); (c/'t').mkdir(); tests={
 'plain':'1===1','file':"fs.readFileSync('ordinary','utf8')==='a'",'exists':"fs.existsSync('.git')",'kind':"fs.statSync('.git').isDirectory()==="+('false' if linked else 'true'),
 'up':"(()=>{let p=path.join(process.cwd(),'t');while(!fs.existsSync(path.join(p,'.git'))&&p!==path.dirname(p))p=path.dirname(p);return p===process.cwd()})()"}
 n=(c/'.git').stat().st_size
 tests.update(ptrsize=f"fs.statSync('.git').size==={n}")
 if shared==False:
  m=(c/'.git/config').stat().st_size
  tests.update(config="fs.readFileSync('.git/config','utf8').includes('yes-producer')",head="fs.readFileSync('.git/HEAD','utf8').includes('heads/main')",branch="fs.readFileSync('.git/refs/heads/main','utf8').trim().length===40",packed="fs.readFileSync('.git/packed-refs','utf8').includes('refs/demo/onlyproducer')",size=f"fs.statSync('.git/config').size==={m}",listing="fs.readdirSync('.git/refs').includes('demo')",combined="fs.existsSync('.git') && fs.readFileSync('.git/config','utf8').includes('yes-producer')")
 for k,expr in tests.items():
  pre="import fs from 'node:fs'; import path from 'node:path'; import {test} from 'vitest';" if runner=='vitest' else "const fs=require('node:fs'),path=require('node:path');"
  if runner=='node': pre="import fs from 'node:fs'; import path from 'node:path'; import test from 'node:test';"
  (c/'t'/(k+('.test.mjs' if runner!='jest' else '.test.js'))).write_text(pre+"test('"+k+"',()=>{if (!("+expr+")) throw new Error('changed "+k+"')});\n")
 sha=commit(c,'tests');print('FIXTURE',c,runner,sha,'size',n,tests);return c

def clone(src,name,linked=False):
 c=work/name;git(work,'clone','-q','--no-local',str(src),str(c));git(c,'config','demo.setting','other-client-with-long-value');git(c,'branch','-m','client')
 if linked:
  other=work/(name+'-destination-long');git(c,'worktree','add','-qb','alt',str(other));c=other
 module(c,runnerof(src)); p=c/'.git';print('CLONE',c,git(c,'rev-parse','HEAD'),p.is_dir(),p.stat().st_size,git(c,'branch','--show-current'));return c

def paths(c):return sorted(str(x.relative_to(c)) for x in (c/'t').glob('*.test.*'))
def start(c,v):
 active[c]=v;sq(c,v,'start');time.sleep(1.4);sq(c,v,'status','--json',*paths(c))
def stop(c):
 if c in active:sq(c,active.pop(c),'stop')
def export(c,v,name):
 f=work/(name+'.gz');sq(c,v,'export','--out',f);bundle(f);return f
def record(c,v,name):
 f=work/(name+'.gz');parts=work/(name+'-parts');sq(c,v,'ci','record','--out',parts,'--','node',tree/'node_modules/vitest/vitest.mjs','run');sq(c,v,'ci','export','--parts',parts,'--out',f);bundle(f);return f

def runnerof(c):
 return 'node' if 'nodeTest' in (c/'squeal.config.json').read_text() else 'jest' if (c/'jest.config.cjs').exists() else 'vitest'
def native(c):
 runner=runnerof(c)
 a={'node':['node','--test',*paths(c)],'vitest':['node',tree/'node_modules/vitest/vitest.mjs','run'],'jest':['node',T/'kit/node_modules/jest/bin/jest.js','--runInBand']}[runner]
 r=call(c,a,{'CI':'true'});print('NATIVE',c.name,a,'rc',r.returncode,r.stdout,r.stderr);return r

def ingest(c,v,f):
 start(c,v);sq(c,v,'import',f);time.sleep(1.2);sq(c,v,'status','--json',*paths(c));db(c,'taken')
 with sqlite3.connect(database[c]/'squeal/store.sqlite') as s:
  rows=list(s.execute("SELECT c.test_path,s.validity,s.outcome,s.origin_kind,s.origin_worktree FROM known_states s JOIN checks c ON c.id=s.check_id WHERE kind='file' ORDER BY 1"))
 return [x[0] for x in rows if x[1]=='current' and x[2]=='pass']
def source(src,tag,v):
 start(src,v);sq(src,v,'run','--all','--wait','15000');sq(src,v,'status','--json',*paths(src));db(src,'own');f=export(src,v,tag+'-store');stop(src);return f

def checkdb(c):
 with sqlite3.connect(database[c]/'squeal/store.sqlite') as s:
  rows=list(s.execute("SELECT run_id,count(*) FROM results GROUP BY run_id"))
  print('PROVENANCE', c.name, rows)
  if any(not x[0].startswith('import:') for x in rows):print('LOCAL RUN',c.name)

def marks(f):
 b=json.loads(gzip.decompress(f.read_bytes()));return ([x['path'] for x in b['testFiles'] if x.get('gitKind')],b['header'].get('gitSaid'))
def relay(src,f,tag,via='head',out='head',last='head'):
 c=clone(src,tag);print('HOP1',tag,ingest(c,via,f))
 if via!=out:stop(c);start(c,out)
 second=export(c,out,tag+'-re');checkdb(c);stop(c);print('MARKS',tag,marks(f),'->',marks(second));d=clone(c,tag+'-dest');print('HOP2',tag,ingest(d,last,second));checkdb(d);stop(d)

def compare(s,f,tag,v):
 for linked in [False,True]:
  c=clone(s,tag+('-second' if linked else '-normal'),linked);taken=ingest(c,v,f);checkdb(c);stop(c);r=native(c)
  print('COMPARE',tag,'linked',linked,'size',(s/'.git').stat().st_size,'to',(c/'.git').stat().st_size,'imported',len(taken),taken,'native',r.returncode)

def safe(fn,*args):
 try:fn(*args)
 except Exception:print('ERROR',fn.__name__,args);traceback.print_exc(file=sys.stdout)
 finally:
  for c in list(active):stop(c)
def primary():
 for v in ['head','base','old']:sq(work,v,'--version')
 s=make('ordinary',shared=True);m=make('readers');time.sleep(2.2)
 marked=record(s,'head','marked');prior=record(s,'old','legacy');baseline=record(s,'base','baseline')
 for tag,f,via,out,last in [('marked',marked,'head','head','head'),('legacy',prior,'head','head','head'),('beta-to-beta',prior,'old','old','head'),('beta-upgraded',prior,'old','head','head'),('marked-via-beta',marked,'old','head','head'),('marked-oldout',marked,'old','old','head'),('base-relay',baseline,'base','base','base')]: safe(relay,s,f,tag,via,out,last)
 for v in ['base','head']:
  f=record(m,v,v+'-ci');safe(compare,m,f,v+'-ci',v)
  for runner in ['vitest','jest']:
   tag=v+'-'+runner;src=make(tag,runner);f=source(src,tag,v);safe(compare,src,f,tag,v)
primary()
