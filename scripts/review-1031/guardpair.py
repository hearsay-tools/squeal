import subprocess,pathlib,json
r=pathlib.Path.cwd();o=r/'review-1031-guard';o.mkdir()
base='9c9420acff5296a5327ab3f65009a4b7ca8085a2';head='c63ae7fa71d569409ede4efa0fde57c59592dc36'
subprocess.run(['git','fetch','--depth=1','origin',base,head],check=True)
paths=subprocess.check_output(['git','diff','--diff-filter=M','--name-only',base,head,'--','rust'],text=True).splitlines();paths=[p for p in paths if p.endswith('.rs')]
original={p:(r/p).read_bytes() for p in paths}
parent=r/'rust/crates/squeal-daemon/tests/service/boundary'
(parent/'held_growth.rs').write_bytes((r/'scripts/review-1031/held_growth.rs').read_bytes())
p=parent/'live.rs';p.write_text(p.read_text()+'\n#[path = "held_growth.rs"] mod held_growth;\n')
for leg in ['base','head']:
 for p in paths:(r/p).write_bytes(subprocess.check_output(['git','show',base+':'+p]) if leg=='base' else original[p])
 cmd=['cargo','test','--locked','-j','4','-p','squeal-daemon','--lib','--features','daemon-allocator','held_growth::','--','--ignored','--nocapture','--test-threads=1']
 with (o/(leg+'.log')).open('w') as log:
  p=subprocess.run(cmd,cwd=r/'rust',stdout=log,stderr=subprocess.STDOUT)
 text=(o/(leg+'.log')).read_text();print(text,flush=True)
 assert 'running 1 test' in text,('NO_FORCED_ORDER_TEST',leg,p.returncode)
 assert p.returncode==0,('GUARD_PAIR_FAILED',leg,p.returncode)
 print(json.dumps(dict(leg=leg,forced_order=True,passed=True)),flush=True)
