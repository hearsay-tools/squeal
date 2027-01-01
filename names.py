# names.py <binary>: questions in the first part's time, against the same question with the whole list and against a fresh run.
import os,sys,json,time,tempfile,subprocess as sp,concurrent.futures as cf,shutil,traceback
from pathlib import Path
base=Path(os.environ['GITHUB_WORKSPACE']);binary=sys.argv[1];X='x.test.mjs';Y='y.test.mjs'
HOLD='''import fs from 'node:fs';let other=false,emit=process.stdin.emit;
process.stdin.emit=function(event,...args){if(event==='data'){
 let s=String(args[0]);if(s.includes('"zother"'))other=true;
 if(other && fs.existsSync('../armed') && fs.existsSync('../entered') && !fs.existsSync('../blocked') && (s.includes('"testFiles"')||s.includes('"environment"')||s.includes('"invalidate"'))){
 fs.writeFileSync('../blocked','1');const a=new Int32Array(new SharedArrayBuffer(4)),end=Date.now()+25000;
 while(Date.now()<end&&!fs.existsSync('../release'))Atomics.wait(a,0,0,20);fs.writeFileSync('../resumed','1')}}
 return emit.call(this,event,...args)};await import('''+json.dumps(str(base/'plugins/claude-code/dist/cli/squeal.mjs'))+');'
class Repo:
 def __init__(s,kind,shape='plain'):
  s.kind,s.shape=kind,shape;s.h=Path(tempfile.mkdtemp(prefix='n'));s.r=s.h/'repo';s.r.mkdir();h=s.h;vi=kind=='vitest'
  s.env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),SQUEAL_RUNNER_HOST=str(h/'slow.mjs'));(h/'slow.mjs').write_text(HOLD)
  s.put('.gitignore','node_modules/\nlocal.txt\n')
  for d in ('node_modules','items','shadow','sub'):(s.r/d).mkdir()
  for n,b in {'items/one':'1','declared':'ok','local.txt':'ok','package.json':'{"type":"module","flag":true}','dep.mjs':'export const ok=true;','z.spec.mjs':"import test from 'node:test';test('z',()=>{});",'sub/keep':'','shadow/index.js':'export default true;'}.items():s.put(n,b)
  s.cfg={'coverage':{'enabled':False},'lint':{'enabled':False},'inputs':{X:['declared','items/*','local.txt']},'nodeTest':[{'name':'zother','include':['*.spec.mjs']}]}
  if vi:
   for n in ('vitest','@vitest'):(s.r/'node_modules'/n).symlink_to((base/'node_modules'/n).resolve())
   (s.r/'node_modules/pkg').mkdir();s.put('node_modules/pkg/package.json','{"name":"pkg","version":"1.0.0","type":"module","main":"i.js"}');s.put('node_modules/pkg/i.js','export default true;')
   test="include:['*.test.mjs'],globalSetup:['./global.mjs'],setupFiles:['./setup.mjs']"
   s.put('vitest.config.mjs','export default {test:{'+test+'}};' if shape!='projects' else "export default {test:{projects:[{test:{name:'a',env:{GOOD:'1'},"+test+"}},{test:{name:'b',"+test+"}}]}};")
   s.put('global.mjs','export default function setup(){}');s.put('setup.mjs','');intro="import {test} from 'vitest';import shade from './shadow';import pkg from 'pkg';"
   if shape=='projects':intro+="if(process.env.npm_x!==undefined)throw 1;"
   s.fresh=['node',str(base/'node_modules/vitest/vitest.mjs'),'run']
   if shape=='both':s.cfg['nodeTest'].append({'name':'also','include':[X]})
  else:
   s.cfg['nodeTest'].insert(0,{'name':'app','include':['*.test.mjs']});intro="import test from 'node:test';const shade=true,pkg=true;";s.fresh=['node','--test']
   if shape=='both':s.cfg['nodeTest'][1]['include']=['*.spec.mjs',X]
  if shape=='group':s.cfg['checks']=[{'name':'browser','runner':'vitest' if vi else 'node-test','at':'manual','include':[X]}]
  s.body=intro+"import fs from 'node:fs';import{ok}from'./dep.mjs';test('x',()=>{if("+("!process.env.GOOD||" if shape=='projects' else '')+"!pkg||!shade||!ok||!JSON.parse(fs.readFileSync('package.json')).flag||fs.readFileSync('declared','utf8')!='ok'||fs.readFileSync('local.txt','utf8')!='ok'||fs.readdirSync('items').length!==1)throw Error('broken')});test('second',()=>{});"
  s.ybody=intro+"test('y',()=>{throw Error('yellow')});"
  s.mark="if(!fs.existsSync('../compare')){fs.writeFileSync('../entered','1');await new Promise(r=>setTimeout(r,140))}"
  s.put(X,s.body);s.put(Y,s.ybody.replace("throw Error('yellow')",''));s.put('squeal.config.json',json.dumps(s.cfg));(s.r/'alias.mjs').symlink_to(X);(s.r/'lnk').symlink_to('.')
  for j in range(206):s.put('wide%d.test.mjs'%j,intro+"test('wide',()=>{});")
  s.git('init','-q','-b','primary');s.git('add','.');s.git('commit','-qm','before')
  s.git('switch','-qc','other');s.put('dep.mjs','export const ok=false;');s.git('commit','-qam','break');s.git('switch','-q','primary')
  c=s.q('start');assert c.returncode==0,c
  s.q('status','--wait=40000',X,Y);c=s.q('status','--wait=40000',Y);assert c.returncode==0,c
  c=s.q('stop')
  s.put(X,s.body+s.mark+'//edited');s.put(Y,s.ybody);(h/'armed').touch();c=s.q('start');assert c.returncode==0,c
  end=time.monotonic()+15
  while not (h/'blocked').exists():
   assert time.monotonic()<end,'no hold '+s.q('status').stdout[:300];time.sleep(.01)
  s.stands=False
  while time.monotonic()<end and not s.stands:
   v=s.sel(Y);s.stands=v['code']==1 and v.get('othersListed')==False;time.sleep(.05)
 def call(s,*a,cwd=None):return sp.run(a,cwd=cwd or s.r,env=s.env,timeout=60,capture_output=True,text=True)
 def git(s,*a):s.call('git','-c','user.name=T','-c','user.email=t@example.org',*a).check_returncode()
 def q(s,*a,cwd=None):return s.call(binary,*a,cwd=cwd)
 def put(s,n,b):t=s.h/'atomic';t.write_text(b);t.replace(s.r/n)
 def sel(s,*a,cwd=None):
  c=s.q('status','--json',*a,cwd=cwd);v=json.loads(c.stdout);x=v.get('selection') or {};x['rc']=c.returncode;x['err']=c.stderr;x['status']=v;return x
 def held(s):return not (s.h/'resumed').exists()
 def close(s):(s.h/'release').touch();s.q('stop')
