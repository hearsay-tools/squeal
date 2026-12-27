import pathlib,subprocess,re,json
root=pathlib.Path.cwd();rust=root/'rust';logs=root/'review-evidence';logs.mkdir(exist_ok=True)
cases=[('folder',['cargo','test','--locked','-j','4','-p','squeal-engine','--lib','folder::a_folder_is_deleted_and_not_only_renamed','--','--nocapture']),('desk',['cargo','test','--locked','-j','4','-p','squeal-daemon','--features','dev-harness','--test','daemon_service','a_hook_that_gave_up_takes_no_place','--','--nocapture']),('selected',['cargo','test','--locked','-j','4','-p','squeal-cli','--test','cli','a_daemon_started_by_the_link_ends_when_another_version_is_chosen','--','--nocapture']),('nested',['cargo','test','--locked','-j','4','-p','squeal-engine','--test','assembly','nested_repository::vitest_has_the_same_answer','--','--include-ignored','--nocapture'])]
paths={'folder':['rust/crates/squeal-engine/src/folder.rs'],'desk':['rust/crates/squeal-daemon/src/socket/desk.rs'],'selected':['rust/crates/squeal-presence/src/host/process.rs'],'nested':['rust/crates/squeal-watch/src/fsevents.rs']}
results=[]
for name,cmd in cases:
 files=paths[name];saved={f:(root/f).read_bytes() for f in files}
 def run(label):
  p=subprocess.run(cmd,cwd=rust,text=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT);(logs/(name+'-'+label+'.log')).write_text(p.stdout);print(p.stdout,flush=True);return p
 try:
  green=run('head');assert green.returncode==0 and re.search(r'test result: ok\. 1 passed',green.stdout),(name,'head not green')
  f=root/files[0];s=f.read_text()
  if name=='folder':
   a=s.index('pub fn deleted(');b=s.index('\n#[cfg(test)]',a);s=s[:a]+"pub fn deleted(dir: impl AsFd) -> bool { rustix::fs::fstat(dir).is_ok_and(|own|own.st_nlink==0) }\n"+s[b:]
  elif name=='selected':
   s=s.replace('if cfg!(target_os = "macos") {','if false {')
  else:
   commit='b06dc3a30b' if name=='desk' else '7e23bb2ab1';patch=subprocess.check_output(['git','show','--format=',commit,'--',files[0]],cwd=root);subprocess.run(['git','apply','-R'],cwd=root,input=patch,check=True);s=f.read_text()
  f.write_text(s);red=run('without-fix');failed=red.returncode!=0 and re.search(r'test result: FAILED\. 0 passed; 1 failed',red.stdout) is not None
  results.append({'case':name,'head':green.returncode,'withoutFix':red.returncode,'redProven':failed});(logs/'red.json').write_text(json.dumps(results,indent=2))
 finally:
  for f,data in saved.items():(root/f).write_bytes(data)
assert len(results)==4 and all(r['redProven'] for r in results),results
