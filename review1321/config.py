from probe import *
import traceback,itertools
side=sys.argv[1]
lock=threading.Lock()
READ="import fs from 'node:fs';const mode=fs.readFileSync('data/mode.txt','utf8');fs.appendFileSync('../modes',mode+'\\n');"
TEST="import {it} from 'vitest';import fs from 'node:fs';it('a',()=>{fs.appendFileSync('../seen',process.env.MODE+'\\n');if(process.env.MODE!=='good')throw Error('wrong mode '+process.env.MODE)});"
def run(k):
 b=Bed(side,hot=False);r=b.r;start=now()
 if side=='stable':b.squeal=[str(src/'stable/plugins/claude-code/bin/squeal')];b.env.pop('SQUEAL_RUNNER_HOST')
 def log(*x):
  with lock:print(side,k,round(now()-start,3),*x,flush=True)
 def snap():return (b.vec() or '-',b.sql('select substr(key,1,16),revision,pending from test_file_keys'),lines(b.base/'modes'),lines(b.base/'seen'),b.sql('select revision,end_state from runs order by started_at'))
 def status(n,wait=False):
  cmd=['status','--full']+(['--wait','20000'] if wait else [])+['test/a.test.mjs']; t=now();a=b.say(*cmd);log('STATUS',n,round(now()-t,3),repr(a[:4500]))
 try:
  b.simple();cfg=dict(CFG);cfg.pop('nodeTest');cfg.pop('inputs')
  if k.startswith('declared'):cfg['inputs']={'test/a.test.mjs':['data/mode.txt']}
  (r/'node_modules/vitest').symlink_to((src/'node_modules/vitest').resolve());b.put('data/mode.txt','good');b.put('squeal.config.json',json.dumps(cfg));b.put('test/a.test.mjs',TEST)
  if k in ['global','setup']:
   opt='globalSetup' if k=='global' else 'setupFiles';b.put('vitest.config.mjs',"export default {test:{include:['test/*.test.mjs'],cache:false,maxWorkers:1,"+opt+":[\"./load.mjs\"]}};")
   b.put('load.mjs',READ.replace('const mode=',('export default function boot(){const mode=' if k=='global' else 'const mode='))+"process.env.MODE=mode;"+('}' if k=='global' else ''))
  else:b.put('vitest.config.mjs',READ+"export default {test:{include:['test/*.test.mjs'],cache:false,maxWorkers:1,env:{MODE:mode}}};")
  b.init();b.start('P');sleep(.65);log('INITIAL',snap());start=now();b.put('data/mode.txt','bad');last=None;points=[3,6,15,30,60,90,119,123,150];limit=150 if k.startswith('declared') else 90
  if k=='restart':
   sleep(2);log('BEFORE',snap());log('STOP',repr(b.say('stop')[:420]));b.db.close();b.db=None;sleep(.35);b.sq(r,'start',wait=45);log('RESTART',snap());start=now()
  while True:
   s=snap()
   if s!=last:log('CHANGE',s);last=s
   t=now()-start
   if points and t>=points[0]:
    n=points.pop(0);log('SAMPLE',n,s)
    if k!='declaredquiet' or n==150:status(n,k=='declaredwait' and n==6)
   if t>=limit:break
   sleep(.06 if t<5 or 118<t<125 else .19)
  log('FINAL',snap());b.end();b.db=None
  p=sp.run(['node',str(src/'node_modules/vitest/vitest.mjs'),'run','test/a.test.mjs'],cwd=r,env=b.env,capture_output=True,text=True,timeout=30);log('FRESH',p.returncode,'wrong mode bad' in p.stdout+p.stderr,lines(b.base/'modes'),lines(b.base/'seen'))
 except Exception:
  log('ERROR',repr(traceback.format_exc()));b.end();raise
with ThreadPoolExecutor(7) as pool:list(pool.map(run,['declared','declaredquiet','declaredwait','config','restart','global','setup']))
