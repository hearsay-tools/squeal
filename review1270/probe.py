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
 if shared: config['shared']={'ref':'refs/squeal','lookAgain':{'everySeconds':1,'forSeconds':25}}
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
def source(src,tag):
 start(src,'head');sq(src,'head','run','--all','--wait','15000');sq(src,'head','status','--json',*paths(src));db(src,'own');f=export(src,'head',tag+'-store');stop(src);return f

def against(src,f,tag,linked):
 c=clone(src,tag,linked); taken=ingest(c,'head',f);stop(c)
 r=native(c);wrong=[t for t in taken if 'ptrsize.' in t or ('kind.' in t and (c/'.git').is_file()!=(src/'.git').is_file())]
 print('CHECK',tag,'runner',runnerof(src),'size',(src/'.git').stat().st_size,'to',(c/'.git').stat().st_size,'taken',taken,'native',r.returncode,'contradiction',wrong)
 return bool(wrong and r.returncode)

def relay(src,f,tag,older=False):
 c=clone(src,tag);print('HOP1',tag,ingest(c,'old' if older else 'head',f))
 if older: stop(c);start(c,'head')
 second=export(c,'head',tag+'-re');stop(c);d=clone(c,tag+'-dest');print('HOP2',tag,ingest(d,'head',second));stop(d)

def primary():
 for v in ['head','old']:sq(work,v,'--version')
 red=False
 for linked in [True,False]:
  for runner in ['vitest','jest','node']:
   tag=runner+('-linked' if linked else '-main');src=make(tag,runner,linked);f=source(src,tag);fs={'store':f}
   if runner=='vitest': fs['ci']=record(src,'head',tag+'-ci')
   if runner=='node':
    g=work/(tag+'-ci.gz');parts=work/(tag+'-parts');sq(src,'head','ci','record','--out',parts,'--','sh','-c','exec node --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr t/*.test.mjs');sq(src,'head','ci','export','--parts',parts,'--out',g);bundle(g);fs['ci']=g
   for how,file in fs.items():
    if not file.exists(): print('MISSING',file);continue
    for dest in ([False,True] if linked else [True]):
     bad=against(src,file,tag+'-'+how+'-to-'+('secondary' if dest else 'normal'),dest)
     if runner!='node' and bad: red=True
 if red: print('STOP: contradiction at a tracked stat');return
 s=make('ordinary');time.sleep(2.2);f=record(s,'head','marked');prior=record(s,'old','legacy')
 relay(s,f,'marked');relay(s,prior,'legacy');relay(s,prior,'older',True);relay(s,f,'older-marked',True)
try: primary()
finally:
 for c in list(active):stop(c)
