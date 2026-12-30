import json, os, pathlib, subprocess, sys
root=pathlib.Path.cwd()
out=pathlib.Path(os.environ['RUNNER_TEMP'])/'probe-results'
out.mkdir(exist_ok=True)
row=sys.argv[1]
engine='rust/crates/squeal-engine/src/'
daemon='rust/crates/squeal-daemon/src/'
base=['cargo','test','--locked']
if row=='1183':
    cases=[
      ('all-globs-uncertain',engine+'keying/reads.rs','            unproven_globs,','            unproven_globs: file.closure.globs.is_some(),',['-p','squeal-engine','--test','assembly','unrelated_bytes_keep_glob_readers']),
      ('forget-affected-readers',engine+'assembly/writer.rs','let mut files: HashSet<_> = impact.affected.iter().cloned().collect();','let mut files: HashSet<_> = HashSet::new();',['-p','squeal-engine','--test','assembly','unrelated_bytes_keep_glob_readers']),
      ('invert-glob-proof',engine+'assembly/writer.rs','if key.unproven_globs','if !key.unproven_globs',['-p','squeal-engine','--test','assembly','unrelated_bytes_keep_glob_readers']),
    ]
else:
    cases=[
      ('erase-absence-probe',engine+'assembly/writer.rs','missing.is_empty()','(true || missing.is_empty())',['-p','squeal-daemon','--features','dev-harness','--test','store_and_engine','peer_absence_must_still_be_true_at_the_write']),
      ('forget-missed-readers',daemon+'journal/shared.rs','let files = reports.as_ref().and_then(|r| missed(r, project));','let files = reports.as_ref().and_then(|r| missed(r, project)).map(|mut files| { files.clear(); files });',['-p','squeal-daemon','--features','dev-harness','--test','store_and_engine','peer_inventory_waiting_to_publish_misses_two_reads']),
      ('start-idle-peer-miss',engine+'assembly/plan.rs','let untouched = peer','let untouched = false && peer',['-p','squeal-engine','--test','assembly','idle_lookup_miss_stays_unrun_but_a_named_wait_run_or_retry_starts_it']),
    ]
for name,path,old,new,argv in cases:
    p=root/path
    original=p.read_text()
    assert original.count(old)==1,(name,'mutation anchor not unique')
    p.write_text(original.replace(old,new))
    try:
        run=subprocess.run(base+argv+['--','--ignored','--nocapture','--test-threads=1'],cwd=root/'rust',text=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=240)
        (out/(name+'.log')).write_text(run.stdout)
        caught=run.returncode!=0 and 'test result: FAILED' in run.stdout and 'panicked at' in run.stdout
        print(json.dumps({'mutation':name,'row':row,'exit':run.returncode,'caught':caught}),flush=True)
        assert caught,(name,run.stdout[-6000:])
    finally:
        p.write_text(original)
