import pathlib,subprocess,os
P=pathlib.Path
root=P.cwd()
mutants=[('1174','rust/crates/squeal-cli/src/status_wait/mod.rs','let compare = !refreshed || !yes(&obs["ready"]);','let compare = live.is_none();','status_wait::edits::'),('1175','rust/crates/squeal-cli/src/code.rs','squeal_text::words::path_word(&relative(cwd, root, path).into()).to_string()','{ let _ = (cwd, root); squeal_text::words::path_word(&path.into()).to_string() }','status_wait::commands::'),('1184','rust/crates/squeal-cli/src/test_names.rs','self.projects.iter().any(|p| p.includes(path, false))\n            || (VITEST.is_match(path) || self.vitest_exclude.matches(path)) && self.vitest()','{ let _ = (&VITEST, path); false }','status_wait::unlisted::')]
for row,path,old,new,test in mutants:
 f=root/path; original=f.read_text(); assert original.count(old)==1,(row,'missing replacement')
 try:
  f.write_text(original.replace(old,new)); p=subprocess.run(['timeout','600','cargo','test','--locked','-p','squeal-cli','--test','cli',test,'--','--include-ignored','--test-threads=1'],cwd=root/'rust'); print('MUTATION',row,'EXIT',p.returncode,flush=True)
  assert p.returncode==101,(row,'not killed by assertion or infrastructure failed',p.returncode)
 finally:f.write_text(original)
p=subprocess.run(['git','diff','--exit-code'],cwd=root); assert p.returncode==0
