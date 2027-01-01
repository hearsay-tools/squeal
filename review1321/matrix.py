from probe import *
import traceback,itertools
control="import test from 'node:test';import fs from 'node:fs';test('z',()=>{fs.appendFileSync('../z','z\\n')});"
other="import {it} from 'vitest';import fs from 'node:fs';it('m',()=>{fs.appendFileSync('../m','m\\n')});"
reads="""let x='';try{x=fs.readFileSync('data/nest/x.mjs','utf8')}catch(e){if(e.code!=='ENOENT')throw e}if(x.includes('bad'))throw Error('bad')"""
glob="""const matches=import.meta.glob('../data/**/*.mjs',{eager:true});if(Object.values(matches).some(m=>m.default==='bad'))throw Error('bad')"""
setup="""export default async function boot(){try{const {default:v}=await import('./data/nest/x.mjs');process.env.GOT=v}catch{}}"""
def run(args):
 side,k=args;b=Bed(side);r=b.r;folder=r/'data/nest';log=lambda *x:print(' '.join(map(str,[side,k,*x])),flush=True)
 try:
  b.simple();folder.mkdir(parents=True);cfg=dict(CFG);cfg.pop('inputs');b.put('test/z.test.mjs',control)
  if k in ['direct','rules']:
   cfg['inputs']={'test/a.test.mjs':['data/nest/x.mjs' if k=='direct' else 'data/**/x.mjs']};b.put('test/a.test.mjs',"import test from 'node:test';import fs from 'node:fs';test('a',()=>{fs.appendFileSync('../a','a\\n');"+reads+"});")
  else:
   (r/'node_modules/vitest').symlink_to((src/'node_modules/vitest').resolve());b.put('vitest.config.mjs',"export default {test:{include:['test/*.spec.mjs'],cache:false,maxWorkers:1,"+("globalSetup:['./init.mjs']" if k=='project' else '')+"}};");b.put('test/m.spec.mjs',other)
   if k=='project':b.put('init.mjs',setup)
   else:b.put('data/ok.mjs',"export default 'fine'")
   b.put('test/a.spec.mjs',"import {it} from 'vitest';import fs from 'node:fs';it('a',()=>{fs.appendFileSync('../a','a\\n');"+(glob if k=='glob' else "if(process.env.GOT==='bad')throw Error('bad')")+"});")
  b.put('squeal.config.json',json.dumps(cfg));b.init();b.start('PP' if k in ['direct','rules'] else 'PPP')
  def snapshot():
   states=b.sql("select c.full_name,case when s.validity='current' then substr(s.outcome,1,1) else '-' end from known_states s join checks c on s.check_id=c.id where c.kind='test' order by c.full_name");keys=b.sql("select substr(path,6,1),coalesce(substr(key,1,10),'-') from test_file_keys order by path");runs=b.sql('select count(*) from runs')[0][0];count=[len(lines(b.base/f)) for f in ['a','m','z']];return [b.vec() or '-',','.join(n+v for n,v in states),','.join(n+v for n,v in keys),runs,count]
  def check(step):
   sleep(2.6 if step!='absent' else .7);s=snapshot();log(step,'AUTO',*s);sleep(2.5);n=snapshot();log(step,'QUIET',*n);status=b.say('status','--full');log(step,'STATUS',repr(status[:850]));log(step,'POST',*snapshot())
  check('absent');folder.chmod(0);check('empty-denied');folder.chmod(0o755);check('empty-open');b.put('data/nest/x.mjs',"export default 'bad'");check('bad');folder.chmod(0);check('denied');folder.chmod(0o755);check('reopen');sleep(5);log('FINAL',*snapshot())
 except Exception:log('ERROR',repr(traceback.format_exc()))
 finally:folder.chmod(0o755);b.end()
with ThreadPoolExecutor(4) as pool:list(pool.map(run,itertools.product(['old','head'],['direct','rules','glob','project'])))
