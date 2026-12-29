import pathlib, subprocess, sys
root=pathlib.Path('rust/crates/squeal-daemon/src/inventory'); out=pathlib.Path(sys.argv[1])
original={n:root.joinpath(n+'.rs').read_text() for n in ('lists','rows','walks')}
cases={
 'list':('lists','OR closure_paths<>excluded.closure_paths','OR 0'),
 'walk-bytes':('walks','r.get_ref(1)?.as_blob()? == walk.bytes','{ let _ = &walk.bytes; true }'),
 'environment':('walks','r.get_ref(0)?.as_str()? == env','{ let _ = env; true }'),
 'null-key':('rows','let (Some(key), Some(packed)) = (&row.key, &row.walk) else {\n            return Ok(None);\n        };','let Some(packed) = &row.walk else {return Ok(None);}; let fallback = old.and_then(|s|s.walk.as_ref()).map(|w|w.key.as_str()).unwrap_or(""); let key = row.key.as_deref().unwrap_or(fallback);'),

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
    if __import__('os').environ.get('REVIEW_MUTATION') and name!=__import__('os').environ['REVIEW_MUTATION']: continue
    assert old in original[file],(name,old)
    mutant=original[file].replace(old,new,1)
    if name=='null-key': mutant=mutant.replace('key: key.clone(),','key: key.to_string(),')
    root.joinpath(file+'.rs').write_text(mutant)
    with out.joinpath('mutation-'+name+'.log').open('w') as log:
        r=subprocess.run(['timeout','600','cargo','test','--manifest-path','rust/Cargo.toml','--locked','-j','6','-p','squeal-daemon','--features','dev-harness','--lib','review_guards','--','--nocapture','--test-threads=1'],stdout=log,stderr=subprocess.STDOUT)
    text=out.joinpath('mutation-'+name+'.log').read_text()
    print('MUTATION',name,'exit',r.returncode,'RED' if 'test result: FAILED' in text else 'SURVIVED' if r.returncode==0 else 'UNVERIFIED',flush=True)
    for n,t in original.items():root.joinpath(n+'.rs').write_text(t)
