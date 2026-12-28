import pathlib,subprocess,json
p=pathlib.Path('rust/crates/squeal-daemon/tests/service/pressure.rs');q=pathlib.Path('rust/crates/squeal-daemon/src/service/registry.rs')
a=p.read_text();b=q.read_text()
test='''
#[test]
fn background_contact_does_not_refresh_pressure_grace() {
    let f = Fixture::new();
    let (mut r, call) = offered(&f);
    let root = call.settings.root.clone();
    let id = call.handle.incarnation().to_owned();
    drop(r.background(&root, &id, Instant::now() + Duration::from_secs(5)).unwrap());
    let Slot::Active { activity, .. } = r.roots.values().next().unwrap() else { panic!() };
    assert!(activity.used.elapsed() >= Duration::from_secs(1));
}
'''
cmd=['cargo','test','--manifest-path','rust/Cargo.toml','--locked','-j','2','-p','squeal-daemon','--features','dev-harness','--lib','background_contact_does_not_refresh_pressure_grace','--','--nocapture','--test-threads=1']
try:
 p.write_text(a+test)
 for name in ('grace-control','poll-renews-grace'):
  if name=='poll-renews-grace':q.write_text(b.replace('activity.contact(Instant::now());','activity.touch(Instant::now());',1))
  out=subprocess.run(cmd,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
  print(out.stdout,flush=True);print(json.dumps(dict(mutation=name,code=out.returncode)),flush=True)
finally:
 p.write_text(a);q.write_text(b)
