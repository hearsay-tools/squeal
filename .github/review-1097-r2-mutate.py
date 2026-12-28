import pathlib,sys
kind=sys.argv[1]
root=pathlib.Path('rust/crates')
def change(path,old,new):
 p=root/path
 s=p.read_text()
 assert s.count(old)==1,(str(p),s.count(old))
 p.write_text(s.replace(old,new))
if kind=='r2-no-announce':
 change('squeal-cli/src/run/mod.rs','live.wake(full)','live.wake(None)')
elif kind=='r2-no-settle':
 change('squeal-daemon/src/registration/drive/kept.rs','''            self.kept
                .kept
                .retain(|r| !matches!(r, Kept::All { fast: f, .. } if *f == fast));''','/* mutation: retained request is not settled by admission */')
elif kind=='r2-no-force':
 change('squeal-daemon/src/registration/drive/kept.rs','*force |= self.kept.forced(fast);','/* mutation: retained force ignored */')
elif kind=='r2-no-expiry':
 change('squeal-daemon/src/registration/drive/kept.rs','const LEAD_MS: u64 = 15_000;','const LEAD_MS: u64 = 60_000;')
else:
 assert kind in ('r2-base','r2-head')
print('BUILD',kind,flush=True)
