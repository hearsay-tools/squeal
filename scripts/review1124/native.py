"""R2: native-created pass/fail stores; no replacement schemas or product patches."""
from probe import *

COMMANDS['head']=[os.environ['NATIVE_BIN']]
BUNDLE=os.environ['NATIVE_BUNDLE']

class Native(Fixture):
    def __init__(self,path=None):
        super().__init__(path)
        self.env['SQUEAL_RUNNER_HOST']=BUNDLE
        (self.root/'squeal.config.json').write_text(json.dumps({
            'node':'session',
            'nodeTest':[{'name':'app','include':['*.test.mjs']}],
            'coverage':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'}}))
        self.edit('original')
    def edit(self,tag):
        (self.root/'x.test.mjs').write_text("import t from 'node:test';t('pass-%s',()=>{});t('fail-%s',()=>{throw Error('real failure %s')});"%(tag,tag,tag))
    def rows(self):
        if os.environ.get('ISOLATE'):
            return json.loads(sp.check_output([sys.executable,'-c',"""import sqlite3,json,sys
with sqlite3.connect(sys.argv[1]) as d:
 print(json.dumps(d.execute('SELECT c.full_name,r.outcome,r.run_id,r.recorded_at FROM results r JOIN checks c ON c.id=r.check_id').fetchall()))""", self.store/'store.sqlite'],timeout=8))
        try:
            with self.db() as d:
                return d.execute('SELECT c.full_name,r.outcome,r.run_id,r.recorded_at FROM results r JOIN checks c ON c.id=r.check_id').fetchall()
        except sqlite3.Error:return []
    def await_rows(self,tag,timeout=12):
        end=time.monotonic()+timeout
        while time.monotonic()<end:
            rows=self.rows()
            if any('pass-'+tag in r[0] and r[1]=='pass' for r in rows) and any('fail-'+tag in r[0] and r[1]=='fail' for r in rows):return rows
            time.sleep(.05)
        raise AssertionError({'no_real_results':tag,'rows':self.rows(),'status':self.run('head','status')})
    def hook(self):
        payload=json.dumps({'hook_event_name':'SessionStart','source':'startup','session_id':'r2','cwd':str(self.root)})
        return command(COMMANDS['head']+['hook','claude-code','session-start'],self.root,self.env,15,payload)
    def seed_native(self):
        started=self.run('head','start',timeout=20)
        assert started['rc']==0,started
        hook=self.hook()
        rows=self.await_rows('original')
        stopped=self.run('head','stop')
        assert stopped['rc']==0,stopped
        # More real TEXT pages make meaningful zero/random/swap mutations possible.
        with self.db() as d:
            d.executemany('INSERT INTO meta VALUES (?,?)',[(f'probe.{i}','x'*4096) for i in range(24)])
            d.execute("DELETE FROM meta WHERE key LIKE 'store.full-check%'")
        d.execute('PRAGMA wal_checkpoint(TRUNCATE)')
        d.close()
        snap=self.snapshot()
        assert len(snap['store.sqlite'])>100000 and not snap.get('store.sqlite-wal'),{k:len(v) for k,v in snap.items()}
        assert oracle(self)['state']=='ok'
        emit(part='native-seed',started=started,hook=hook,rows=rows,size=len(snap['store.sqlite']))
        return snap,{r[2] for r in rows}
    def reset(self,snap):
        self.run('head','stop')
        for p in self.store.iterdir():
            if p.is_dir():shutil.rmtree(p)
            else:p.unlink()
        for name,data in snap.items():(self.store/name).write_bytes(data)
        self.edit('original')


