import subprocess as sp,sys,os,pathlib
case=sys.argv[1];os.chdir('rust');os.environ['SQUEAL_NODE']=shutil_node=sp.check_output(['which','node'],text=True).strip()
trials={
 'key':('engine','keying','an_env_file_that_comes_changes_or_goes_moves_every_key','engine/src/keying/reads/build.rs','runner.files.push(name.clone());','// omitted'),
 'process':('engine','assembly','vitest_5_follows_env_files_that_a_package_loads_once','engine/src/assembly/writer.rs','self.restart |= anew && !self.hosts.is_empty();','let _ = anew;'),
 'tell':('remote','remote','an_ignored_env_file_on_either_side_refuses_no_run_and_is_told_once','remote/src/lane/env_files.rs','if !new.is_empty() {','if false {'),
 'wait':('cli','cli','a_wait_for_an_env_file_is_a_wait_for_the_tests_of_its_project','cli/src/status_wait/mod.rs','Duration::from_secs(5);','Duration::ZERO;')}
crate,test,filter,path,was,now=trials[case];p=pathlib.Path('crates/squeal-'+path)
args=['cargo','test','--locked','-p','squeal-'+crate,'--test',test,filter,'--']+([] if case in ('key','tell') else ['--ignored'])
def run(phase,n):
 r=sp.run(args,text=True,capture_output=True,timeout=260);s=r.stdout+'\n'+r.stderr
 print('PROBE',case,phase,n,r.returncode,[x[:250] for x in s.splitlines() if 'test result:' in x or ' ... ' in x or 'panicked at' in x])
 if '1 passed' in s and r.returncode==0:return 'green'
 print(s[-2000:]);return 'red' if '1 failed' in s else 'error'
original=p.read_text();assert was in original
for phase in ('control','mutation'):
 if phase=='mutation':p.write_text(original.replace(was,now,1))
 for n in range(1,1+(5 if case=='wait' else 1)):
  status=run(phase,n)
  if status!='green':break
 if phase=='control' and status!='green':break
p.write_text(original)
