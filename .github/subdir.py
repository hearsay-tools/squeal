from w import *
import traceback,uuid
mode=sys.argv[1];remote='away' in mode;shared='shared' in mode
conf=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False))
A='test/target.test.mjs';M='src/mode.mjs';peer='foreign/V1StGXR8_Z5jdHi6B-myT/ssr';old=peer+'/input'
s=World('real',{M:'export default 0;',old:'good'},conf,{} if remote else None);r=s.trees[0]
session=str(uuid.uuid4());ran=s.b/'ran';ran.touch()
s.put('vitest.config.mjs',"import fs from 'node:fs'; import path from 'node:path';let d=path.resolve('out/tmp');fs.mkdirSync(d,{recursive:true});process.env.TMPDIR=d;export default {test:{include:['test/**/*.test.mjs'],testTimeout:15000}};\n")
s.put(A,T+"""import fs from 'node:fs'; import mode from '../src/mode.mjs';
it('combined-266',async()=>{
 let tmp=fs.mkdtempSync('EXT/pkg-');let file=tmp+'/oops.mjs';fs.writeFileSync(file,'export default (;');
 let caught=await import(/* @vite-ignore */ file).then(()=>false,()=>true);
 let val=fs.readFileSync('PEER/input','utf8'), list=fs.readdirSync('PEER');
 let broken=mode%2===1||val.startsWith('bad')||list.includes('new');
 if(broken){
   for(let kind of ['sync','callback','promise']) {
    let dir='out/'+kind+'-'+crypto.randomUUID();
    if(kind==='sync')fs.mkdirSync(dir,{recursive:true});
    if(kind==='callback')await new Promise((ok,no)=>fs.mkdir(dir,{recursive:true},e=>e?no(e):ok()));
    if(kind==='promise')await fs.promises.mkdir(dir,{recursive:true});
    fs.writeFileSync(dir+'/output','shot');expect(fs.readFileSync(dir+'/output','utf8')).toBe('shot');
   }
   SHARED
 }
 fs.appendFileSync('RAN',JSON.stringify({mode,broken,caught,where:process.cwd()==='ROOT'?'local':'away'})+'\\n');
 expect(caught).toBe(true);expect(broken).toBe(false);
});
""".replace('EXT',str(s.b)).replace('PEER',peer).replace('ROOT',str(r)).replace('RAN',str(ran)).replace('SHARED',"fs.mkdirSync('out/screens',{recursive:true});fs.readdirSync('out/screens');fs.writeFileSync('out/screens/'+crypto.randomUUID(),'x');" if shared else ''))
s.put('out/screens/start','first');s.g('add','.');s.g('commit','-qm','case');time.sleep(2)
def hook(first=False):
 ev,h=('SessionStart','session-start') if first else ('PostToolBatch','post-tool-batch');data=dict(cwd=str(r),session_id=session,hook_event_name=ev,permission_mode='default')
 if first:data['source']='startup'
 else:data['tool_calls']=[dict(tool_name='Read',tool_input=dict(file_path=str(r/M)),tool_use_id=str(uuid.uuid4()),tool_output='ok',tool_output_error=False)]
 p=sp.run([s.bin,'hook','claude-code',h],env=dict(s.env,CLAUDE_PROJECT_DIR=str(r)),cwd=r,input=json.dumps(data),text=True,capture_output=True,timeout=10)
 try:msg=json.loads(p.stdout)['hookSpecificOutput']['additionalContext']
 except:msg=(p.stdout+p.stderr).strip()
 if msg:log('HOOK',ev,json.dumps(msg)[:1300])
 return msg
def run(n,p,v,expect):
 start=len(ran.read_text().splitlines());s.put(p,v);log('EDIT',n,p);t=time.monotonic();news=[];seen=[];want='fail' if expect else 'pass';got=False;other=0;last=0
 while time.monotonic()-t<22:
  rows=ran.read_text().splitlines()[start:];state=s.store().get(A);dt=round(time.monotonic()-t,2)
  if len(rows)>last:last=len(rows);other=dt
  if not seen or seen[-1][1]!=state:seen.append((dt,state))
  if rows and (state==want or (expect and state=='stale' and s.q("select 1 from transitions where kind='pass-to-fail' and revision=?",n))):got=True
  if dt-other>1 and got and dt>3:break
  time.sleep(.10)
 for i in range(4):news.append(hook());time.sleep(.45)
 rows=[json.loads(a) for a in ran.read_text().splitlines()[start:]];lines=[l for msg in news for l in msg.splitlines() if 'combined-266' in l];log('STORY',n,rows,'seen',seen,'current',s.store(),'lines',lines)
 log('SQL',n,s.q("select t.id,t.kind,t.revision from transitions t join checks c on c.id=t.check_id where c.test_path=? order by t.id",A))
 check(rows and all(a['where']==('away' if remote else 'local') and a['caught'] and a['broken']==expect for a in rows),'test ran '+str(n));check(got and (s.store().get(A)==want or (expect and s.store().get(A)=='stale')),'store '+str(n));check(len([l for l in lines if re.search(r'\b'+want.upper()+r'\s+',l)])==1,'one delivery '+str(n))
 if not got:log('STATUS',s.sq('status','--full')[:3]);s.dump()
try:
 s.start();ready=s.until({A:'pass'},40);check(ready is not None,'baseline',ran.read_text());time.sleep(1);hook(True);hook();
 run(1,peer+'/new/entry','x',True)
except Exception:traceback.print_exc();bad.append('exception');s.dump()
finally:log('STOP',s.sq('stop')[:2])
end()
