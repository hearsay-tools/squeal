# Independent adversarial probes; importing only the fixture utilities.
import os,sys,pathlib,time,subprocess,json,sqlite3,traceback
p=pathlib.Path(__file__).with_name('runtime.py');source=p.read_text();exec(source[:source.index("if os.environ.get('PART','').startswith('cost'):")])

def scope(label):
 f=Fixture(label)
 try:
  f.config(['shared.txt']);write(f.cwd,'vitest.config.mjs',"export default {test:{include:['*.test.mjs'],maxWorkers:1}};");write(f.cwd,'shared.txt','OK')
  f.test("fs.readFileSync('shared.txt','utf8');");f.test("if(fs.readFileSync('shared.txt','utf8')!=='OK')throw Error('wrong');",'b.test.mjs');f.setup()
  initial=f.run('b.test.mjs');write(f.cwd,'shared.txt','BAD');after=f.run('b.test.mjs');oracle=f.oracle('b.test.mjs')
  row={'scope':label,'initial':initial.returncode,'after':after.returncode,'oracle':oracle,'text':after.stdout};record(row)
  assert (initial.returncode,after.returncode,oracle)==(0,1,1),row
 finally:f.close()

def race(label,kind):
 f=Fixture(label)
 try:
  f.config(['data.json'],False);write(f.cwd,'data.json','0');write(f.cwd,'strict.txt','OK')
  body="const x=fs.readFileSync('strict.txt','utf8');fs.writeFileSync('data.json',String(Date.now()));fs.readFileSync('data.json');fs.writeFileSync('../ready','x');await new Promise(r=>setTimeout(r,500));if(x!=='OK')throw Error('wrong');"
  f.test(body);f.setup();proc=subprocess.Popen(command(label)+['run','browser','a.test.mjs','--wait','15000'],cwd=f.cwd,env=f.env,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
  end=time.monotonic()+10
  while not (f.t/'ready').exists() and proc.poll() is None and time.monotonic()<end:time.sleep(.02)
  triggered=(f.t/'ready').exists()
  if triggered:
   if kind=='strict':write(f.cwd,'strict.txt','BAD')
   elif kind=='policy-remove':f.config(None)
   elif kind=='policy-created':f.config(['data.json'],True)
   elif kind=='delete':(f.cwd/'data.json').unlink()
  out,err=proc.communicate(timeout=30);oracle=f.oracle('a.test.mjs');record({'race':label,'kind':kind,'triggered':triggered,'code':proc.returncode,'oracle':oracle,'output':out,'error':err,'runs':f.count()})
  assert triggered,(label,kind,out,err)
  if label=='head' and oracle:assert proc.returncode!=0,('WRONG PASS',label,kind,out)
 finally:f.close()

def pytest(label):
 f=Fixture(label,'pytest')
 try:
  f.config(['data.json'],False,['test_one.py'],'app');write(f.cwd,'data.json','0')
  write(f.cwd,'test_one.py',"import time\nfrom pathlib import Path\ndef test_one():\n p=Path('data.json')\n p.write_text(str(time.time_ns()))\n p.read_text()\n with Path('../runs').open('a') as f:f.write('x')\n")
  f.setup();p=f.run('test_one.py');count=f.count();text=f.call('status','--full').stdout;record({'pytest':label,'code':p.returncode,'runs':count,'text':text,'output':p.stdout})
  if label=='head':assert (p.returncode,count)==(0,1),(p.stdout,p.stderr,count)
 finally:f.close()

if os.environ.get('MUTANT'):
 catch('mutant-scope',lambda:scope('mutant'))
else:
 for label in ['head','base','stable']:
  catch('scope-'+label,lambda l=label:scope(l))
  for kind in ['strict','policy-remove','policy-created','delete']:catch(label+'-'+kind,lambda l=label,k=kind:race(l,k))
  catch('pytest-'+label,lambda l=label:pytest(l))
(OUT/('mutation-results.json' if os.environ.get('MUTANT') else 'extra-results.json')).write_text(json.dumps({'rows':rows,'errors':errors},indent=2));sys.exit(bool(errors))
