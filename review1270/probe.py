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
 for k,q in [('states',"SELECT c.test_path,s.validity,s.outcome,s.origin_kind,s.origin_worktree FROM known_states s JOIN checks c ON c.id=s.check_id WHERE kind='file' ORDER BY 1"),('rekeys',"SELECT import_id,path,refused,key FROM import_rekeys ORDER BY 1,2"),('results',"SELECT test_path,r.key,r.run_id,r.outcome FROM results r JOIN checks c ON c.id=r.check_id WHERE kind='file' ORDER BY 1,2"),('imports','SELECT id,imported_at FROM imports'),('keys','SELECT path,key,pending FROM test_file_keys ORDER BY 1')]:
  try:
   rows=list(s.execute(q));print('DB',c.name,phase,k,len(rows),rows)
  except sqlite3.Error as err: print('DB',c.name,phase,k,err)
 s.close()
def module(c,runner):
 m=c/'node_modules';m.mkdir(exist_ok=True)
 if runner=='vitest': (m/'vitest').symlink_to(tree/'node_modules/vitest')
 else: (m/'jest').symlink_to(T/'kit/node_modules/jest')
 database[c]=(c/git(c,'rev-parse','--git-common-dir')).resolve()

def commit(c,msg):
 git(c,'add','.');git(c,'commit','-qm',msg);return git(c,'rev-parse','HEAD')
def make(name,runner='vitest',linked=False,shared=False):
 d=work/name; d.mkdir(); git(d,'init','-q','-b','main');(d/'.gitignore').write_text('node_modules/\n');(d/'package.json').write_text('{"name":"fixture","private":true}'); (d/'ordinary').write_text('a')
 config={'coverage':{'enabled':False},'baseline':{'onStart':'lookup-only'}}
 if runner=='jest':
  config['jest']=[{'name':'unit','config':'jest.config.cjs'}]; (d/'jest.config.cjs').write_text("module.exports = {testMatch:['**/*.test.js'], transform:{}};")
 if shared: config['shared']={'ref':'refs/squeal','lookAgain':{'everySeconds':1,'forSeconds':25}}
 (d/'squeal.config.json').write_text(json.dumps(config))
 git(d,'config','demo.setting','yes-producer'); commit(d,'seed');git(d,'update-ref','refs/demo/onlyproducer','HEAD');git(d,'pack-refs','--all','--no-prune');git(d,'update-ref','refs/heads/onlyproducer','HEAD')
 c=d
 if linked:
  c=work/(name+'-out');git(d,'worktree','add','-qb','ci',str(c))
 module(c,runner); (c/'t').mkdir(); tests={
 'plain':'1===1','file':"fs.readFileSync('ordinary','utf8')==='a'",'exists':"fs.existsSync('.git')",'kind':"fs.statSync('.git').isDirectory()==="+('false' if linked else 'true'),
 'up':"(()=>{let p=path.join(process.cwd(),'t');while(!fs.existsSync(path.join(p,'.git'))&&p!==path.dirname(p))p=path.dirname(p);return p===process.cwd()})()"}
 if linked:
  n=(c/'.git').stat().st_size
  tests.update(pointer="fs.readFileSync('.git','utf8').includes('-out')",ptrsize=f"fs.statSync('.git').size==={n}",viahead="fs.readFileSync(path.join(fs.readFileSync('.git','utf8').slice(8).trim(),'HEAD'),'utf8').includes('heads/ci')",viaconfig="fs.readFileSync(path.resolve(fs.readFileSync('.git','utf8').slice(8).trim(),'../../config'),'utf8').includes('yes-producer')")
 else:
  n=(c/'.git/config').stat().st_size
  tests.update(config="fs.readFileSync('.git/config','utf8').includes('yes-producer')",head="fs.readFileSync('.git/HEAD','utf8').includes('heads/main')",branch="fs.readFileSync('.git/refs/heads/main','utf8').trim().length===40",packed="fs.readFileSync('.git/packed-refs','utf8').includes('refs/demo/onlyproducer')",size=f"fs.statSync('.git/config').size==={n}",listing="fs.readdirSync('.git/refs').includes('demo')",combined="fs.existsSync('.git') && fs.readFileSync('.git/config','utf8').includes('yes-producer')")
 for k,expr in tests.items():
  pre="import fs from 'node:fs'; import path from 'node:path'; import {test} from 'vitest';" if runner=='vitest' else "const fs=require('node:fs'),path=require('node:path');"
  (c/'t'/(k+('.test.mjs' if runner=='vitest' else '.test.js'))).write_text(pre+"test('"+k+"',()=>{if (!("+expr+")) throw new Error('changed "+k+"')});\n")
 sha=commit(c,'tests');print('FIXTURE',c,runner,sha,'size',n,tests);return c

def clone(src,name,linked=False):
 c=work/name;git(work,'clone','-q','--no-local',str(src),str(c));git(c,'config','demo.setting','other-client-with-long-value');git(c,'branch','-m','client')
 if linked:
  other=work/(name+'-destination-long');git(c,'worktree','add','-qb','alt',str(other));c=other
 module(c,'jest' if (src/'jest.config.cjs').exists() else 'vitest'); p=c/'.git';print('CLONE',c,git(c,'rev-parse','HEAD'),(p/'config' if p.is_dir() else p).stat().st_size,git(c,'branch','--show-current'));return c

def paths(c):return sorted(str(x.relative_to(c)) for x in (c/'t').glob('*.test.*'))
def start(c,v):
 active[c]=v;sq(c,v,'start');time.sleep(1.7);sq(c,v,'status','--json',*paths(c))
def stop(c):
 if c in active:sq(c,active.pop(c),'stop')
