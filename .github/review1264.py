import os,sys,subprocess as sp,threading as th,socket,struct,json,time,random,traceback,itertools
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path as P
import builtins
printing=th.Lock()
def print(*args,**kwargs):
 with printing:builtins.print(*args,**kwargs)
T=P(os.environ['TMPDIR']); W=P.cwd(); os.umask(0o077)
HOST=W/'plugins/claude-code/dist/cli/squeal.mjs'; BINS={'base':[T/'base'],'head':[T/'head']}
a,b,lib,new='a.test.mjs','b.test.mjs','lib.mjs','new.test.mjs'
config='squeal.config.json'; ignored='extra.mjs'; green='export default true;'; red='export default false;'
peer=(W/'rust/crates/squeal-engine/tests/assembly/remote/peer.cjs').read_text().replace('const fails = failing();','''
  const failed = new Set(files.filter(f => require('node:child_process').spawnSync(process.execPath,[f.path], {cwd:'repo'}).status!==0).map(f=>f.path));
  const fails = p=>failed.has(p);
  log(`actual=${[...failed].join()||'pass'}`);

''').replace('function listed() {', '''function listed() { return fs.readdirSync('repo').filter(p=>p.endsWith('.test.mjs')).sort();''')
ssh='''#!/bin/sh
cd "$HOME"
for cmd; do :; done
case "$cmd" in
 *" runner-host "*) exec node peer.cjs;;
 *) exec sh -c "$cmd";;
esac
'''
def js(o): return json.dumps(o,ensure_ascii=False,separators=(',',':'))
def read(f): return f.read_text() if f.exists() else ''
def out(p): return (p.returncode,p.stdout[-420:],p.stderr[-420:])
def parse(p):
 try:return json.loads(p.stdout)
 except:return {}
