import os,time,tempfile,json,sqlite3,subprocess as sp,collections,traceback,gzip
from pathlib import Path as P
T=P(os.environ['TMPDIR']);src=P.cwd();file='a.test.mjs';peer='b.test.mjs';host=src/'plugins/claude-code/dist/cli/squeal.mjs';stable=src.parent/'stable/plugins/claude-code/dist/cli/squeal.mjs'
clock=time.monotonic
out=(T/'observations.jsonl').open('w',buffering=1)
def raw(x):out.write(json.dumps(x)+'\n')
def ms():return time.time_ns()//1000000
def lines(p):return p.read_text().splitlines() if p.exists() else []
SSH=r'''#!/bin/sh
set -eu
for cmd; do :; done
export HOME="$HOME/there"
mkdir -p "$HOME"
cd "$HOME"
exec sh -c "$cmd"
'''
class Trial:
 def __init__(self,side,kind):
  self.tag=side+'-'+kind;self.side=side;self.kind=kind;self.cli=[T/'bins'/side];self.last=0;self.pair=kind in ['cross','nest','common','shared']
  self.d=d=P(tempfile.mkdtemp(dir=T,prefix='uu'));self.r=r=d/'repo';r.mkdir();b=d/'bin';b.mkdir();self.log=d/'trace';self.flag=d/'gate';self.held=d/'held'
  self.env=dict(HOME=str(d),TMPDIR=str(d),XDG_RUNTIME_DIR=str(d),PATH=str(b)+':'+os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(host),NO_COLOR='1')
  (b/'ssh').write_text(SSH);(b/'ssh').chmod(0o700)
  (r/'package.json').write_text('{"type":"module"}');(r/'.gitignore').write_text('node_modules/\n.tmp/\n'); (r/'vitest.config.mjs').write_text("export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:2,testTimeout:15000}};")
  for p in (d,r):self.install(p)
  for name in ['a','b']:
   for path in [r/name]:path.mkdir();(path/'.keep').write_text('there\n')
  self.cfg=cfg={'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}}
  if kind=='suite':cfg.update({'stop':{'requireFullSuite':True,'waitMs':400,'blockOnKnownFailures':True,'maxHolds':3}})
  (r/'squeal.config.json').write_text(json.dumps(cfg));(r/'value.mjs').write_text('export const value=1;\n')
  self.body('original');
  if self.pair:self.body('original','b')
  for a in [['init','-q','-b','main'],['add','.'],['-c','user.name=Review','-c','user.email=r@example.org','commit','-qm','seed']]:self.git(*a)
  pool=dict(target='fake',start='eager',runners=['vitest'],lanes='all',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))
  (d/'.config/squeal').mkdir(parents=True);(d/'.config/squeal/pools.json').write_text(json.dumps({'repositories':{str(r):pool}}))
 def install(self,r):
  (r/'node_modules').mkdir();(r/'node_modules/vitest').symlink_to((src/'node_modules/vitest').resolve())
 def git(self,*a):sp.run(['git',*a],cwd=self.r,env=self.env,check=True)
 def body(self,edit,name='a'):
  kind=self.kind;d=self.d;other='b' if name=='a' else 'a';pair=self.pair
  src=f'''import {{it}} from 'vitest';import fs from 'node:fs';import {{execFileSync}} from 'node:child_process';import {{value}} from './value.mjs';
it('check',()=>{{const here=process.cwd()==='{self.r}';const me='{name}',other='{other}',dir='{d}/';
 const say=s=>fs.appendFileSync('{self.log}',Date.now()+' '+(here?'here':'away')+'-'+me+'-{edit} '+s+' '+process.pid+' '+value+'\\n');
 fs.appendFileSync(dir+me+'-runs','x');const n=Number(execFileSync('stat',['-c','%s',dir+me+'-runs'],{{encoding:'utf8'}}));say('begin'+n);
 const wait=p=>{{try{{execFileSync('sh',['-c','for i in $(seq 1 350); do if [ -e "$1" ];then exit 0;fi;sleep .01;done;exit 1','sh',p]);return true}}catch{{say('timeout'+n);return false}}}};
 '''
  if pair:
   src+='''if(n<=2){const self=me+'/',peer=other+'/';const sub='s-'+n+'/';const own=self+SUB,otherDir=peer+SUB;
     const here=own+'from-'+other+'-'+n,there=otherDir+'from-'+me+'-'+n;
     CREATE
     fs.writeFileSync(dir+me+'-ready'+n,'1');const together=wait(dir+other+'-ready'+n);
     if(together){fs.writeFileSync(there,me);say('put'+n);fs.writeFileSync(dir+me+'-done'+n,'1');
     if(wait(dir+other+'-done'+n)){const found=fs.existsSync(here);say('peer'+n+'='+found);
     fs.writeFileSync(dir+me+'-read'+n,'1');if(wait(dir+other+'-read'+n))fs.unlinkSync(there);
     if(found)throw Error('PEER-'+other+'-'+n)}}}say('quiet'+n);
 '''.replace('SUB',"''" if kind=='cross' else 'sub').replace('CREATE',"fs.mkdirSync(own);" if kind=='nest' else "fs.mkdirSync(own);fs.existsSync(own+'before');" if kind=='shared' else "fs.mkdirSync(own,{recursive:true});fs.mkdirSync(otherDir,{recursive:true});" if kind=='common' else '')
  else:
   src+='''const d='.tmp/s-'+Math.random();if(fs.existsSync(d))throw Error('already');fs.mkdirSync(d,{recursive:true});fs.rmdirSync(d);
 '''
   if kind in ['edit','install'] and edit=='original':src+='''if(n===2){say('held');fs.writeFileSync(dir+'held','1');wait(dir+'release');say('released');throw Error('OBSOLETE-SECOND')}
 '''
   if kind=='fail' and edit=='original':src+="if(n===2){say('red2');throw Error('SECOND-RED')}\n"
   if edit=='replacement':src+="say('fresh');throw Error('FRESH-RED');\n"
   src+="say('green'+n);\n"
  (self.r/(name+'.test.mjs')).write_text(src+'});\n');print('WRITE',self.tag,name,edit,ms())
 def snap(self,label):
  traffic=lines(self.log);counts=dict(collections.Counter(' '.join(l.split()[1:3]) for l in traffic[self.last:] if len(l.split())>1));self.last=len(traffic);rows=[];results=[]
  try:
   with sqlite3.connect((self.r/'.git/squeal/store.sqlite').as_uri()+'?mode=ro',uri=True) as db:
    rows=list(db.execute('SELECT c.kind,c.test_path,s.validity,s.outcome FROM known_states s JOIN checks c ON c.id=s.check_id'));results=list(db.execute('SELECT c.kind,c.test_path,r.run_id,r.outcome FROM results r JOIN checks c ON c.id=r.check_id'))
  except Exception as e:print('DBERR',self.tag,str(e))
  raw(dict(case=self.tag,label=label,at=ms(),traffic=traffic,rows=rows,results=results));print('DELTA',self.tag,label,counts,rows,results)
 def ask(self,label,*args,body='',cwd=None,limit=35):
  start=ms()
  try:p=sp.run([*self.cli,*args],input=body,text=True,cwd=cwd or self.r,env=self.env,capture_output=True,timeout=limit)
  except sp.TimeoutExpired:print('CMD-TIMEOUT',self.tag,label);return -1
  end=ms();raw(dict(case=self.tag,start=start,end=end,cmd=' '.join(args),label=label,rc=p.returncode,text=p.stdout,err=p.stderr));text=p.stdout.strip()
  if '--json' in args and text.startswith('{'):
   a=json.loads(text);sel=a.get('selection',{});text=json.dumps([a.get('revision'),a.get('testFileCounts'),sel.get('outcome'),sel.get('testFiles')])
  print('CMD',self.tag,label,p.returncode,end-start,' '.join((text or p.stderr).split())[:580]);return p.returncode
 def hook(self,label,which='post-tool-use'):
  ev={'session-start':'SessionStart','post-tool-use':'PostToolUse','stop':'Stop'}[which];self.ask(label,'hook','codex',which,body=json.dumps(dict(cwd='.',session_id='trial',source='startup',hook_event_name=ev,stop_hook_active=False)))
 def wait(self,label,limit=7000,cwd=None):return self.ask(label,'status','--wait',str(limit),'--json',file,*([peer] if self.pair else []),cwd=cwd)
 def report(self,label):
  self.ask(label+'-state','status','--full');self.ask(label+'-why','why',file+' > check');self.ask(label+'-failures','failures','--json');self.ask(label+'-json','status','--json',file);self.hook(label+'-hook1');time.sleep(.45);self.hook(label+'-hook2');self.snap(label)
 def exported(self,label):
  parts=self.d/('parts'+label);parts.mkdir();bundle=self.d/(label+'.json.gz');self.ask(label+'-export','export','--out',str(bundle));self.ask(label+'-ci','ci','export','--parts',str(parts),'--out',str(parts/'out.json.gz'))
  for path in [bundle,parts/'out.json.gz']:
   if path.exists():
    obj=json.loads(gzip.open(path).read());raw(dict(case=self.tag,label=label,bundle=obj));print('EXPORT',self.tag,label,list(obj),str(obj)[:260])
 def run(self):
  self.ask('start','start');self.hook('register','session-start');kind=self.kind
  if self.pair:
   self.wait('pair',9000);time.sleep(2);self.report('settled');return
  if kind in ['edit','install']:
   self.ask('retry','retry',file);end=clock()+11
   while not self.held.exists() and clock()<end:time.sleep(.02)
   if not self.held.exists():raise RuntimeError('second did not start')
   self.snap('inside');self.hook('inside');
   if kind=='edit':self.body('replacement')
   else:
    pkg=self.r/'node_modules/new-package';pkg.mkdir();(pkg/'package.json').write_text('{"name":"new-package","version":"1.0.0"}');(self.r/'package.json').write_text('{"type":"module","dependencies":{"new-package":"1.0.0"}}')
   print('CHANGED',self.tag,ms());(self.d/'release').touch();self.wait('edited',10000);time.sleep(1.5);self.report('after-edit');return
  self.wait('first',8500);time.sleep(.65);self.report('one')
  if kind=='fail':
   self.body('fixed');self.wait('repair');time.sleep(1);self.report('fixed');self.hook('fixed-last');return
  if kind=='idle':return
  if kind=='suite':
   self.ask('checks','checks');self.hook('stop-check','stop');self.ask('policy','status','--full');self.snap('policy');return
  if kind=='transfer':
   self.wait('again');self.wait('again2');self.exported('before');self.ask('stop1','stop');time.sleep(.5);self.ask('restart','start');time.sleep(1.3);self.ask('cold','status','--json',file);self.snap('cold');self.wait('rewait');self.report('after');self.exported('restarted');p=self.d/'other';self.git('worktree','add','--detach',str(p),'HEAD');self.install(p);self.ask('peer-start','start',cwd=p);time.sleep(1.3);self.ask('peer-snapshot','status','--json',file,cwd=p);self.snap('peer');self.wait('peer-wait',cwd=p);self.snap('peer-after');self.ask('peer-stop','stop',cwd=p);self.ask('retry','retry',file);time.sleep(1.6);self.wait('retried');self.snap('retried');self.ask('fast','run','--fast','--force','--wait');self.snap('fast');return
  if kind=='rollback':
   self.ask('stop1','stop');time.sleep(.5);self.cli=[os.environ['N26'],stable];self.env.pop('SQUEAL_RUNNER_HOST');self.ask('version','--version');self.ask('stable-cold','status','--json',file);self.ask('stable-start','start');time.sleep(1.5);self.ask('stable-state','status','--json',file);self.snap('stable-before');self.wait('stable-wait',10000);self.snap('stable-after');self.ask('stable-stop','stop');time.sleep(.5);self.env['SQUEAL_RUNNER_HOST']=str(host);self.cli=[T/'bins'/self.side];self.ask('return-start','start');time.sleep(1.4);self.ask('return','status','--json',file);self.snap('return');self.wait('return-wait');self.report('final')
rest=[]
for kind in ['cross','nest','shared','common','edit','fail','idle','transfer','suite','rollback','install']:
 for side in (['head','base'] if kind not in ['suite','transfer'] else ['head']):
  x=Trial(side,kind);keep=False
  try:
   x.run()
   if x.pair or kind=='idle':rest.append(x);keep=True
  except Exception:print('PROBE-ERROR',x.tag);traceback.print_exc();x.snap('error')
  finally:
   if not keep:x.ask('stop','stop')
for x in rest:
 x.snap('after-rest');x.ask('after-rest','status','--json',file,*([peer] if x.pair else []));x.wait('last');x.snap('end');x.ask('stop','stop')