def brief(v):return dict(rc=v['rc'],part=v.get('othersListed')==False,outcome=v.get('outcome'),reason=v.get('reason'),files=sorted((f.get('project'),f['path'],f.get('state'),f.get('verdict')) for f in v.get('testFiles',[])))
def questions(job):
 kind,shape=job;tag='%s/%s'%job;s=Repo(kind,shape)
 try:
  Q={'x':[X],'y':[Y],'x y':[X,Y],'absolute':[str(s.r/X)],'dots':['sub/../'+X],'twice':[X,'./'+X],'x wide':[X,'wide3.test.mjs'],'x none':[X,'none.test.mjs'],'x source':[X,'dep.mjs'],'source':['dep.mjs'],'config':['squeal.config.json'],'alias':['alias.mjs'],'linked folder':['lnk/'+X],'case':['X.test.mjs'],'slash':[X+'/'],'folder':['.'],'other project':['z.spec.mjs'],'check':['--check','x',X],'check none':['--check','nothing',X],'check y':['--check','y',Y],'check second':['--check','second',X],'51 names':[X]+['wide%d.test.mjs'%j for j in range(50)],'from sub':['../'+X]}
  first={}
  for wait in ((),('--wait=700',)):
   for n,a in Q.items():
    v=s.sel(*wait,*a,cwd=s.r/'sub' if n=='from sub' else None);first[n,bool(wait)]=v
  glob=s.sel();text=s.q('status').stdout;named=s.q('status',X);held=s.held()
  (s.h/'release').touch();c=s.q('status','--wait=40000',X,Y,'wide3.test.mjs')
  end=time.monotonic()+40
  while time.monotonic()<end and s.sel('z.spec.mjs')['rc']:time.sleep(.3)
  bad=0
  for (n,w),v in first.items():
   a=Q[n];u=s.sel(*(('--wait=9000',) if w else ()),*a,cwd=s.r/'sub' if n=='from sub' else None);p,q=brief(v),brief(u)
   wrong=p['rc'] in (0,1) and (p['rc']!=q['rc'] or p['files']!=q['files'] or p['outcome']!=q['outcome'])
   plain=p['rc'] in (0,1) and not p['part'];bad+=wrong or plain
   if (not w) or wrong or plain:print(tag,'Q',n,'wait' if w else 'plain','first',p['rc'],'part' if p['part'] else '-',p['outcome'],p['reason'],'| whole',q['rc'],q['outcome'],q['reason'],len(q['files']),'files','WRONG %s %s'%(p,q) if wrong or plain else '',flush=True)
  print(tag,'held all the time',held,'stood',s.stands,'bad',bad);print(tag,'GLOBAL rc',glob['rc'],json.dumps({k:glob['status'].get(k) for k in ('testFileCounts','testFilesListed','runnerPartPending')}),'\n',text[:700],'\nNAMED',named.returncode,named.stdout[:900],flush=True)
  return bad,held and s.stands
 except Exception:print('ERROR',tag,traceback.format_exc()[-1200:],flush=True);return 0,False
 finally:s.close()
