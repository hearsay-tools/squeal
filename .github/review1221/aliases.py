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
args=['rustc','--edition=2024','--test',tmp/'probe.rs','-o',tmp/'probe','-L',f'dependency={deps}']
for crate in ['squeal_engine','squeal_worktree','squeal_json','squeal_scheduler','squeal_store','squeal_wire']:
 [lib]=list(deps.glob('lib'+crate+'-*.rlib'));args+=['--extern',f'{crate}={lib}']
sp.run(args,check=True);sp.run([tmp/'probe','--exact','walk::review','--nocapture'],check=True)
