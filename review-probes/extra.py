import probe as p
import json,subprocess as sp,sys
for side in ['base','head','stable']:
 for kind in ['node','vitest','pytest']:
  if kind=='node':
   cfg={'nodeTest':[{'name':'app','cwd':'app','include':['**/*.check.mjs'],'exclude':['skip*']}]}; reader='app/reader.check.mjs';skip='app/skip.check.mjs';other='app/skip-other.check.mjs';helper='app/helper.mjs'; files={reader:"import './skip.check.mjs';import './helper.mjs';import test from 'node:test';test('works',()=>{});",skip:'export const value=1;',other:'',helper:'export const value=1;'}
  elif kind=='vitest':
   cfg={};reader='reader.test.mjs';skip='skip.spec.ts';other='other.spec.ts';helper='helper.ts';files={reader:"import './skip.spec.ts';import './helper.ts';import{it}from'vitest';it('works',()=>{});",skip:'export const value=1;',other:'',helper:'export const value=1;','vitest.config.mjs':"export default {test:{include:['reader.test.mjs']}}"}
  else:
   cfg={'pytest':[{'name':'py','include':['**/*_case.py'],'exclude':['skip*'],'python':'.venv/bin/python'}],'inputs':{'reader_case.py':['skip_case.py','helper.py']}};reader='reader_case.py';skip='skip_case.py';other='skip_other_case.py';helper='helper.py';files={reader:'def test_works(): assert True\n',skip:'def test_bad(): assert False\n',other:'def test_bad(): assert False\n',helper:'value=1\n','pytest.ini':'[pytest]\npython_files = *_case.py\n'}
  cfg['coverage']={'enabled':False};r=p.Repo(side,cfg,files)
  try:
   if kind=='pytest':
    sp.run([sys.executable,'-m','venv',str(r.root/'.venv')],check=True,capture_output=True)
    sp.run([str(r.root/'.venv/bin/python'),'-m','pip','install','--ignore-installed','pytest'],check=True,capture_output=True)
    check=sp.run([str(r.root/'.venv/bin/python'),'-c','import pytest; print(pytest.__file__)'],check=True,capture_output=True,text=True);p.emit({'side':side,'pytest_location':check.stdout})
   warm=r.call(['warmup'],'extra-'+kind+'-warmup',timeout=120)
   if warm['code']!=0:raise RuntimeError('warmup failed: '+warm['out']+warm['err'])
   for path in [reader,skip,other,helper]:
    for args in [['status',path],['status','--json',path],['status','--wait=10000',path],['status','--json','--wait=10000',path],['run','tests',path,'--wait=10000']]:r.call(args,'extra-'+kind+'-'+path)
   if kind=='node':
    db=p.sqlite3.connect(r.root/'.git/squeal/store.sqlite');db.execute('BEGIN IMMEDIATE');r.write(reader,files[reader]+'\n//edited')
    for args in [['why','[app] '+reader+' > works'],['why','[app] '+reader+' > works','--json'],['status','--json','--wait=0',reader],['status','--json','--wait=100',reader],['checks']]:r.call(args,'extra-locked-'+kind)
    db.rollback();db.close()
  except Exception as e:p.emit({'side':side,'kind':kind,'error':str(e)})
  finally:r.close()
