import json,os,pathlib,subprocess
T=pathlib.Path(os.environ['TMPDIR']);R=T/'head/rust';O=T/'results'
rows=[]
p=R/'crates/squeal-cli/src/code_gate/cancel.rs';original=p.read_text()
start=original.index('pub(crate) fn guard<T>');end=original.index('\npub(super) fn forced',start)
p.write_text(original[:start]+'''pub(crate) fn guard<T>(_json_gate: bool, action: impl FnOnce() -> T) -> Result<T, u8> { Ok(action()) }\n'''+original[end:])
for name,cmd in [('no-gate-guard',['cargo','test','--locked','-p','squeal-cli','--test','cli','code_gate::cancel::signal_during_prepare','--','--test-threads=1'])]:
 r=subprocess.run(cmd,cwd=R,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=240)
 (O/(name+'.log')).write_bytes(r.stdout);rows.append({'mutation':name,'rc':r.returncode,'caught':r.returncode!=0})
p.write_text(original)
p=R/'crates/squeal-ci/src/endpoints/mod.rs';original=p.read_text();p.write_text(original.replace('        watch_recorder().map_err(|e| e.to_string())?;',''))
r=subprocess.run(['cargo','test','--locked','-p','squeal-cli','--test','cli','ci::endpoint::recorder_death_stops_endpoint_git','--','--test-threads=1'],cwd=R,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=240)
(O/'no-recorder-watch.log').write_bytes(r.stdout);rows.append({'mutation':'no-recorder-watch','rc':r.returncode,'caught':r.returncode!=0});p.write_text(original)
(O/'mutations.json').write_text(json.dumps(rows,indent=2));print(json.dumps(rows))
