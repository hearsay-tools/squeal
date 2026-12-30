
#[test]
fn review1209_daemon_source_aba() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", false);
    let root=&repo.root;
    let home=root.parent().unwrap();
    let policy=root.join("squeal.config.json");
    let mut v=squeal_json::parse(&fs::read_to_string(&policy).unwrap()).unwrap();
    let squeal_json::Value::Object(ref mut obj)=v else {unreachable!()};
    obj.insert("lint",squeal_json::object!{"enabled"=>true,"tools"=>squeal_json::array!["oxlint"],"include"=>squeal_json::array!["subject.js"]});
    obj.insert("checks",squeal_json::array![squeal_json::object!{"name"=>"style","lint"=>true,"at"=>"edit"}]);
    fs::write(&policy,squeal_json::to_string(&v)).unwrap();
    symlink(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/oxlint").canonicalize().unwrap(),root.join("node_modules/oxlint")).unwrap();
    fs::write(root.join(".oxlintrc.json"),r#"{"rules":{"no-debugger":"error"}}"#).unwrap();
    let file=root.join("subject.js");
    fs::write(&file,"export default 0;").unwrap();
    let mut config=settings(root);
    let wrapper=home.join("node");
    let script=r#"#!/bin/sh
if [ "$2" = --format ]; then
 echo "$*" >> ../calls
 if [ -f ../arm ]; then
    echo > ../entered
    while [ ! -f ../read ]; do /bin/sleep .005; done
    NODE_BIN "$@" > ../report
    code=$?
    echo "$code" > ../done
    while [ ! -f ../return ]; do /bin/sleep .005; done
    /bin/cat ../report
    exit "$code"
 fi
fi
exec NODE_BIN "$@"
"#;
    fs::write(&wrapper,script.replace("NODE_BIN",config.node.to_str().unwrap())).unwrap();
    fs::set_permissions(&wrapper,fs::Permissions::from_mode(0o700)).unwrap();
    config.node=wrapper;
    let (pool,_capacity)=single_slot(&repo);
    let h=pool.start(config).unwrap();
    h.refresh(false,end()).unwrap();
    let settled=|rev| wait(||{
        let progress=h.last().unwrap().analysis[1];
        assert!(!progress.problem,"{progress:?}");
        progress.revision==Some(rev)&&!progress.pending
    });
    settled(0);
    fs::write(home.join("arm"),"").unwrap();
    let edit=|text:&str|{
        fs::write(&file,text).unwrap();
        let n=h.refresh(false,end()).unwrap().observation.revision;
        eprintln!("edit {n}: {text}");n
    };
    assert_eq!(edit("debugger;"),1);
    wait(||home.join("entered").exists());
    assert_eq!(edit("export default 2;"),2);
    fs::write(home.join("read"),"").unwrap();
    wait(||home.join("done").exists());
    eprintln!("in flight: {}",fs::read_to_string(home.join("report")).unwrap());
    assert_eq!(edit("debugger;"),3);
    fs::remove_file(home.join("arm")).unwrap();
    fs::write(home.join("return"),"").unwrap();
    settled(3);
    let status=h.last().unwrap().analysis[1];
    let rows=writer::snapshot(&repo.scratch,StoreKind::Lint,|tx|{
        tx.prepare("SELECT s.outcome, s.judged_revision, r.outcome FROM states s JOIN results r ON r.check_id=s.check_id AND r.key=s.judged_key")?
          .query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()
    }).unwrap();
    let transitions=writer::snapshot(&repo.scratch,StoreKind::Lint,|tx|{
        tx.prepare("SELECT kind FROM transitions ORDER BY id")?.query_map([],|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()
    }).unwrap();
    let output=std::process::Command::new(std::env::var_os("SQUEAL_NODE").unwrap()).arg(std::env::var_os("OXBIN").unwrap()).args(["--format","json","--threads","1","--","subject.js"]).current_dir(root).output().unwrap();
    let fresh=String::from_utf8(output.stdout).unwrap();
    eprintln!("daemon: {status:?} rows={rows:?} events={transitions:?} calls={} fresh={fresh}",fs::read_to_string(home.join("calls")).unwrap().lines().count());
    assert!(!h.retire(end()).unwrap().failed);
    assert!(fresh.contains("no-debugger"));
    assert_eq!(status.fail,1,"daemon differs from fresh oxlint");
    assert_eq!(transitions,["pass-to-fail"]);
}
