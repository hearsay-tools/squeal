from project import *
import traceback

def reuse(old,runner):
 f=Project(old,runner,False)
 conf={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}
 if runner=='node-test':conf.update(nodeTest=[dict(name='app',include=['test/*.test.mjs'])],inputs=['fixtures/own/value'])
 f.put('squeal.config.json',json.dumps(conf));f.put('fixtures/own/value','pass')
 f.put('test/read.test.mjs','import {test} from '+json.dumps('vitest' if runner=='vitest' else 'node:test')+''';import fs from 'node:fs';import assert from 'node:assert/strict';
test('read',async()=>{await fs.promises.mkdir('fixtures/own/x',{recursive:true});const v=fs.readFileSync('fixtures/own/value','utf8');fs.appendFileSync('''+repr(str(f.log))+''',v+'\\n');assert.notEqual(v,'bad')})''')
 def sample(label,desired,delay):
  end=time.monotonic()+delay
  while time.monotonic()<end:
   time.sleep(.45)
   if f.status().get('read')==desired and f.runs():break
  time.sleep(2);print('REUSE',f.tag,label,f.status(),f.runs(),flush=True)
 try:
  f.start();sample('old','pass',20)
  if f.status().get('read')!='pass' or not f.runs(): f.debug();return
  f.stop();time.sleep(2)
  f.cli=T/'head-pkg/bin/squeal';f.run(f.cli,'start',check=True);time.sleep(4);sample('head','pass',10)
  f.put('fixtures/own/value','bad');sample('edit','fail',10)
 finally:f.stop()
for runner in ('vitest','node-test'):
 for old in ('beta','stable'):
  try:reuse(old,runner)
  except Exception:traceback.print_exc()