def export(c,v,name):
 f=work/(name+'.gz');sq(c,v,'export','--out',f);bundle(f);return f
def record(c,v,name):
 f=work/(name+'.gz');parts=work/(name+'-parts');sq(c,v,'ci','record','--out',parts,'--','node',tree/'node_modules/vitest/vitest.mjs','run');sq(c,v,'ci','export','--parts',parts,'--out',f);bundle(f);return f

def select(c,v,f,tag,carry=False):
 m=work/(tag+'.json');sq(c,v,'ci','select','--export',f,'--match-runner-env','--out',m)
 if m.exists():
  print('PLAN',tag,m.read_text())
  if carry:
   out=work/(tag+'carry.gz');sq(c,v,'ci','export','--select',m,'--carry',f,'--out',out);bundle(out)
   if out.exists():select(c,v,out,tag+'2')
def take(src,v,f,tag,linked=False,run=False,repeat=False,seed=None,again=False):
 if not f.exists():print('NOT TAKEN',tag,f);return
 c=clone(src,tag,linked); start(c,v)
 if seed:
  sq(c,v,'import',seed);time.sleep(1);db(c,'seeded')
 sq(c,v,'import',f)
 if repeat:sq(c,v,'import',f)
 time.sleep(1.3);sq(c,v,'status','--json',*paths(c));db(c,'taken')
 if again:
  re=export(c,v,tag+'-next');stop(c);take(src,v,re,tag+'-relay',linked);return
 if run:
  pick=next(x for x in paths(c) if ('viahead.' if '-out' in src.name else 'config.') in x)
  sq(c,v,'why',pick);select(c,v,f,tag);sq(c,v,'status','--wait','12000','--json',*paths(c));sq(c,v,'why',pick);sq(c,v,'run','--all','--wait','12000');db(c,'after-run')
 stop(c)

def stores(src,v,tag,linked):
 start(src,v);sq(src,v,'run','--all','--wait','15000');sq(src,v,'status','--json',*paths(src));db(src,'own');f=export(src,v,tag+'store');stop(src);take(src,v,f,tag+'store-in',linked,True,True)

def safe(label,fn,*a):
 print('CASE',label)
 try:return fn(*a)
 except Exception:print('ERROR',label);traceback.print_exc(file=sys.stdout)
 finally:
  for x in list(active):stop(x)
def publish(src,v,f,tag):
 bare=work/(tag+'-bare');git(work,'clone','-q','--bare',str(src),str(bare));git(src,'remote','add','origin',str(bare));sq(src,v,'ci','publish',f);print('REMOTE',git(bare,'show-ref'))
 (src/'next').write_text('unrelated');commit(src,'next');git(src,'push','-q','origin','main');c=clone(bare,tag+'-reader');log=work/(tag+'.trace');env['GIT_TRACE']=str(log)
 try:
  start(c,'head');db(c,'first');time.sleep(7);db(c,'later');sq(c,'head','status','--json',*paths(c));stop(c)
 finally:env.pop('GIT_TRACE')
 if log.exists():
  for row in log.read_text().splitlines():
   if any(x in row for x in ('ls-remote','git fetch','git merge-base','git rev-list')):print('LOOK',tag,row)

def mixed(src,oldfile):
 c=clone(src,'mixed');start(c,'base');sq(c,'base','import',oldfile);time.sleep(1.2);db(c,'mixed-before');stop(c)
 (c/'t/own.test.mjs').write_text("import fs from 'node:fs';import {test} from 'vitest';test('own',()=>{if(!fs.existsSync('.git'))throw Error()})");commit(c,'own');start(c,'head');sq(c,'head','status','--wait','12000','--json','t/own.test.mjs');db(c,'mixed-after');f=export(c,'head','mixture');stop(c);take(c,'head',f,'mixture-in')

def primary():
 for v in cmd:sq(work,v,'--version')
 s=make('ci');l=make('link',linked=True);time.sleep(2.2);files={}
 for v in ['base','head']:
  files[v]=record(s,v,v);fl=record(l,v,v+'-link')
  safe(v+'-main',take,s,v,files[v],v+'-main',False,True,True)
  safe(v+'-linked',take,s,v,files[v],v+'-linked',True,True,True)
  safe(v+'-ptr',take,l,v,fl,v+'-ptr',True,True,True)
  q=clone(s,v+'-carry');(q/'unrelated').write_text('1');commit(q,'other');safe('select',select,q,v,files[v],v+'-keep',True)
  (q/'ordinary').write_text('b');commit(q,'edit');safe('change',select,q,v,files[v],v+'-changed',True)
  for runner in ['jest','vitest']:
   for linked in [False,True]:
    tag=v+runner+str(linked);src=make(tag,runner,linked);safe(tag,stores,src,v,tag,linked)
 safe('seeded',take,s,'head',files['head'],'seeded',False,True,True,files['base'])
 for v in ['base','head']:safe('relay',take,s,v,files[v],v+'-again',False,False,False,None,True)
 for v in ['old','stable']:
  files[v]=record(s,v,v)
  for x in ['head','base']:
   safe('cross',take,s,x,files[v],v+'-to-'+x);safe('cross',take,s,v,files[x],x+'-to-'+v)
 safe('mixed',mixed,s,files['old'])
 for v in ['head','old']:
  p=make('publisher-'+v,shared=True);time.sleep(2.2);f=record(p,v,'pub-'+v);safe('publish',publish,p,v,f,'pub-'+v)
 env['PATH']=str(P(os.environ['N22']).parent)+':'+basepath;print('NODE',call(work,['node','-v']).stdout)
 for v in ['base','head']:
  f=record(s,v,'floor'+v);safe('floor',take,s,v,f,'floor-'+v,False,True,True)
primary()
