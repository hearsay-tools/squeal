"""One guard of 032-1357 taken out at a time: a test must turn red."""
import pathlib, subprocess as sp, sys
E='crates/squeal-engine/src/'
M=[('the queue is not read','crates/squeal-watch/src/native.rs','        let more = self.pump();\n        !more && !self.feed.unnamed','        let more = false;\n        !more && !self.feed.unnamed'),
('a marker counts as nothing','crates/squeal-watch/src/native.rs','!more && !self.feed.unnamed && self.told_all()','!more && self.told_all()'),
('the settings are not compared',E+'listing/git.rs','            && members.settings == self.repo.settings();','            ;'),
('the index is not compared',E+'listing/git.rs','            && members.index == index(&self.repo.root)\n',''),
('the lists are not compared',E+'listing/git.rs','            && members.lists == self.ignore_lists()\n            && members.settings','            && members.settings')]
M+=[('the settings are not compared for a look',E+'listing/git.rs','            || old.settings != self.repo.settings()\n',''),
('the lists are not compared for a look',E+'listing/git.rs','            || old.lists != self.ignore_lists()\n','')]
M+=[('a list that fails fails the look',E+'listing/git.rs','(Err(_), Some(old)) =>','(Err(_), Some(old)) if false =>')]
bad=0
for name,f,a,b in M:
    p=pathlib.Path(f); s=p.read_text(); assert s.count(a)==1,(name,s.count(a)); p.write_text(s.replace(a,b))
    r=sp.run('cargo test --locked -j 4 -p squeal-engine --lib -- listing::git',shell=True,capture_output=True,text=True); p.write_text(s)
    built='test result' in r.stdout; red=built and r.returncode!=0
    print(('RED   ' if red else 'GREEN ' if built else 'NO BUILD '),name,[l for l in r.stdout.splitlines() if 'FAILED' in l or 'names.rs' in l][:3],'' if built else r.stderr[-1500:],flush=True); bad+=not red
sys.exit(bad>0)
