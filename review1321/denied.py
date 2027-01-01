from probe import *
import traceback
# Untracked optional input. ENOENT means an absent option; EACCES is an error.
body="""import test from 'node:test';import fs from 'node:fs';
test('optional',()=>{let value;try{value=fs.readFileSync('db/x','utf8')}catch(e){if(e.code!=='ENOENT')throw e}if(value==='bad')throw Error('bad')});"""
def test(side,kind):
 b=Bed(side);r=b.r;db=r/'db'
 if side=='stable':b.squeal=[str(src/'stable/plugins/claude-code/bin/squeal')];b.env.pop('SQUEAL_RUNNER_HOST')
 def report(when):
  print('OBS',side,kind,when,b.vec(),b.sql('select path,substr(key,1,14),revision,pending from test_file_keys'),b.sql('select end_state,revision from runs order by started_at'),flush=True)
  print('STATUS',b.say('status','--full','test/a.test.mjs')[:1800],flush=True)
  out=sp.run(['node','--test','test/a.test.mjs'],cwd=r,env=b.env,capture_output=True,text=True);print('NODE',when,out.returncode,'EACCES' in out.stdout,flush=True)
 try:
  CFG['inputs']={'test/a.test.mjs':['db/x' if kind!='glob' else 'db/**']};b.simple();b.put('test/a.test.mjs',body);db.mkdir();b.init();b.start('P');sleep(.3);report('absent')
  if kind=='switch':
   b.put('db/x','bad');wait(lambda:b.vec()=='F',6);report('bad')
  if kind!='switch':
   other=b.base/'built';other.mkdir();(other/'x').write_text('bad');other.chmod(0);other.replace(db)
  else:db.chmod(0)
  sleep(3);report('closed');sleep(1);report('still-closed');db.chmod(0o755);wait(lambda:b.vec()=='F',6);report('open')
 finally:
  if db.exists():db.chmod(0o755)
  b.end()
for side in ['head','base','stable']:
 for mode in ['optional','switch','glob']:
  try:test(side,mode)
  except Exception:traceback.print_exc()
