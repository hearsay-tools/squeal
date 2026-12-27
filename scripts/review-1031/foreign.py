import os,pathlib
from common import World,emit
from writers import _stable_import,_foreign_run,_edit_and_check,_durable
for leg in ['base','head']:
 w=World(leg,'node',3,'foreign-supplement')
 host=w.env['SQUEAL_RUNNER_HOST'];own=w.cli;beta=pathlib.Path(os.environ['REVIEW_BETA_BIN']);stable=[os.environ['SQUEAL_NODE'],os.environ['REVIEW_STABLE_CLI']]
 try:
  # Native daemons deliberately refuse a CLI from another version. Verify
  # the fence, then perform a supported stopped-owner version handover.
  before=_durable(w);p=w.call(w.roots[1],['run','--all','--force','--wait','20000'],cli=beta)
  assert p.returncode==3 and 'not 0.2.0-beta.233' in p.stdout,(p.returncode,p.stdout,p.stderr)
  assert _durable(w)==before
  emit('foreign-version-fence',leg=leg,code=p.returncode,text=p.stdout)
  w.close();w.logs=[];w.cli=beta;w.env['SQUEAL_RUNNER_HOST']=str(beta.parent.parent/'dist/cli/runner-host.mjs');w.start()
  ns=[]
  for n,flag in [(241,'--fast'),(242,'--all')]:
   row=_foreign_run(w,n,w.roots[1],'beta233-handover-'+flag,['run',flag,'--force','--wait','20000'])
   assert row['verified_write'],row
   ns.append(n)
  w.close();w.logs=[];w.cli=own;w.env['SQUEAL_RUNNER_HOST']=host;w.start(force_initial=False,resume_stopped=True)
  for n in ns:
   for root in w.roots:w.change_test(root,n)
   w.settle_all();_edit_and_check(w,n,w.roots[1],'after-beta233-'+str(n))
  imported=_stable_import(w,243,w.roots[1],stable)
  assert imported['verified_write'],imported
  w.check_all('foreign-supplement-final');emit('foreign-supplement-complete',leg=leg)
 finally:w.close()
