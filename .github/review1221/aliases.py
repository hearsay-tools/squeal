from pathlib import Path
import os,subprocess as sp
root=Path.cwd()/'crates/squeal-engine';tmp=Path(os.environ['TMPDIR']);target=Path(os.environ['CARGO_TARGET_DIR']); deps=target/'debug/deps'
os.environ.update(CARGO_MANIFEST_DIR=str(root),CARGO_TARGET_TMPDIR=str(tmp))
tests=root/'tests'; helpers=(tests/'assembly.rs').read_text().split('fn result(')[0]
helpers+=f'#[path="{root.parent}/squeal-daemon/tests/common/late.rs"] mod late;\n'
walk=(tests/'assembly/shared_walks.rs').read_text().split('fn filled(')[0].replace('"pnpm.rs"',f'"{tests}/assembly/pnpm.rs"')
(tmp/'probe.rs').write_text(helpers+'#[path="walk.rs"] mod walk;')
(tmp/'walk.rs').write_text(walk+r'''
#[test]
fn review(){
 let candidate=std::env::var("SIDE").unwrap()=="alias";
 for (label,find,to,from) in [("folder","'ui?local'","/src","ui?local/later"),("regex",r"/^kit\?(.+)$/","/src/$1.mjs","kit?later")] {
  let create=|name:&str,present:bool|{
   let t=worktree(name);
   let test=format!("import {{it}} from 'vitest';it('query',async()=>{{await import('{from}').catch(()=>0)}});");
   t.write("t0.test.mjs",&test);
   let cfg=format!("export default {{resolve:{{alias:[{{find:{find},replacement:import.meta.dirname+'{to}'}},{{find:'~',replacement:import.meta.dirname+'/src'}}]}},test:{{cache:false,include:['*.test.mjs'],maxWorkers:2}}}};");
   t.write("vitest.config.mjs",&cfg);
   if present {t.write("src/later.mjs","export default 1;");}
   t
  };
  for (donor,receiver) in [(false,true),(true,false),(false,false)] {
   let store=Arc::new(Store::default()); let a=create("a",donor);let b=create("b",receiver);
   let (mut e,log)=start(&a,Some(&store));let original=settled(&mut e);
   until_in(10,||log.all().iter().any(|m|m.contains("stored")));e.shutdown().unwrap();
   let n={let rows=store.rows.lock().unwrap();println!("ROW {label} donor={donor} receiver={receiver} log={:?}",log.all());
    for (_,_,c) in rows.iter(){println!("RAW {} {:?} {:?}",c.test_file.path,c.paths,c.packages.as_ref().map(|p|p.imports.iter().map(|q|q.name.as_str()).collect::<Vec<_>>()));}
    rows.iter().filter(|(_,_,c)|c.test_file.path=="t0.test.mjs").count()};
   let (mut e,took)=start(&b,Some(&store)); let got=settled(&mut e);e.shutdown().unwrap();let fresh=alone(&b);
   println!("RESULT {label} {donor}->{receiver} t0 stored={n} donor={} recipient={} fresh={} all_equal={} log={:?}",original["t0.test.mjs"],got["t0.test.mjs"],fresh["t0.test.mjs"],got==fresh,took.all());
   assert_eq!(got,fresh);
   assert_eq!(original["t0.test.mjs"]==fresh["t0.test.mjs"],donor==receiver);
   if candidate {
    if !donor {assert_eq!(n,0);}
    took.has("5 taken over from other worktrees");
    assert!(!took.all().iter().any(|m|m.contains("is another here")));
   }
  }
 }
}
''')
for name in ['probe.rs','walk.rs']:
 p=tmp/name;p.write_text(p.read_text().replace('env!("CARGO_MANIFEST_DIR")','env!("REVIEW_ENGINE")').replace(str(tests/'assembly/pnpm.rs'),str(tmp/'pnpm.rs')))
(tmp/'pnpm.rs').write_text((tests/'assembly/pnpm.rs').read_text().replace('env!("CARGO_MANIFEST_DIR")','env!("REVIEW_ENGINE")'))
os.environ['REVIEW_ENGINE']=str(root)
manifest='''[package]
name="review-query"
version="0.0.0"
edition="2024"
[[test]]
name="probe"
path="probe.rs"
[profile.dev.package]
libsqlite3-sys = { opt-level = 3 }
rusqlite = { opt-level = 3 }
sha2 = { opt-level = 3 }
[dependencies]
'''
for crate in ['squeal-engine','squeal-worktree','squeal-json','squeal-scheduler','squeal-store','squeal-wire']:
 manifest+=f'{crate} = {{path="{root.parent/crate}"}}\n'
(tmp/'Cargo.toml').write_text(manifest);(tmp/'Cargo.lock').write_bytes(Path('Cargo.lock').read_bytes())
sp.run(['cargo','test','--offline','--manifest-path',tmp/'Cargo.toml','--test','probe','--','--exact','walk::review','--nocapture'],check=True)
