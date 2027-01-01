from project import *
import traceback
# A Vitest workspace, distinct project.tmpDir values. No Squeal-specific test logic.
def config(prefix):return f'''import path from 'node:path';import fs from 'node:fs';
process.env.TMPDIR=path.resolve('{prefix}');fs.mkdirSync(process.env.TMPDIR,{{recursive:true}});
export default {{test:{{projects:['one','two'].map(name=>({{test:{{name,include:['test/'+name+'.test.mjs'],pool:'threads',globalSetup:['./init.mjs']}}}}))}}}};'''
def extra(label,version):
 f=Project(label,'vitest',False);f.put('squeal.config.json',json.dumps({'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}})); f.put('vitest.config.mjs',config('.stage'))
 pkg=json.loads((f.root/'package.json').read_text());pkg['devDependencies']['vitest']=version;f.put('package.json',json.dumps(pkg));label+=' '+version
 f.put('.gitignore','node_modules\n.stage/\n.stage2/\n');f.put('init.mjs',"""import fs from 'node:fs';import path from 'node:path';
export default function init(project){
  const dir=project.tmpDir;
  fs.mkdirSync(dir,{recursive:true});
  fs.symlinkSync(path.resolve('data'),dir+'/fixtures','dir');
  fs.mkdirSync(dir+'-other',{recursive:true});
  fs.symlinkSync(path.resolve('data'),dir+'-other/fixtures','dir');
  project.provide('wd',dir);
}""")
 for name in ['one','two']:
  f.put('data/'+name,'good'); f.put('test/'+name+'.test.mjs',"""import fs from 'node:fs';import {test,expect,inject} from 'vitest';
test('input',()=>{const wd=inject('wd');const v=fs.readFileSync(wd+"""+repr(('/fixtures/' if name=='one' else '-other/fixtures/')+name)+",'utf8');fs.appendFileSync('"+str(f.log)+"','"+name+" '+v+' '+wd+'\\n');expect(v).toBe('good')});")
 try:
  f.start()
  def check(what,budget=6):
   pos=0 if what=='init' else len(f.runs());end=time.monotonic()+budget;last=time.monotonic();seen=pos
   if what in ('one','two'):f.put('data/'+what,'bad')
   if what=='config':f.put('vitest.config.mjs',config('.stage2'))
   while time.monotonic()<end:
    time.sleep(.25);n=len(f.runs())
    if n!=seen:seen=n;last=time.monotonic()
    if n>=pos+1 and time.monotonic()-last>2:break
   rows=f.runs()[pos:];print('EXTRA',label,what,[l.replace(str(f.root),'ROOT') for l in rows],f.status(),flush=True)
   print('DETAIL',label,what,f.run(f.cli,'status','--full').stdout[:1000],f.run(f.cli,'status','test/one.test.mjs','--json').stdout[:2400],flush=True)
   if what=='init' and len(rows)<2:f.debug();raise RuntimeError('init')
  check('init',35);check('one');check('two');check('config',12)
  r=f.run('node','node_modules/vitest/vitest.mjs','run');print('EXTRA fresh',label,r.returncode,r.stdout[-800:],r.stderr[-800:])
 finally:f.stop()
for version in ['5.0.3','4.1.12']:
 try:extra('fix',version)
 except Exception:traceback.print_exc()
