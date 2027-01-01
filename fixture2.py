import os,subprocess as sp,threading,concurrent.futures as cf,time,json,tempfile,sys
from pathlib import Path
root=Path.cwd(); sq=root/'rust/target/debug/squeal'; d='d.test.mjs'
def run1(pair):
 group,ask=pair
 h=Path(tempfile.mkdtemp()); r=h/'r';r.mkdir();env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h))
 def cmd(*a):return sp.run(a,cwd=r,env=env,timeout=70,text=True,capture_output=True)
 def put(n,s):
  x=h/'new';x.write_text(s);x.replace(r/n)
 def call(*a):
  c=cmd(sq,*a);return (c.returncode,(c.stdout+c.stderr).strip())
 def count(n):return (h/n).read_text() if (h/n).exists() else ''
 def log(*a):print(sys.argv[1],group,ask,*a,flush=True)
 cfg={'coverage':{'enabled':False}}
 if group=='browser':cfg.update(checks=[dict(name=group,runner='vitest',at='manual')])
 put('squeal.config.json',json.dumps(cfg));put('.gitignore','node_modules/\nout/\n');put('package.json','{"type":"module"}');put('vitest.config.mjs',"export default {test:{globals:true,testTimeout:30000,include:['*.test.mjs']}};")
 (r/'out').mkdir();(r/'node_modules').mkdir()
 for n in ('vitest','@vitest'):(r/'node_modules'/n).symlink_to((root/'node_modules'/n).resolve())
 put('src.mjs','export const ok=true;');put('out/x','before')
 common="import fs from 'node:fs';import{ok}from'./src.mjs';"
 put(d,common+"test('short',async()=>{if(!ok)fs.writeFileSync('out/x','after');fs.readFileSync('out/x');await new Promise(r=>setTimeout(r,2400));fs.appendFileSync('../ends',ok?'p':'f');if(!ok)throw Error('ouch')});")
 put('e.test.mjs',common+"test('long',async()=>{fs.appendFileSync('../begun',ok?'p':'f');await new Promise(r=>setTimeout(r,7200));fs.appendFileSync('../slow',ok?'p':'f')});")
 cmd('git','init','-q');cmd('git','add','.');cmd('git','-c','user.name=T','-c','user.email=t@example.org','commit','-qm','initial')
 try:
  if sys.argv[1]=="stable":log("start",call("start"))
  c,s=call('run',group,'--wait','45000');assert c==0,(c,s)
  time.sleep(2);before=count('ends');put('src.mjs','export const ok=false;')
  if group=='browser':log('initial request',call('run',group))
  end=time.monotonic()+30
  while count('ends')==before and time.monotonic()<end:time.sleep(.03)
  time.sleep(.8);plain=call('status');named=call('status',d);log('window',count('ends'),count('begun'),count('slow'),'status',plain,'named',named)
  args={'wait':['status','--wait','40000',d],'retry':['retry',d,'--reason','environment'],'run':['run',group,d]}[ask]
  log('request',call(*args));time.sleep(13);log('counts before, after, slow',before,count('ends'),count('slow'),'final',call('status',d))
 finally:call('stop')
with cf.ThreadPoolExecutor(3) as pool:list(pool.map(run1,[(g,a) for a in ('wait','retry','run') for g in ('tests','browser')]))
