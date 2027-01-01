from program import *
import random
mode=label
# Shell script on the validation PATH, not the editor's Git. Disturb only one native membership call.
wrap='''#!/bin/sh
D=DIR
case " $* " in
 *' status '*|*' ls-files '*)
   if [ -e "$D/armed" ] && /bin/mv "$D/armed" "$D/used" 2>/dev/null; then
     echo "$*" > "$D/hit"
     case MODE in
       fail) echo 'fatal: could not read index' >&2;exit 128;;
       late) /bin/sleep 1.8;;
     esac
   fi;;
esac
exec /usr/bin/git "$@"
'''

def cold(f):
 c=f.base/'cold';shutil.copytree(f.path,c,ignore=shutil.ignore_patterns('.git','node_modules')); (c/'node_modules').mkdir();(c/'node_modules/vitest').symlink_to(root/'node_modules/vitest')
 sp.run(['/usr/bin/git','init','-q'],cwd=c,env=f.env,check=True)
 for file in f.git('ls-files','-z').stdout.split('\0'):
  if file:sp.run(['/usr/bin/git','add','-f','--',file],cwd=c,env=f.env,check=True)
 z=sp.run(['node','node_modules/vitest/vitest.mjs','run','--reporter=json','--outputFile=../result.json','--no-file-parallelism'],env=f.env,cwd=c,capture_output=True,text=True,timeout=40)
 try:
  rows=json.loads((c.parent/"result.json").read_text())['testResults'];return {Path(r['name']).name:r['assertionResults'][0]['status'] for r in rows}
 except Exception:raise RuntimeError('cold',z.stdout[-400:],z.stderr[-400:])

