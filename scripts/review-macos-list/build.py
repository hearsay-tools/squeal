import json,pathlib,subprocess
r=pathlib.Path.cwd();o=r/'review-macos-list-bins';o.mkdir(exist_ok=True)
base='07755cbf39c8f8811c896975a275228c2e1066b0';head='7425d35b30847f39bd7018120557123f6b73feb9'
subprocess.run(['git','fetch','--depth=1','origin',base,head],check=True)
p=r/'rust/crates/squeal-watch/src/fsevents.rs';original=p.read_bytes()
rows=[]
try:
 for leg,sha in [('base',base),('head',head)]:
  # Only this file changes shipping code; lib.rs adds a cfg(test) module only.
  p.write_bytes(subprocess.check_output(['git','show',sha+':rust/crates/squeal-watch/src/fsevents.rs']))
  command=['cargo','build','--release','--locked','-j','3','-p','squeal-cli','--bin','squeal']
  done=subprocess.run(command,cwd=r/'rust');rows.append(dict(leg=leg,sha=sha,code=done.returncode,command=command))
  if done.returncode==0:
   out=o/(leg+'-squeal');out.write_bytes((r/'rust/target/release/squeal').read_bytes());out.chmod(0o755)
finally:p.write_bytes(original)
(o/'sources.json').write_text(json.dumps(rows,indent=2))
raise SystemExit(any(row['code'] for row in rows))
