from probe import *
import traceback,itertools
CONFIG={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'lint':{'enabled':False}}
TEST="""import {it} from 'vitest';import fs from 'node:fs';it('reader',async()=>{
const path=fs.readFileSync('ptr','utf8');let x='';try{x=fs.readFileSync(path,'utf8')}catch(e){x=e.code}
fs.appendFileSync('../seen',x+'\\n');if(path!=='seed')while(!fs.existsSync('../gate'))await new Promise(r=>setTimeout(r,5));
if(x!=='P'&&x!=='EACCES'&&x!=='again')throw Error('wrong '+x);
},20000);"""
def run(item):
 no,(kind,verb,delay)=item;ignored=(no//3)%2==1;d=('ign' if ignored else 'src')+'/a';name=d+'/next';b=Bed('merged');r=b.r;folder=r/d;f=r/name;seen=b.base/'seen';gate=b.base/'gate';free=b.home/'free1';msg=[no,kind,verb,delay,'ignored' if ignored else 'plain'];out=lambda *a:print(' '.join(map(str,[*msg,*a])),flush=True)
 try:
  b.simple();(r/'node_modules/vitest').symlink_to((src/'node_modules/vitest').resolve());b.put('squeal.config.json',json.dumps(CONFIG));b.put('vitest.config.mjs',"export default {test:{include:['test/*.test.mjs'],cache:false,maxWorkers:1}};");b.put('ptr','seed');b.put('seed','P');b.put('test/a.test.mjs',TEST);b.put(name,'P');b.put('alternate/next','P');b.init();b.start('P');sleep(.15)
  if kind=='open':folder.chmod(0)
  before=len(lines(seen));b.put('ptr',name);assert wait(lambda:len(lines(seen))>before,12),('not entered',b.say('status','--full')[:700]);got=lines(seen)[-1];assert got==('EACCES' if kind=='open' else 'P'),got
  b.gate(1,verb,'gate');b.put('trigger','x');(r/'empty').mkdir();assert wait(lambda:b.hits.exists(),3),('git missed',lines(b.calls)[-20:]);a=len(lines(b.calls))
  if kind=='swap':folder.rename(r/'old');(r/'alternate').rename(folder)
  if kind=='replace':folder.rename(b.base/'old');folder.mkdir();f.write_text('P')
  if kind=='close':fd=os.open(f,os.O_WRONLY);folder.chmod(0)
  if kind=='open':folder.chmod(0o755)
  t=now();early=no%2==0
  if early:gate.touch();free.touch()
  sleep(delay/1000)
  if kind=='close':os.write(fd,b'F');os.close(fd);folder.chmod(0o755)
  else:f.write_text('F')
  delta=round(1000*(now()-t),2)
  if not early:free.touch();gate.touch()
  t=now();right=wait(lambda:b.vec()=='F',10);lat=round(1000*(now()-t));sleep(.2)
  states=b.sql("select r.revision,r.outcome from results r join checks c on r.check_id=c.id where c.kind='test' order by r.recorded_at");runs=b.sql('select revision,end_state from runs order by started_at');s=lines(seen);vec=b.vec();good=right and vec=='F' and s[-1]=='F';lateP=[rev for rev,v in states if v=='pass' and rev>0]
  if not good or lateP:out('INVESTIGATE',vec,s,runs,states,repr(b.say('status','--full','test/a.test.mjs')[:1200]))
  if not good:out('MISSED');return
  # Only after the first verdict has been saved. Is the new input now watched?
  f.write_text('again');again=wait(lambda:b.vec()=='P',8);out('ROW',int(early),delta,lat,got,','.join(s),len(lines(b.calls))-a,len(lateP),again,lines(b.hits)[0])
  if not again:out('NO_RECOVERY',repr(b.say('status','--full')[:800]))
 except Exception:out('ERROR',repr(traceback.format_exc()))
 finally:
  if folder.exists():folder.chmod(0o755)
  gate.touch();free.touch();b.end()
items=list(enumerate(itertools.product(['swap','replace','open','close'],['status','ls-files','check-ignore'],[0,5,20,45,75,100])))
with ThreadPoolExecutor(4) as pool:list(pool.map(run,items))
