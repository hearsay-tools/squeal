import os, pathlib
root=pathlib.Path(__file__).parent
out=os.environ['REVIEW_OUT']
a={};os.environ['REVIEW_OUT']=out+'/1177';exec((root/'review1177-controls.py').read_text(),a)
a['VERSIONS']['candidate']=[str(a['ROOT']/'candidate-vt')]
try:
 for v in a['VERSIONS']: a['basic'](v,'after-green')
 r=a['Repo']('stable');r.begin();r.run();before=r.snapshot();r.close();r.version='base';r.ready();r.cli('start');r.run(force=True);r.finish('stable-to-base-setup-control',{'stable':before})
finally:
 for r in a['LIVE']:r.close()
 for h in set(r.home for r in a['LIVE']):a['shutil'].rmtree(h,ignore_errors=True)
b={};os.environ['REVIEW_OUT']=out+'/1178';exec((root/'review1178-probe.py').read_text().split('\ntry:\n for v in')[0],b)
try:
 for v in b['VERSIONS']:
  r=b['PyRepo'](v);r.put('helper.py','VALUE=42\n');r.put('plug.py','import pytest\nfrom helper import VALUE\n@pytest.fixture\ndef number(): return VALUE\n');r.begin();r.run();r.hook();before=r.snap('initial-helper');r.edit('helper.py','VALUE=13\n');r.finish('helper-control',[before,r.snap('helper-bad')])
  if os.environ.get('REVIEW_CONTAINER')=='1':b['sequence'](v,'container')
finally:
 for r in b['LIVE']:r.close()
 for h in set(r.home for r in b['LIVE']):b['shutil'].rmtree(h,ignore_errors=True)
