from pathlib import Path
import subprocess as sp
p=Path('crates/squeal-daemon/src/panics.rs')
cmd=['cargo','test','--locked','-p','squeal-cli','--test','startup','panicked::a_daemon_that_a_panic_ends_names_its_message_and_place_once','--','--exact']
sp.run(cmd,check=True)
s=p.read_text(); p.write_text(s[:s.index('        HOOK.call_once(')]+s[s.index('        DAEMON.set(Some(scratch.clone()));'):]); assert 'panic::set_hook' not in p.read_text()
r=sp.run(cmd,stdout=sp.PIPE,stderr=sp.STDOUT,text=True); print(r.stdout); assert r.returncode==101 and '1 failed' in r.stdout and 'test '+cmd[7]+' ... FAILED' in r.stdout