def moves(job):
 kind,m=job;s=None
 try:
  s=Repo(kind);r=s.r;vi=kind=='vitest'
  before=s.sel(X);assert s.stands,'not standing'
  if m=='global':s.put('global.mjs',"export default function setup(){throw Error('setup')}")
  if m=='setup':s.put('setup.mjs',"throw Error('setup')")
  if m=='config':s.put('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],setupFiles:['./bad.mjs']}};")
  if m=='lock':s.put('pnpm-lock.yaml',"lockfileVersion: '9.0'\n")
  if m=='installed':s.put('node_modules/pkg/i.js','export default false;');s.put('node_modules/pkg/package.json','{"name":"pkg","version":"2.0.0","type":"module","main":"i.js"}');s.put('node_modules/.package-lock.json','{"x":1}')
  if m=='folder':s.put('items/two','2')
  if m=='ignored':s.put('local.txt','bad')
  if m=='shadow':s.put('shadow.js','export default false;')
  if m=='gone':(r/'dep.mjs').rename(s.h/'gone')
  if m=='test gone':(r/X).rename(s.h/'gone')
  if m=='renamed':(r/X).rename(r/'w.test.mjs')
  if m=='project':s.cfg['nodeTest'].append({'name':'late','include':[X]});s.put('squeal.config.json',json.dumps(s.cfg))
  if m=='group':s.cfg['checks']=[{'name':'browser','runner':'vitest' if vi else 'node-test','at':'manual','include':[X]}];s.put('squeal.config.json',json.dumps(s.cfg))
  if m=='commit':s.git('commit','-qam','edited')
  if m=='empty commit':s.git('commit','--allow-empty','-qm','empty')
  if m=='switch':s.git('switch','-q','other')
  if m=='merge':s.git('merge','-q','--ff-only','other')
  if m=='rebase':s.git('commit','-qam','edited');s.git('rebase','-q','other')
  if m=='reset':s.git('checkout','-q','other','--','dep.mjs')
  if m=='conflict':
   s.git('commit','-qam','edited');s.git('switch','-q','other');s.put(X,s.body+'//theirs');s.git('commit','-qam','theirs');s.git('switch','-q','primary');s.call('git','-c','user.name=T','-c','user.email=t@example.org','merge','-q','other')
  out=[]
  for a in ([],['--wait=900']):
   v=s.sel(*a,X);p=brief(v);held=s.held();truth=None
   if p['rc']==0:
    o=s.h/('snap%d'%len(out));shutil.copytree(r,o/'r',symlinks=True,ignore=shutil.ignore_patterns('.git'));(o/'compare').touch();truth=s.call(*s.fresh,X,cwd=o/'r').returncode
   out.append((p['rc'],p['part'],held,truth,p['reason']))
  bad=sum(rc==0 and t!=0 for rc,_,_,t,_ in out);print('MOVE',kind,m,'before',before['rc'],before.get('othersListed')==False,'after',out,'WRONG' if bad else '',flush=True);return bad,True
 except Exception:print('ERROR',job,traceback.format_exc()[-900:],flush=True);return 0,False
 finally:
  if s:s.close()
qs=[('node','plain'),('vitest','plain'),('node','both'),('vitest','both'),('vitest','projects'),('node','group'),('vitest','group')]
common=['lock','folder','ignored','gone','test gone','renamed','project','group','commit','empty commit','switch','merge','rebase','reset','conflict'];ms=[('node',m) for m in common]+[('vitest',m) for m in common+['global','setup','config','installed','shadow']]
with cf.ThreadPoolExecutor(3) as pool:
 a=list(pool.map(questions,qs));b=list(pool.map(moves,ms))
print('QUESTIONS',len(a),'valid',sum(ok for _,ok in a),'bad',sum(x for x,_ in a),'| MOVES',len(b),'valid',sum(ok for _,ok in b),'wrong passes',sum(x for x,_ in b))
