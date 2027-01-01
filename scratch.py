from program import *
f=Fixture('scratch');f.put('.gitignore','node_modules/\nout/\n');f.put('squeal.config.json','{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}');f.put('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],cache:false}}")
f.put('a.test.mjs',"""import fs from 'node:fs'; import {it} from 'vitest';
it('work',async()=>{const f='out/a/s';fs.rmSync('out/a',{recursive:true,force:true});fs.mkdirSync('out/a');fs.writeFileSync(f,''+Date.now());fs.readFileSync(f);});""")
f.git('add','-A');f.git('commit','-qm','before');(f.path/'out/a').mkdir(parents=True);f.put('out/a/old','old')
cmd=[binary]
if label=='stable':
 cmd=['node',host];f.env.pop('SQUEAL_BIN');f.env.pop('SQUEAL_RUNNER_HOST')
try:
 print(f.run(*cmd,'start').stdout[-500:]);
 for sec in [7,14,24]:
  time.sleep(sec);z=f.run(*cmd,'status','--json','.',check=False);j=json.loads(z.stdout);files=j.get('selection',{}).get('testFiles',[]);print('SCRATCH',label,sec,json.dumps(files)[:650],(f.path/'out/a/s').exists(),flush=True)
finally:f.run(*cmd,'stop',timeout=100)
