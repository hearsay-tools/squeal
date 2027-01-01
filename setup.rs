use super::{*, boundary::spawn_via, guard::db, pace::finish, relay::Relay};
use std::sync::{Arc,atomic::{AtomicBool, Ordering}};

fn say(r: &Repo, args: &[&str]) -> (i32, Value) {
    let out = r.cmd(env!("CARGO_BIN_EXE_squeal")).args([&["status","--json"][..], args].concat()).output().unwrap();
    let v = parse(&String::from_utf8_lossy(&out.stdout)).unwrap();
    let code = out.status.code().unwrap();
    eprintln!("STATUS {code} rev {} {} failures {}",v["revision"],v["selection"],v["knownFailures"]);
    (code,v)
}
fn count(r:&Repo) -> i64 {
    db(r).query_row("SELECT count(*) FROM known_states s JOIN checks c ON s.check_id=c.id WHERE c.kind='setup' AND s.validity='current' AND s.outcome='fail'", [], |row| row.get(0)).unwrap()
}
#[test]
fn project_failure_during_proof() {
    let r = Arc::new(Repo::new());
    let put = |name:&str,text:&str| fs::write(r.root.join(name),text).unwrap();
    put(".gitignore", "node_modules/\n");
    std::os::unix::fs::symlink(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"), r.root.join("node_modules/vitest")).unwrap();
    put("package.json",r#"{"type":"module"}"#);
    put("squeal.config.json",r#"{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false},"checks":[{"name":"suite","runner":"vitest","at":"manual","tests":["y.test.mjs"]}]}"#);
    put("vitest.config.mjs", "export default {test:{cache:false,globalSetup:['./setup.mjs'],include:['*.test.mjs']}};");
    put("setup.mjs", "import fs from 'node:fs';export default function(){if(fs.existsSync('../down'))throw Error('missing service')}");
    for f in ["x.test.mjs","y.test.mjs"] { put(f,"import {it} from 'vitest';it('good',()=>{});"); }
    let args=["--wait=20000","x.test.mjs"];
    r.run(&["start"],0);
    assert_eq!(say(&r,&args).0,0);
    r.run(&["stop"],0);
    put("../down","offline");
    r.run(&["start"],0);
    assert_eq!(say(&r,&args).0,0);
    assert_eq!(count(&r),0);
    let gate=AtomicBool::new(true);
    let inside=r.clone();
    let relay=Relay::new(&r,move |s| {
        if s.checkpoint==2 && gate.swap(false,Ordering::AcqRel) {
            let start=Instant::now();
            let out=inside.cmd(env!("CARGO_BIN_EXE_squeal")).args(["run","suite","y.test.mjs"]).output().unwrap();
            eprintln!("SIBLING {out:?}");
            while count(&inside)==0 && start.elapsed()<Duration::from_millis(1500) {std::thread::sleep(Duration::from_millis(3));}
            eprintln!("CURRENT SETUPS {} after {:?}",count(&inside),start.elapsed());
        }
        false
    });
    let (child,_) = spawn_via(&r,&relay,&args);
    let (code,v,stderr)=finish(child);
    relay.drain();
    eprintln!("TIMELINE {}",relay.timeline());
    for c in relay.calls().iter().filter(|c| c.tag==4) {eprintln!("LOOK {} {}",c.body,c.reply);}
    eprintln!("RACE {code:?} rev {} {} failures {} {stderr}",v["revision"],v["selection"],v["knownFailures"]);
    let (after,_) = say(&r,&args);
    assert_eq!(count(&r),1);
    assert_eq!(after,1);
    assert_eq!(code,Some(after));
}
