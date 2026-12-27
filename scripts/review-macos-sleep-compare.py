import subprocess,os,json,pathlib,re
root=pathlib.Path.cwd();out=root/'review-sleep-comparison';out.mkdir(exist_ok=True)
os.environ['SQUEAL_PEER_NODE']=os.environ['SQUEAL_NODE']
prod=['rust/crates/squeal-watch/src/fsevents.rs','rust/crates/squeal-hosts/src/process/pgrp.rs']
tests=['rust/crates/squeal-engine/tests/assembly/quiet.rs','rust/crates/squeal-daemon/tests/hook_read/live.rs','rust/crates/squeal-daemon/tests/registration/publication.rs','rust/crates/squeal-daemon/tests/common/engine/mod.rs']
commands=[('quiet',['-p','squeal-engine','--test','assembly','quiet::a_comparison_beside_closed_hosts_keeps_an_event_without_a_change']),('live',['-p','squeal-daemon','--features','dev-harness','--test','store_and_engine','hook_read::live_reads::uncovered_edit_is_probed_before_sql_and_checked_again_before_offer']),('publication',['-p','squeal-daemon','--features','dev-harness','--lib','registration::faults::publication::a_joined_listing_is_still_compared_with_disk'])]
rows=[]
for testleg,testsha in [('original','2132154161'),('repaired','75146cb132')]:
 for prodleg,prodsha in [('base','9c9420acff'),('head','2132154161')]:
  for paths,sha in [(prod,prodsha),(tests,testsha)]:
   for path in paths:(root/path).write_bytes(subprocess.check_output(['git','show',sha+':'+path]))
  for name,args in commands:
   for i in range(10):
    p=subprocess.run(['cargo','test','--locked','-j','4']+args+['--','--ignored','--exact','--test-threads=1','--nocapture'],cwd=root/'rust',capture_output=True,text=True)
    log=p.stdout+p.stderr
    (out/f'{testleg}-{prodleg}-{name}-{i}.log').write_text(log)
    valid=bool(re.search(r'test result: (?:ok|FAILED)\. [01] passed; [01] failed;',log)) and 'running 1 test' in log
    row=dict(tests=testleg,production=prodleg,name=name,n=i,code=p.returncode,selected_one=valid)
    rows.append(row);print(json.dumps(row),flush=True)
    (out/'results.json').write_text(json.dumps(rows,indent=2))
    if not valid:raise RuntimeError('probe did not select exactly one test: '+str(row))
for testleg in ['original','repaired']:
 for prodleg in ['base','head']:
  for name,_ in commands:
   selected=[r for r in rows if r['tests']==testleg and r['production']==prodleg and r['name']==name]
   print(json.dumps(dict(tests=testleg,production=prodleg,name=name,passed=sum(r['code']==0 for r in selected),total=len(selected))),flush=True)
