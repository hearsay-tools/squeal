
#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn review3_eslint_source_undo() {
    let repo = eslint("edit");
    let root = &repo.root;
    fs::write(root.join("eslint.config.mjs"),r#"
import {existsSync,writeFileSync} from 'node:fs';
const gate={create(context){return {DebuggerStatement(){
 if(!context.filename.endsWith('/old.js'))return;
 writeFileSync('../started','');
 const end=Date.now()+10000;
 while(!existsSync('../release')){
   if(Date.now()>end)throw Error('gate timed out');
   Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,10);
 }
}}}};
export default [{plugins:{probe:{rules:{gate}}},rules:{'no-debugger':'error','probe/gate':'error'}}];
"#).unwrap();
    let old = root.join("old.js");
    let new = root.join("new.js");
    fs::write(&old, "export default 0;").unwrap();
    fs::write(&new, "export default 1;").unwrap();
    let (pool, capacity) = single_slot(&repo);
    let h = pool.start(settings(root)).unwrap();
    h.refresh(false, end()).unwrap();
    let settled = |rev| {
        wait(|| {
            let progress = h.last().unwrap().analysis[1];
            assert!(!progress.problem, "{progress:?}");
            progress.revision == Some(rev) && !progress.pending
        })
    };
    settled(0);
    fs::write(&old, "debugger;").unwrap();
    wait(|| root.with_file_name("started").exists());
    assert_eq!(capacity.usage().unleased, 1);
    // While the first result is still computing, change a different file, then
    // supersede the blocked violation. Neither edit may have to wait for lint.
    fs::write(&old,"export default 3;").unwrap();
    assert_eq!(h.refresh(false, end()).unwrap().observation.revision, 2);
    fs::write(&old,"debugger;").unwrap();
    assert_eq!(h.refresh(false, end()).unwrap().observation.revision, 3);
    fs::write(root.with_file_name("release"), "").unwrap();
    settled(3);
    assert_eq!(capacity.usage(), Default::default());
    let paths = writer::snapshot(&repo.scratch, StoreKind::Lint, |tx| {
        tx.prepare("SELECT path FROM transitions t JOIN checks c ON t.check_id=c.id")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()
    })
    .unwrap();
    let rows = writer::snapshot(&repo.scratch, StoreKind::Lint, |tx| {
        tx.prepare("SELECT c.path,s.outcome,s.judged_revision FROM states s JOIN checks c ON s.check_id=c.id WHERE c.path='old.js'")?
            .query_map([], |r| Ok((r.get::<_, String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()
    }).unwrap();
    let out=std::process::Command::new(std::env::var_os("SQUEAL_NODE").unwrap()).args(["node_modules/eslint/bin/eslint.js","--format","json","old.js"]).current_dir(root).output().unwrap();
    let raw=String::from_utf8_lossy(&out.stdout);
    eprintln!("ESLINT source ABA transitions={paths:?} states={rows:?} fresh={raw}");
    assert!(raw.contains("no-debugger"));assert_eq!(paths,["old.js"]);assert_eq!(rows,[("old.js".into(),"fail".into(),3)]);
    assert!(!h.retire(end()).unwrap().failed);
}