class Repo:
 def __init__(s,id,side):
  s.side=side;s.h=h=T/id;s.r=h/'repo';s.r.mkdir(parents=True);(s.r/'node_modules').mkdir();s.e=dict(HOME=str(h),PATH=str(h)+':'+os.environ['PATH'],TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),SQUEAL_RUNNER_HOST=str(HOST),GIT_NO_REPLACE_OBJECTS='1',LANG='C.UTF-8')
  s.put('.gitignore','node_modules/\nextra.mjs\n'); s.git('init','-qb','main');s.git('config','user.name','Probe');s.git('config','user.email','probe@example.org')
 def do(s,*args,via=False,timeout=22):
  e=dict(s.e);e.update({'XDG_RUNTIME_DIR':str(s.h/'front')} if via else {})
  return sp.run(args,cwd=s.r,env=e,timeout=timeout,text=True,capture_output=True)
 def git(s,*args):
  p=s.do('git',*args);assert p.returncode==0,out(p)
 def put(s,f,t): (s.r/f).write_text(t)
 def commit(s): s.git('add','--','.');s.git('commit','-qm','fixture')
 def sq(s,*args,**kw): return s.do(*BINS[s.side],*args,**kw)
 def start(s):
  p=s.sq('start');assert p.returncode==0,out(p)
 def stop(s):
  (s.h/'armed').unlink(missing_ok=True);(s.h/'hold-testFiles').unlink(missing_ok=True)
  s.sq('stop',timeout=12)
 def config(s):return {'nodeTest':[{'name':'app','include':['**/*.test.mjs']}], 'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'complexity':{'enabled':False}}
import sqlite3,copy
def frame(c):
 def get(n):
  data=b''
  while len(data)<n:
   v=c.recv(n-len(data))
   if not v:raise EOFError
   data+=v
  return data
 h=get(4);return h+get(struct.unpack('>I',h)[0])
class Relay:
 def __init__(s,r,kind,cut):
  s.r=r;s.k=kind;s.cut=cut;s.events=[];s.fired=None;s.info=[]
  s.up=next((r.h/'squeal').glob('*.sock'));p=r.h/'front/squeal';p.mkdir(parents=True,exist_ok=True)
  (p/s.up.name).unlink(missing_ok=True);s.l=socket.socket(socket.AF_UNIX);s.l.bind(str(p/s.up.name));(p/s.up.name).chmod(0o600);s.l.listen();s.l.settimeout(.3);s.done=False
  th.Thread(target=s.main,daemon=True).start()
 def main(s):
  while not s.done:
   try:c=s.l.accept()[0]
   except TimeoutError:continue
   except OSError:return
   try:
    with c,socket.socket(socket.AF_UNIX) as u:
     u.settimeout(3);c.settimeout(3);u.connect(str(s.up));c.sendall(frame(u));q=frame(c);tag=q[4];
     if tag==14:s.r.checkpoint=json.loads(q[5:])
     if tag in (2,4):s.template=json.loads(q[5:]);s.r.template=s.template
     s.event('>'+str(tag));u.sendall(q);v=frame(u);s.event('<'+str(tag));j=json.loads(v[4:]);s.info.append((tag,j[2:]))
     if tag==14 and s.k in [2,3] and s.events.count(">2") < s.k-1+int(s.r.side=="head"):
      z=js(j[:2]+[False,0]).encode();v=struct.pack('>I',len(z))+z
     c.sendall(v)
   except (OSError,EOFError):pass
 def event(s,name):
  s.events.append(name)
  if s.fired==None and s.cut==(name,s.events.count(name)):s.fire(name)
 def fire(s,name):
  s.fired=name;s.r.put(lib,red)
 def stop(s):s.done=True;s.l.close()
def validate(s,p):
 v=parse(p);sel=v.get('selection',{});
 if sel:
  assert sel==v.get('wait',v.get('named')) and p.returncode==sel['code'] and sel['result']=={0:'pass',1:'fail',3:'none'}[p.returncode],out(p)
 return sel
# No edits to either build. A detailed refresh (as opposed to the named CLI's
# compact refresh) requests a full listing on both. Reuse this fixture's live
# registration, bounded at 6s. A Status alone reads the real engine's quiet bit.
def observe(r,force=False):
 req=copy.deepcopy(r.template); req[4]=int(time.time()*1000)+6000
 req[5]=req[5][:2]+([True] if force else [])
 body=bytes([4 if force else 2])+js(req).encode()
 with socket.socket(socket.AF_UNIX) as u:
  u.settimeout(8);u.connect(str(next((r.h/'squeal').glob('*.sock')))); frame(u)
  u.sendall(struct.pack('>I',len(body))+body);j=json.loads(frame(u)[4:])
  if j[2]:
   o=j[3]['observation'];return ('Q' if o['quiet'] else 'A')+str(o['hosts'])+('+' if o['ready'] else '-')+('m' if o.get('missed') else '')
  return 'refused:'+str(j[3])
def db(r):return sqlite3.connect(r.h/'repo/.git/squeal/store.sqlite',timeout=4)
def meta(r):
 with db(r) as con:return [json.loads(v)['nodeVersion'] for v, in con.execute("select value from meta where key like 'remote-machine:%'")]
def rows(r):
 with db(r) as con:return list(con.execute("select c.test_path,substr(r.key,1,9),r.outcome,substr(r.worktree_id,1,5),r.revision from results r join checks c on c.id=r.check_id where c.kind='test' order by r.recorded_at"))
def stats(r):
 s=read(r.h/'calls');return [s.count('there testFiles'),s.count('actual='),len(read(r.h/'wakes').splitlines())]
def setup(r,k):
 h=r.h;cfg=r.config();cfg.update(runner={'hostIdleMinutes':1},stop={'waitMs':0})
 local=k.startswith('v-') or k.startswith('l-');v=k.startswith('v-');r.local=local;r.v=v;r.other=None
 r.put('.gitignore','node_modules/\nextra.mjs\nignored/\n.env.local\n');r.put(lib,green);r.put(ignored,green);r.put('data','yes');r.put('dynamic.mjs',green);r.put('second.mjs',red)
 r.put('../outside','yes');(r.r/'sym.mjs').symlink_to(lib)
 for d in ['parts','ignored']:(r.r/d).mkdir();r.put(d+'/kept','yes')
 r.put('package.json','{"type":"module"}');r.put('.env.local','VITE_READY=yes\n');r.put('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],cache:false,maxWorkers:1}};")
 if not v and k!='vitest':(r.r/'vitest.config.mjs').unlink()
 if k.startswith('machine'):r.put('package.json','{"type":"module","engines":{"node":">=22.19.0"}}')
 if k=='v-runtime':(h/'node').symlink_to(os.environ['SQUEAL_NODE'])
 if k=='lock':r.put('package-lock.json','{"lockfileVersion":3,"packages":{}}')
 if k=='l-node':
  (h/'project-node').symlink_to(os.environ['SQUEAL_NODE']);cfg['nodeTest'][0]['node']='../project-node'
 if v:
  del cfg['nodeTest'];(r.r/'node_modules/vitest').symlink_to(W/'node_modules/vitest',target_is_directory=True)
 if k=='v-config':r.put('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],cache:false,maxWorkers:1,env:{READY:'yes'}}};")
 r.put(config,js(cfg));graph={lib:[a,new]};p={'files':[a,b],'imports':True,'graph':graph,'trace':True};extra='';ok='ok';readrow={}
 if k in ['dynamic','l-dynamic','v-dynamic']:
  extra="const dyn=(await import('./dynamic.mjs')).default;";ok+='&&dyn';graph['dynamic.mjs']=[a]
 if k in ['ignored','v-ignored']:
  extra="import other from './extra.mjs';";ok+='&&other';graph['extra.mjs']=[a]
 if k in ['link','l-link']:
  extra="import other from './sym.mjs';";ok+='&&other';graph['sym.mjs']=[a]
 if k in ['missing','v-missing']:
  ok+="&&!fs.existsSync('missing')";readrow['paths']=['missing']
 if k in ['read','v-read']:
  ok+="&&text('data')==='yes'";readrow['paths']=['data'];(h/'guest').write_text(js({'data':True}))
 if k in ['outside','v-outside']:ok+="&&text('../outside')==='yes'"
 if k in ['mode','v-mode']:ok+="&&!(fs.statSync('lib.mjs').mode&64)"
 if k.startswith(('dir','v-dir','glob')):
  d='ignored' if 'ignored' in k else 'parts';ok+="&&fs.readdirSync('"+d+"').join()==='kept'";readrow['directories']=[d]
  if k.startswith('glob'):p['globs']=[a]
 if k=='v-gitconfig':ok+="&&!text('.git/config').includes('purple')"
 if k=='v-branch':ok+="&&text('.git/HEAD').includes('main')"
 if k=='v-commit':ok+="&&text('.git/refs/heads/main').trim()===text('../head').trim()"
 if k=='v-config':ok+="&&process.env.READY==='yes'"
 if k=='v-env':ok+="&&import.meta.env.VITE_READY==='yes'"
 if k=='v-index':ok+="&&fs.existsSync('.git/index')"
 if k in ['l-node','v-runtime'] or k.startswith('machine'):ok+="&&process.version.startsWith('v26.')"
 if k=='fail':ok+='&&false'
 if k.startswith('peer'):ok+="&&!fs.existsSync('../fail-peer')"
 if k=='package':ok+="&&!text('package.json').includes('custom')";p['configFiles']=['package.json']
 if k=='vitest':p['configFiles']=['vitest.config.mjs']
 if readrow:(h/'reads').write_text(js({a:readrow}))
 prefix="import {test} from 'vitest';" if v else "import test from 'node:test';"
 r.put(a,prefix+"import ok from './lib.mjs';import fs from 'node:fs';const text=p=>fs.readFileSync(p,'utf8');"+extra+"test('works',()=>{if(!("+ok+"))throw Error('now-broken')});")
 r.put(b,prefix+"import fs from 'node:fs';test('works',()=>{if(fs.existsSync('../fail-b'))throw Error('peer')});")
 r.commit();r.put('../head',r.do('git','rev-parse','HEAD').stdout)
 if k.startswith('peer') or k in ['machine-sibling','machine-early','l-number']:
  r.git('worktree','add','--detach','-q','../twin');o=copy.copy(r);o.r=h/'twin';(o.r/'node_modules').mkdir();r.other=o
 if local:return
 # The runner starts real Node under the selected machine version, reporting
 # the listing and the configured static and runtime inputs above.
 script=ssh.replace('exec node peer.cjs','test ! -e lost || exit 1; exec ./peer-node peer.cjs')
 (h/'ssh').write_text(script);(h/'ssh').chmod(0o700);(h/'peer-node').symlink_to(os.environ['SQUEAL_NODE']);(h/'peer.cjs').write_text(peer);(h/'peer.json').write_text(js(p))
 lane={'target':'fake','start':'eager','runners':'all','lanes':'all','planning':'remote','environmentMode':'remote-key','coverage':'off','whenLost':'not-run','diskCheck':{'enabled':False}}
 r.command=k.startswith('sleep') or k in ('restart','machine-replace','machine-lost','machine-unknown','machine-known','machine-forget')
 if r.command:
  del lane['target'];wake='''echo wake >> "$HOME/wakes"; if test -f "$HOME/held"; then sleep 3; fi; if test -f "$HOME/lost"; then exit 1; fi; cat "$HOME/box"'''
  r.put('../box',js(dict(v=1,id='box',destination='fake',sleepOnIdle=True)))
  lane.update(provider='command',providerConfig={'acquire':['/bin/sh','-c',wake],'wake':['/bin/sh','-c',wake],'sleep':['/bin/sh','-c','touch "$HOME/asleep"']},start='on-demand',runners=['node-test'])
 d=h/'.config/squeal';d.mkdir(parents=True);(d/'pools.json').write_text(js({'repositories':{str(r.r):lane}}))
def alt(r):
 (r.h/'alt').symlink_to(os.environ['SQUEAL_NODE_OTHER']);(r.h/'alt').replace(r.h/('project-node' if r.k=='l-node' else 'node' if r.k=='v-runtime' else 'peer-node'))
def sibling(r):
 k=r.k;other=r.other;before=rows(r);prior=meta(r)
 if k.startswith('machine'):alt(r)
 other.start();lines=[]
 if k.startswith('machine'):
  p=other.sq('status',b,'--json','--wait','9000');lines.append((p.returncode,rows(r),meta(r)))
 else:
  for fail in ([False,True] if k in ['peer-both','peer-miss-both','peer-existing'] else [k.endswith('fail')]):
   if fail:(r.h/('fail-b' if 'miss' in k else 'fail-peer')).touch()
   p=other.sq('run','--fast','--force','--wait','9000');lines.append((p.returncode,rows(r),meta(r)))
   if p.returncode not in [0,1]:lines.append(out(p))
 print('SIBLING',r.side,k,before,prior,lines,observe(r))
def change(r):
 k=r.k;h=r.h
 if k in ['test','l-test']:r.put(a,read(r.r/a)+"\nthrow Error('edit');")
 if k in ['import','l-import']:r.put(lib,red)
 if k in ['ignored','v-ignored']:r.put(ignored,red)
 if k in ['dynamic','l-dynamic','v-dynamic']:r.put('dynamic.mjs',red)
 if k in ['link','l-link']:(h/'next').symlink_to('second.mjs');(h/'next').replace(r.r/'sym.mjs')
 if k in ['mode','v-mode']:(r.r/lib).chmod(0o700)
 if k in ['missing','v-missing']:r.put('missing','here')
 if k in ['read','v-read']:r.put('data','no')
 if k in ['outside','v-outside']:r.put('../outside','no')
 if k.startswith(('dir','v-dir','glob')):
  d='ignored' if 'ignored' in k else 'parts'
  if k.endswith('add'):r.put(d+'/added','yes')
  else:(r.r/d/'kept').unlink()
 if k=='new':r.put(new,"import './lib.mjs';throw Error('new')")
 if k=='delete':(r.r/a).unlink()
 if k=='ignore':r.put('.gitignore',read(r.r/'.gitignore')+'other\n')
 if k=='exclude':r.put('.git/info/exclude','other\n')
 if k in ['gitconfig','v-gitconfig']:r.git('config','test.hue','purple')
 if k in ['commit','v-commit']:r.git('commit','--allow-empty','-qm','same')
 if k in ['branch','v-branch']:r.git('switch','-qc','other')
 if k in ['index','v-index']:r.git('update-index','--chmod=+x',lib)
 if k=='install':r.put('node_modules/.package-lock.json','{"lockfileVersion":3,"packages":{"node_modules/x":{"version":"1.0.0"}}}')
 if k=='lock':r.put('package-lock.json','{"lockfileVersion":3,"packages":{"node_modules/y":{"version":"2.0.0"}}}')
 if k=='config':r.put(config,read(r.r/config).replace('**/*.test.mjs','**/[a-b].test.mjs'))
 if k=='vitest':r.put('vitest.config.mjs','export default {test:{cache:false}};')
 if k=='v-config':r.put('vitest.config.mjs',read(r.r/'vitest.config.mjs').replace('yes','no'))
 if k=='v-env':r.put('.env.local','VITE_READY=no\n')
 if k=='package':r.put('package.json','{"type":"module","custom":1}')
 if k=='env':r.e['TEST_VALUE']='other'
 if k=='same':r.put(lib,green)
 if k in ('v-runtime','l-node'):alt(r)
 if k=='machine-lost':(h/'lost').touch()
 if k=='machine-replace':r.put('../box',js(dict(v=1,id='different',destination='new',sleepOnIdle=True)));alt(r)
 if k in ('machine-known','machine-unknown','machine-forget','known','unknown','forget'):
  alt(r)
  if 'unknown' not in k:
   with db(r) as con:
    sql="delete from meta" if 'forget' in k else "update meta set value=json_set(value,'$.nodeVersion','v22.19.0')"
    count=con.execute(sql+" where key like 'remote-machine:%'").rowcount
   print('META',r.side,k,count,meta(r))
 if k.startswith('peer') or k=='machine-sibling':sibling(r)
lock=th.Lock();runs={};errors=[]
def seed(job):
 i,side,k=job;r=Repo('r'+str(i),side);r.k=k;r.other=None;r.command=False;r.e['TEST_VALUE']='old'
 try:
  setup(r,k);r.start();relay=Relay(r,0,None)
  try:p=r.sq('status',a,'--json','--wait','12000',via=True)
  finally:relay.stop()
  sel=validate(r,p);r.seed=p.returncode
  if r.seed!=int(k=='fail') or not hasattr(r,'template'):
   print('SEED',side,k,out(p),read(r.h/'calls')[-390:],relay.events[:20],flush=True)
   if not hasattr(r,'template'):raise ValueError('no request')
  if k=='l-number':
   o=r.other;o.start();relay=Relay(o,0,None)
   try:q=o.sq('status',a,'--json','--wait','12000',via=True)
   finally:relay.stop()
   print('PAIR',side,q.returncode,rows(r))
  if k=='machine-early':
   sibling(r);r.put(b,read(r.r/b)+'\n// independent edit');q=r.sq('status',b,'--wait','9000','--json');print('EARLY',q.returncode,side,observe(r,True),meta(r),rows(r),stats(r))
  if k.startswith('l-public') or k in ('peer-existing','machine-sibling'):print('RESERVE',side,k,r.sq('status',b,'--wait','9000','--json').returncode)
  if r.command:
   sleep=r.sq('pools','sleep');print('SLEEP',side,k,sleep.returncode,(r.h/'asleep').exists(),stats(r),meta(r),out(sleep) if sleep.returncode else '')
  r.since=time.monotonic();return r
 except Exception as x:issue(r,'seed',x);close(r)
def issue(r,where,x):
 with lock:
  errors.append((r.side,r.k,where));print('ERROR',r.side,r.k,where,str(x)[:470],traceback.format_exc()[-550:],read(r.h/'calls')[-300:])
def close(r):
 try:
  if r.other:r.other.stop()
  r.stop()
 except Exception as e:print('STOP',str(e)[:160])
def one(r,path,mode,via=False,ms=4400):
 args=['status',path]+(['--json'] if mode else [])+(['--wait',str(ms)] if mode==2 else [])
 p=r.sq(*args,via=via);v=validate(r,p) if mode else {};c=p.returncode
 if mode and not v:print('MISSING',r.side,r.k,out(p))
 if mode and v.get('waitsFor',{}).get('remote'):print('REMOTE',r.side,r.k,v['waitsFor'],p.stderr[-430:])
 return [c,v.get('reason') or v.get('result'),[f['path']+':'+f.get('verdict',f['state']) for f in v.get('testFiles',[])]]
def trio(r,path):return [one(r,path,m) for m in range(3)]
def raw(r,tag,*tail):
 req=copy.deepcopy(r.checkpoint);req[4]=int(time.time()*1000)+4000
 if tag==14:req[-1][-1]=tail[0]
 else:req[-1]=req[-1][:2]+[tail]
 body=bytes([tag])+js(req).encode()
 with socket.socket(socket.AF_UNIX) as u:
  u.settimeout(5);u.connect(str(next((r.h/'squeal').glob('*.sock')))); frame(u)
  u.sendall(struct.pack('>I',len(body))+body);j=json.loads(frame(u)[4:]);z=j[3]
  if not j[2]:return ['refused',z]
  if tag==14:return [z.get(n) for n in ('revision','passed','failed','unknown')]
  if tail[0]=='page':return [row.get('current') for row in z.get('files',[])]
  return [z.get('rest'),z['observation'].get('withdrawals')]
def numbers(r):
 o=r.other
 if r.side=='base':return
 cut=raw(r,15,'rest');n=cut[0];print('NUMBER',cut,observe(r),observe(o))
 if not isinstance(n,int):return
 def read(o,key):return (raw(o,14,key),raw(o,15,'page',0,0,key))
 print('CALLER',read(r,None),read(r,n+1),read(r,n))
 o.put(lib,red)
 print('TWIN',read(o,None),read(o,n),raw(o,15,'rest'),read(o,n),one(o,a,2))
 r.put(lib,red)
 print('WITHDRAW',read(r,None),read(r,n),raw(r,15,'rest'),read(r,n),one(r,a,2))
def inspect(r):
 if not r:return
 k=r.k;side=r.side;path=b if k in ['miss','sleep-miss'] or 'peer-miss' in k else lib if k in ['source','new','l-source'] else '.' if k in ['folder','l-folder'] else a
 try:
  pre=observe(r);s=stats(r);start=rows(r);prior=meta(r);during=None
  if k=='l-number':numbers(r)
  if k.startswith('l-public'):
   if side=='head':print('UNRELATED',side,k,one(r,a,1),observe(r))
   r.put(lib,red)
   req=copy.deepcopy(r.checkpoint);req[4]=int(time.time()*1000)+4000
   body=bytes([14])+js(req).encode()
   with socket.socket(socket.AF_UNIX) as u:
    u.settimeout(5);u.connect(str(next((r.h/'squeal').glob('*.sock')))); frame(u)
    u.sendall(struct.pack('>I',len(body))+body);j=json.loads(frame(u)[4:]);z=j[3]
    print('RAW',side,k,pre,observe(r),req[-1][2:],j[2],{n:z.get(n) for n in ('result','revision','total','passed','failed','unknown','heartbeat')} if type(z)==dict else z)
   args={'run':['run','tests',lib,'--wait','9000'],'warmup':['warmup'],'at':['status','--at','HEAD',a,'--wait','4000','--json'],'fast':['run','--fast','--wait','9000'],'atrun':['status','--at','HEAD',a,'--run','--wait','7500','--json']}[k.split('-')[-1]]
   relay=Relay(r,0,None)
   try:q=r.sq(*args,via=True,timeout=25)
   finally:relay.stop()
   print('PUBLIC',side,k,q.returncode,q.stdout[:2300].replace('\n',' '),q.stderr[-260:],relay.events[:20],observe(r))
  if k=='restart':
   r.stop();(r.h/'held').touch();r.start();print('RESTART',side,one(r,a,2,ms=1350));(r.h/'held').unlink()
   print('AFTER',side,one(r,a,2));return
  if k.startswith('cut'):
   cut,look=[(('>7',1),0),(('>4',1),0),(('<4',1),0),(('>14',1),0),(('<14',1),0),(('>14',2),0),(('>2',1),2),(('>2',2),3),(('<2',2),3)][int(k[3:])]
   if side=='head':
    n,i=cut
    cut=(n.replace('4','15') if n in ['>4','<4'] else n,i+int('2' in n))
   relay=Relay(r,look,cut)
   try:during=one(r,a,2,True,6200)
   finally:relay.stop()
   print('CUT',side,k,relay.fired,during,relay.events[:42],[(t,j[1]['observation'].get('quiet')) for t,j in relay.info if t in [2,4,15] and j[0] and "observation" in j[1]])
   if not relay.fired:r.put(lib,red)
  else:change(r)
  prior2=observe(r);answers=trio(r,path);after=observe(r);t=stats(r);between=rows(r);m=meta(r)
  if k in ['sleep','clean','l-clean','sleep-miss','miss','fail','folder','source','peer-both','machine-known','machine-lost','machine-early','machine-sibling']:print('DETAIL',side,k,answers,prior,m,read(r.h/'calls')[-240:])
  try:forced=observe(r,True)
  except Exception as e:forced=type(e).__name__
  awake=trio(r,path);u=stats(r);finish=rows(r);end=meta(r)
  direct=None if r.v or not (r.r/path).is_file() or path==lib else r.do('node',path).returncode
  bad=[i for i in range(3) if answers[i][0] in (0,1) and answers[i][0]!=awake[i][0]]
  early=any(code==0 for code,_,_ in answers) and direct==1
  keys=[start,between,finish] if start!=finish or k.startswith(('peer','machine')) else [start]
  def short(v):return '/'.join(str(c)+(':'+str(b) if c==3 and b else '') for c,b,f in v)
  print('RESULT',side,k,pre,prior2,short(answers),after,forced,short(awake),'peer',s,t,u,'direct',direct,'mismatch',bad,'old-pass',early,'keys',keys,'node',prior,m,end)
  if bad or early or answers[2][2]!=awake[2][2]:print('COMPARE',side,k,answers,awake)
  if k=='test':
   planted=copy.deepcopy(answers);planted[2]=[r.seed,'pass',[a+':pass']]
   caught=[i for i in range(3) if planted[i][0] in (0,1) and planted[i][0]!=awake[i][0]]
   print('PLANT',side,'reuse vs forced',r.seed,awake[-1][0],direct,'caught',caught)
   assert 2 in caught and direct!=0
  with lock:runs[side,k]=(pre,answers,awake,after,forced)
 except Exception as x:issue(r,'trial',x)
 finally:close(r)
kinds='l-public-run l-public-fast l-public-warmup l-public-at l-public-atrun l-number sleep sleep-miss restart machine-lost machine-known machine-unknown machine-forget machine-replace machine-sibling machine-early v-runtime test'.split()
first=kinds
kinds='clean sleep source folder miss sleep-miss fail restart test import dynamic missing read dir-add dir-remove dir-ignored-add dir-ignored-remove glob-add glob-remove new delete ignore exclude gitconfig commit branch index install lock config vitest package outside env mode link same ignored'.split()
kinds+='machine-lost machine-replace machine-known machine-unknown machine-forget machine-sibling machine-early known unknown forget peer-pass peer-fail peer-both peer-miss-pass peer-miss-fail peer-miss-both'.split()
kinds+=['cut'+str(n) for n in range(9)]
kinds+='l-clean l-import l-source l-folder l-test l-dynamic l-link l-node v-gitconfig v-branch v-commit v-index v-config v-env v-dynamic v-ignored v-missing v-read v-outside v-mode v-dir-ignored-add v-dir-ignored-remove'.split()
kinds=list(dict.fromkeys(first+kinds+['peer-existing']))
jobs=[(i,side,k) for i,(k,side) in enumerate(itertools.product(kinds,["head","base"]))]
with ThreadPoolExecutor(4) as pool:
 for first in range(0,len(jobs),48):
  group=list(pool.map(seed,jobs[first:first+48]));good=[r for r in group if r]
  print('STAGED',first,len(good),len(group),flush=True)
  if not good:break
  time.sleep(max(0,max(r.since for r in good)+65-time.monotonic()))
  list(pool.map(inspect,group));print('DONE',len(runs),'errors',errors,flush=True)
print('PRE',Counter(v[0] for v in runs.values()))
for k in kinds:
 if ('head',k) in runs and ('base',k) in runs:
  lhs=runs['head',k];rhs=runs['base',k]
  if lhs[1:3]!=rhs[1:3]:print('DELTA',k,lhs,rhs)
print('ERRORS',errors)
assert not errors