def separate(i):
 seed=1196000+i;r=random.Random(seed);f=Fixture('fresh');fault=mode in ['late','fail'];hit=f.base/'hit';arm=f.base/'armed'
 if fault:
  script=f.base/'git';script.write_text(wrap.replace('DIR',str(f.base)).replace('MODE',mode));script.chmod(0o700);f.env['PATH']=str(f.base)+':'+f.env['PATH']
 f.put('squeal.config.json','{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}');f.put('value.txt','1'); f.put('.gitignore','node_modules/\n'+('gen/\n' if i%2 else ''));f.put('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],cache:false}}")
 for name,want in [('a','x'),('b','1')]:
  f.put(name+'.test.mjs',"""import fs from 'node:fs'; import {it,expect} from 'vitest';
it('work',async()=>{const x=Number(fs.readFileSync('value.txt','utf8')); const file=process.cwd()+'/gen/NAME.mjs';fs.writeFileSync(file,'export default '+x); const mod=await import(/* @vite-ignore */ file);
fs.appendFileSync('../count', JSON.stringify(['NAME',x,mod.default])+'\\n');expect(mod.default).toBe(WANT)})""".replace('NAME',name).replace('WANT',want))
 f.git('add','-A');f.git('commit','-qm','before')
 def reads():return [json.loads(l) for l in f.log.read_text().splitlines()] if f.log.exists() else []
 try:
  f.run(binary,'start');f.hook(True);t=now()
  while now()-t<15 and len(set(v[0] for v in reads()))<2:time.sleep(.02)
  time.sleep(r.uniform(.01,.20));
  if fault:arm.touch()
  f.put('value.txt','2');f.hook();t=now()
  while now()-t<12 and len(set(v[0] for v in reads() if v[1]==2))<2:time.sleep(.05)
  f.idle(2,2);f.hook();first=f.snapshot();time.sleep(40);f.hook();log=reads();end=f.snapshot();expected=cold(f);assert expected=={'a.test.mjs':'passed','b.test.mjs':'failed'},expected
  bad=[['key',p,out] for _,p,out,cur in end['saved'] if out=='pass' or cur and p=='a.test.mjs'];bad+=[['false',p] for _,p,out,*_ in end['states'] if out=='fail' and p=='a.test.mjs'];bad+=[['shown',p] for _,p,state,out in end['status'] if state=='current' and (out=='pass' or p=='a.test.mjs')]
  print('CASE',json.dumps(dict(seed=seed,act='separate',ignored=bool(i%2),hit=hit.read_text().strip()[:50] if hit.exists() else None,log=log,cold=expected,initial=first['states'],status=end['status'],saved=end['saved'],seen=end['states'],heard=end['heard'],problems=bad)),flush=True);return bad
 finally:f.stop()

def sequence(i):
 if i>=60:return separate(i)
 seed=1196000+i;r=random.Random(seed); act=['free','tracked','source','hand','stage','unstage','ignore','reveal','second','branch','restart','undo'][i%12]
 f=Fixture('s'+str(i));m='gen/a.mjs';mark=f.base/'go';hit=f.base/'hit';arm=f.base/'armed';enter=f.base/'enter';events=[]; n=1+(act=='second'); fault=mode in ['late','fail']
 if fault:
  script=f.base/'git';script.write_text(wrap.replace('DIR',str(f.base)).replace('MODE',mode));script.chmod(0o700); f.env['PATH']=str(f.base)+':'+f.env['PATH']
 def src(x,j):f.put('src.mjs','export default '+str(x)+'; //'+str(seed)+'-'+str(j))
 def gate():
  for k in range(600):
   if enter.exists():return True
   time.sleep(.025)
  return False
 def data(name,x):f.put(name,str(x))
 def edit(name,x):data(name,x);events.append(name+':'+str(x))
 def setmodule(x):edit(m,'export default '+str(x))
 def git(*args):f.git(*args);events.append(' '.join(args))
 src(0,0);data('tracked',0);data('other',0);f.put('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],cache:false}}")
 body='''import fs from 'node:fs'; import {it,expect} from 'vitest';import src from './src.mjs';
it('work',async()=>{const v=src+Number(fs.readFileSync('tracked','utf8'))+Number(fs.readFileSync('free','utf8'))+Number(fs.readFileSync('other','utf8'));
const file=process.cwd()+'/gen/a.mjs';fs.appendFileSync('../count','NAME\\n');fs.writeFileSync(file,'export default '+v+'; //'+process.hrtime.bigint());
BEFORE
const mod=await import(/* @vite-ignore */ file);
AFTER
expect(mod.default).toBe(0)},30000)'''
 # The gate is outside either tree, released before any cold comparison.
 pause="fs.writeFileSync('../enter','');while(!fs.existsSync('../go'))await new Promise(r=>setTimeout(r,12));"
 for name in ['a','b'][:n]:
  before=(act=='hand' or r.choice([True,False]));f.put(name+'.test.mjs',body.replace('NAME',name).replace('BEFORE',pause if before else '').replace('AFTER','' if before else pause))
 if act=='reveal':f.put('.gitignore','node_modules/\ngen/\n')
 if act=='unstage':setmodule(0)
 f.git('add','-A');f.git('commit','-qm','main');f.git('switch','-qc','other');data('other',0 if (i//12)%2 else 1);f.put('feature','added');f.git('add','other','feature');f.git('commit','-qm','other');f.git('switch','-q','main')
 data('free',0);bad=act in ['free','tracked','source','undo','stage','unstage','ignore','reveal','restart'] or i%12==8 and i//12%2
 if act in ['free','tracked']:data(act,1)
 if act in ['hand','second','restart','undo'] and i%3!=1:setmodule(7)
 try:
  f.start(n);src(int(bad and act not in ['free','tracked']),1);events.append('src');
  if not gate():raise RuntimeError('missed gate',f.snapshot())
  if fault:arm.touch()
  time.sleep(r.uniform(0,.15))
  if act in ['free','tracked']:edit(act,0)
  elif act in ['source','undo']:src(0,0 if act=='undo' else 2);events.append('back')
  elif act=='hand':setmodule(8)
  elif act=='stage':git('add','-f',m)
  elif act=='unstage':git('rm','--cached','--',m)
  elif act=='ignore':edit('.gitignore','node_modules/\ngen/\n')
  elif act=='reveal':edit('.gitignore','node_modules/\n')
  elif act=='branch':git('switch','-q','other')
  if fault: f.put('marker',str(seed))
  time.sleep(r.uniform(.03,.24));mark.touch();f.hook();f.idle(n,n);f.hook();initial=f.snapshot()
  if act=='restart':f.stop();f.start(n);events.append('restart')
  # Some sequences end at this cut, others change inputs between runs as well.
  if act in ['restart','ignore','reveal','stage','unstage'] or i//12 in [1,3]:
   if i//12 in [1,3]:setmodule(6)
   if act=='stage' and i//12%2:git('restore','--staged','--','gen/a.mjs')
   if act=='unstage' and i//12%2:git('add','-f',m)
   if act=='branch':git('switch','-q','main')
   src(0,3);events.append('repair');f.hook();f.idle(n,n);f.hook()
  end=f.snapshot();expected=cold(f);f.hook();end2=f.snapshot()
  assert len(expected)==n and len(end2['status'])==n,(end2,expected)
  assert all(x in ['passed','failed'] for x in expected.values()),expected
  def check(s):
   issues=[]
   for _,p,result,valid,*rest in s['states']:
    if result=='fail' and expected[p]=='passed':issues.append('stuck:'+p)
    if result=='fail' and act=='stage' and i//12%2==0:issues.append('tracked:'+p)
    if result=='pass' and valid=='current':issues.append('current:'+p)
   for _,p,result,current in s['saved']:
    if result=='pass':issues.append('saved:'+p)
   for _,p,state,result in s['status']:
    if state=='current' and result=='pass':issues.append('shown:'+p)
   return issues
  bad=check(end2);hitcmd=hit.read_text().split('--porcelain')[0].strip()[:35] if hit.exists() else None
  if bad and mode!='mutant':
   time.sleep(6);f.hook();final=f.snapshot();bad=check(final); print('DETAIL',seed,events,expected,json.dumps([initial,end2,final]),flush=True)
  print('CASE',json.dumps(dict(seed=seed,act=act,hit=hitcmd,exec=end2['exec'],cold=expected,status=end2['status'],heard=end2['heard'],saved=end2['saved'],seen=[(x[1],x[2]) for x in end2['states']],before=[(x[1],x[2]) for x in initial['states']],problems=bad)),flush=True)
  return bad
 finally:
  mark.touch();f.stop()
if __name__=='__main__':
 beg=int(sys.argv[2]);last=int(sys.argv[3]);issues=[];errors=[]
 with concurrent.futures.ThreadPoolExecutor(4) as pool:
  runs={pool.submit(sequence,i):i for i in ([16,40] if beg==16 else range(beg,last))}
  for z in concurrent.futures.as_completed(runs):
   try:
    bad=z.result()
    if bad:issues.append((runs[z],bad))
   except Exception as e:traceback.print_exc();errors.append(runs[z])
 print('END',mode,beg,last,issues,errors,flush=True)
