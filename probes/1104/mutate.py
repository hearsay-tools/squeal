import pathlib,subprocess,sys,json,os
root=pathlib.Path('rust/crates/squeal-daemon'); changed={}
def edit(p,a,b):
 p=root/p;t=p.read_text();changed.setdefault(p,t);assert a in t,(str(p),a);p.write_text(t.replace(a,b,1))
def run(name,args):
 p=subprocess.run(args,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True);print(p.stdout,flush=True);print(json.dumps(dict(mutation=name,code=p.returncode)),flush=True);return p.returncode
# Exercise confirmed polls with new-file scope, not just first admission.
p=root/'tests/service/idle/admission/pressure.rs';text=p.read_text();changed[p]=text
text=text.replace('    pending(admit(&s).unwrap());\n    assert!(engine(&s).answering());','    let w = pending(admit(&s).unwrap());\n    let w = pending(s.call(Action::Poll(w)).unwrap());\n    assert!(engine(&s).answering());\n    s.call(Action::Cancel(w)).unwrap();',1)
p.write_text(text);probe=text
cmd=['cargo','test','--manifest-path','rust/Cargo.toml','--locked','-j','2','-p','squeal-daemon','--features','dev-harness','--lib','service::idle::admission::pressure::new_files_keep_the_waiters_place','--','--nocapture','--test-threads=1']
# Determine module spelling from actual test list, preserving explicit filter.
listing=subprocess.check_output(cmd[:cmd.index('service::idle::admission::pressure::new_files_keep_the_waiters_place')]+['--','--list'],text=True)
name=next(l.split(': test')[0] for l in listing.splitlines() if l.endswith('new_files_keep_the_waiters_place: test'))
cmd[cmd.index('service::idle::admission::pressure::new_files_keep_the_waiters_place')]=name
try:
 run('scope-control',cmd)
 edit(pathlib.Path('src/service/hooks/drive/idle.rs'),'let scope = has_scope(ctx)?;','let scope = false;')
 run('scope-omitted',cmd)
 for p,t in changed.items():p.write_text(probe if p.name=='pressure.rs' else t)
 # Only new-file scope is disregarded. Same named test must turn red.
 edit(pathlib.Path('src/service/hooks/drive/idle.rs'),'!i.files.is_empty() || i.new_files','!i.files.is_empty()')
 run('new-files-exception',cmd)
 for p,t in changed.items():p.write_text(t)
 # Restoring foreground use on idle polls must stop this exact boundary test.
 p=root/'tests/service/pressure.rs'
 changed.setdefault(p,p.read_text())
 p.write_text(p.read_text()+'''
#[test]
fn background_contact_does_not_refresh_pressure_grace() {
    let f = Fixture::new();
    let (mut r, call) = offered(&f);
    let root = call.settings.root.clone();
    let id = call.handle.incarnation().to_owned();
    drop(r.background(&root, &id, end()).unwrap());
    let Slot::Active { activity, .. } = r.roots.values().next().unwrap() else { panic!() };
    assert!(activity.used.elapsed() >= Duration::from_secs(1));
}
''')
 grace=cmd.copy();grace[grace.index(name)]='background_contact_does_not_refresh_pressure_grace'
 run('grace-control',grace)

 edit(pathlib.Path('src/service/registry.rs'),'activity.contact(Instant::now());','activity.touch(Instant::now());')
 cli=['cargo','test','--manifest-path','rust/Cargo.toml','--locked','-j','2','-p','squeal-cli','--test','cli','daemon::restart::waiter::resumed::pressure::parked_waiters_leave_room_for_another_attended_session','--','--nocapture','--test-threads=1']
 run('poll-renews-grace',grace)
 for p,t in changed.items():p.write_text(t)
 # Under no pressure call the otherwise-pressure-only handoff each tick.
 edit(pathlib.Path('src/service/supervise.rs'),'self.reap_history(now);','self.reap_history(now);\n        self.registry.lock().unwrap().make_room();')
 run('build-without-pressure',['cargo','build','--manifest-path','rust/Cargo.toml','--locked','-j','2','-p','squeal-cli'])
 run('without-pressure',['python3','probes/1104/probe.py','N','rust/target/debug/squeal','1','mutant'])
finally:
 for p,t in changed.items():p.write_text(t)
