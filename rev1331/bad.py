import f
from f import *
with tempfile.TemporaryDirectory(dir=TMP,prefix='rv') as d:
    root=Path(d);make(root); donor=root/'donor'; blob='squeal-results.json.gz';data=json.loads(gzip.decompress((root/'result0.gz').read_bytes()));data['results'][0]['outcome']='fail';(donor/blob).write_bytes(gzip.compress(json.dumps(data).encode()));git(donor,'add','-f',blob);git(donor,'commit','-qm','bad');git(donor,'push','-q','origin','+HEAD:refs/squeal/'+f.a)
    for v in ['base','head']:
        r=Clone(v,v+'bad',False)
        try:
            r.start(r.x);sleep(3);r.db=sqlite3.connect(r.store,timeout=4,isolation_level=None);r.diagnostic();print('BAD',v,r.one('select count(*) from imports'),r.one('select count(*) from results'))
        finally:r.__exit__()
