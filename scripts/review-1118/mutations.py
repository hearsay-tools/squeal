import pathlib, subprocess, sys
root=pathlib.Path('rust/crates/squeal-daemon/src/inventory'); out=pathlib.Path(sys.argv[1])
original={n:root.joinpath(n+'.rs').read_text() for n in ('lists','rows')}
cases={
 'cold-key':('lists','AND w.key=?3','AND (?3 IS NULL OR 1)'),
 'cold-hash':('lists','AND w.walk_hash=?4','AND (?4 IS NULL OR 1)'),
 'owner-key':('rows','AND key=?','AND (? IS NULL OR 1)'),
 'package':('lists','AND NOT EXISTS (SELECT 1 FROM test_file_list_package_views WHERE project=?1 AND path=?2)',''),
 'own-proof':('lists','AND NOT EXISTS (SELECT 1 FROM test_file_own_walks\n                       WHERE worktree_id=t.updated_by AND project=?1 AND path=?2)',''),
 'list-time':('lists','AND w.list_updated_at=t.updated_at',''),
 'record-time':('lists','AND w.recorded_at=t.updated_at',''),
 'writer-binding':('lists','AND w.list_updated_by=t.updated_by',''),
}
for name,(file,old,new) in cases.items():
    assert old in original[file],(name,old)
    root.joinpath(file+'.rs').write_text(original[file].replace(old,new,1))
    with out.joinpath('mutation-'+name+'.log').open('w') as log:
        r=subprocess.run(['timeout','600','cargo','test','--manifest-path','rust/Cargo.toml','--locked','-j','6','-p','squeal-daemon','--features','dev-harness','--lib','review_guards','--','--nocapture','--test-threads=1'],stdout=log,stderr=subprocess.STDOUT)
    text=out.joinpath('mutation-'+name+'.log').read_text()
    print('MUTATION',name,'exit',r.returncode,'RED' if 'test result: FAILED' in text else 'SURVIVED' if r.returncode==0 else 'UNVERIFIED',flush=True)
    for n,t in original.items():root.joinpath(n+'.rs').write_text(t)
