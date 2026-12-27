"""Import warning and linked-worktree seams, sharing the pinned CLI fixture."""
from probe import *
def imports():
    f=Fixture()
    try:
        f.seed(2); f.side='base'; file=f.dir/'results.json.gz'
        exported=f.cli('export','--out',str(file))
        if exported['code']:raise RuntimeError(exported)
        donor=f.dir/'donor';f.root.rename(donor)
        r=call(['git','clone','-q',str(donor),str(f.root)],f.dir,f.env)
        if r['code']:raise RuntimeError(r)
        shutil.copytree(W/'node_modules',f.root/'node_modules',symlinks=True)
        imported=f.cli('import',str(file));opening=f.cli('start');f.settle();f.stop()
        if imported['code'] or opening['code']:raise RuntimeError(dict(imported=imported,opening=opening))
        # Same valid foreign-platform environment rows as the candidate's new
        # integration test. Model results imported from another OS; no verdict
        # or count is injected. Only their environment and hence result key differ.
        sql="""INSERT INTO environments SELECT 'there',replace(descriptor,'\"platform\":\"','\"platform\":\"not-'),1 FROM environments WHERE hash=(SELECT max(environment) FROM import_files);
        UPDATE import_files SET key='other',environment='there';
        UPDATE import_exported_files SET key='other',environment='there';"""
        with sqlite3.connect(f.db/'store.sqlite') as c:c.executescript(sql)
        f.backup()
        for n in range(2):
            sides={}
            for side in ['base','head','stable'] if n%2==0 else ['stable','head','base']:
                f.side=side;f.restore();start=f.cli('start');status=f.cli('status');full=f.cli('status','--full');snap=f.snapshot();hook=f.cli('hook','claude-code','session-start',stdin=json.dumps(dict(hook_event_name='SessionStart',source='startup',session_id='import-review',cwd=str(f.root)))) if side!='stable' else None;f.stop()
                sides[side]=dict(start=start,status=status,full=full,hook=hook,snapshot=snap)
            save(dict(type='import',n=n,sides=sides,base_start_warning='Imported results from' in sides['base']['start']['out'],head_start_warning='Imported results from' in sides['head']['start']['out'],base_status_warning='Imported results from' in sides['base']['status']['out'],head_status_warning='Imported results from' in sides['head']['status']['out']))
        return True
    finally:f.close()
def peer():
    f=Fixture()
    try:
        f.seed(2);parent=f.root;linked=f.dir/'peer';f.git('worktree','add','-qb','peer',str(linked),'HEAD');f.root=linked
        shutil.copytree(W/'node_modules',f.root/'node_modules',symlinks=True)
        for n in [1,3]:f.pair(n)
        rows=[r for r in ROWS if r['type']=='pair'];return len(rows)==2 and all(r['match'] for r in rows)
    finally:f.close()
if __name__=='__main__':
    ok=False
    try:ok=imports() if GROUP=='imports' else peer()
    except Exception as e:save(dict(type='error',error=str(e),trace=traceback.format_exc()))
    save(dict(type='summary',match=ok));sys.exit(0 if ok else 1)
