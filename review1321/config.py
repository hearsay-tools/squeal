from probe import *
import traceback,itertools

def run(args):
 side,declared=args;b=Bed(side);r=b.r;folder=r/'data';log=lambda *x:print(' '.join(map(str,[side,declared,*x])),flush=True)
 try:
  if side=='base':b.env['SQUEAL_RUNNER_HOST']=str(src/'baseline/plugins/claude-code/dist/cli/squeal.mjs')
  b.simple();cfg=dict(CFG);cfg.pop('nodeTest');cfg.pop('inputs')
  if declared:cfg['inputs']={'test/a.test.mjs':['data/mode.txt']}
  (r/'node_modules/vitest').symlink_to((src/'node_modules/vitest').resolve());b.put('data/mode.txt','good');b.put('squeal.config.json',json.dumps(cfg));b.put('vitest.config.mjs',"import fs from 'node:fs';const mode=fs.readFileSync('data/mode.txt','utf8');fs.appendFileSync('../modes',mode+'\\n');export default {test:{include:['test/*.test.mjs'],cache:false,maxWorkers:1,env:{MODE:mode}}};");b.put('test/a.test.mjs',"import {it} from 'vitest';import fs from 'node:fs';it('a',()=>{fs.appendFileSync('../seen',process.env.MODE+'\\n');if(process.env.MODE!=='good')throw Error('wrong mode '+process.env.MODE)});");b.init();b.start('P');sleep(.5)
  def report(k):
   status=b.say('status','--full','test/a.test.mjs');log(k,b.vec(),b.sql('select substr(key,1,16),revision from test_file_keys'),lines(b.base/'modes'),lines(b.base/'seen'),repr(status[:335]))
  report('initial');b.put('data/mode.txt','bad');sleep(3);report('changed');sleep(3);report('still');b.end();b.db=None
  p=sp.run(['node',str(src/'node_modules/vitest/vitest.mjs'),'run','test/a.test.mjs'],cwd=r,env=b.env,capture_output=True,text=True,timeout=30);log('FRESH',p.returncode,'wrong mode bad' in p.stdout+p.stderr,lines(b.base/'modes'),lines(b.base/'seen'))
 except Exception:log('ERROR',repr(traceback.format_exc()));b.end()
with ThreadPoolExecutor(3) as pool:list(pool.map(run,itertools.product(['base','old','head'],[False,True])))
