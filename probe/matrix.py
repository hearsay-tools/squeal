from project import *
import concurrent.futures as cf,traceback
# One independent project per version and side. Four kinds of input in project.tmpDir.
def lane(label,version):
 f=Project(label,'vitest',False);tag=label+' '+version
 pkg=json.loads((f.root/'package.json').read_text());pkg['devDependencies']['vitest']=version;f.put('package.json',json.dumps(pkg))
 f.put('squeal.config.json',json.dumps({'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}))
 f.put('vitest.config.mjs',"""import path from 'node:path';import fs from 'node:fs';
process.env.TMPDIR=path.resolve('.stage');fs.mkdirSync(process.env.TMPDIR,{recursive:true});
export default {test:{projects:[{test:{name:'probe',pool:'threads',include:['test/*.test.mjs'],globalSetup:['./init.mjs']}}]}};""")
 f.put('init.mjs',"""import fs from 'node:fs';import path from 'node:path';
export default function init(project){
  const dir=project.tmpDir;
  fs.mkdirSync(dir+'/ssr',{recursive:true});
  fs.symlinkSync(path.resolve('data'),dir+'/ssr/fixtures','dir');
  fs.symlinkSync(path.resolve('data/target'),dir+'/ssr/'+'a'.repeat(40));
  fs.writeFileSync(dir+'/ssr/'+'b'.repeat(40),'good');
  fs.writeFileSync(dir+'/ssr/plain','good');
  project.provide('wd',dir);
}""")
 f.put('data/one','good');f.put('data/target','good')
 paths={'below':'ssr/fixtures/one','link':'ssr/'+'a'*40,'hash':'ssr/'+'b'*40,'plain':'ssr/plain'}
 for name,path in paths.items():
  f.put('test/'+name+'.test.mjs',"""import fs from 'node:fs';import {test,expect,inject} from 'vitest';
test('bytes',()=>{const wd=inject('wd');const v=fs.readFileSync(wd+"""+repr('/'+path)+",'utf8');fs.appendFileSync('"+str(f.log)+"','"+name+" '+v+' '+wd+'\\n');expect(v).toBe('good')});")
 try:
  f.start()
  def wait(what,pos,budget,needed):
   end=time.monotonic()+budget;last=time.monotonic();seen=pos
   while time.monotonic()<end:
    time.sleep(.25);n=len(f.runs())
    if n!=seen:seen=n;last=time.monotonic()
    if n>=pos+needed and time.monotonic()-last>2:break
   rows=f.runs()[pos:];print('MATRIX',tag,what,[l.replace(str(f.root),'ROOT') for l in rows],f.run(f.cli,'status','test','--json').stdout.split('"selection":')[-1][:1600].replace('\n',' '),flush=True)
   print('STATUS',tag,what,f.run(f.cli,'status','--full').stdout[:1300].replace(str(f.root),'ROOT'),flush=True)
  wait('init',0,30,4)
  if len(f.runs())<4: f.debug();return
  d=Path(f.runs()[0].split(' ',2)[2]); assert d.parent==f.root/'.stage',d
  for name in ['below','link','plain','hash']:
   pos=len(f.runs());dest={'below':f.root/'data/one','link':f.root/'data/target'}.get(name,d/paths[name]);dest.write_text('bad')
   wait(name,pos,6,1)
  pos=len(f.runs());test=f.root/'test/hash.test.mjs';test.write_text(test.read_text()+'\n// force re-read\n');wait('test',pos,7,1)
 finally:f.stop()
with cf.ThreadPoolExecutor(2) as pool:
 for job in [pool.submit(lane,label,version) for version in ('5.0.3','4.1.12') for label in ('fix','base')]:
  try:job.result()
  except Exception:traceback.print_exc()
