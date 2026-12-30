fn delayed_status(r: &Repo, delay: u64) -> Relay {
    use std::sync::atomic::{AtomicBool, Ordering};
    let once=AtomicBool::new(false);
    Relay::new(r, move |s| {
        if s.tag==STATUS && !once.swap(true,Ordering::SeqCst) { sleep(ms(delay)); }
        false
    })
}

#[test]
fn review_lint_late_wake_after_edit() {
    let eslint=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/eslint");
    let r=Repo::new();
    let put=|p:&str,t:&str|fs::write(r.root.join(p),t).unwrap();
    std::os::unix::fs::symlink(eslint.canonicalize().unwrap(),r.root.join("node_modules/eslint")).unwrap();
    put(".gitignore","node_modules/\n");
    put("package.json","{}");
    put("eslint.config.mjs","export default [{rules:{'no-debugger':'error'}}];");
    put("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"lint":{"enabled":true,"tools":["eslint"],"include":["**/*.mjs"]},"coverage":{"enabled":false}}"#);
    put(RUNS,"import test from 'node:test'; debugger; test('pass',()=>{});");
    let mut daemon=r.start();
    r.run(&["run","lint","--wait","20000"],1);
    let initial=r.status(&[RUNS,"--wait=15000"],0);
    let db=rusqlite::Connection::open(r.root.join(".git/squeal/lint.sqlite")).unwrap();
    assert!(db.execute("UPDATE meta SET value=json_set(value, '$.revision', -1) WHERE key LIKE 'lint-cursor:%'",[]).unwrap()>0);
    let relay=delayed_status(&r,1100);
    let (child,start)=spawn_via(&r,&relay,&["--wait=3700",RUNS]);
    let signal=|name:&str| assert!(std::process::Command::new("kill").arg(name).arg(child.id().to_string()).status().unwrap().success());
    sleep(ms(2320).saturating_sub(start.elapsed()));
    let n=proofs(&relay,false);
    // Suspend only this waiting client across its scheduled wake, never the daemon.
    signal("-STOP");
    put(RUNS,"import test from 'node:test'; test('fail',()=>{throw Error('late edit')});");
    let red=r.cmd(env!("CARGO_BIN_EXE_squeal")).args(["status","--json","--wait=700",RUNS]).output().unwrap();
    let seen=start.elapsed();
    sleep(ms(3150).saturating_sub(start.elapsed()));
    signal("-CONT");
    let (code,v,text)=finish(child);
    let finished=start.elapsed();
    relay.drain();
    r.stop();
    assert!(daemon.wait().unwrap().success());
    let checked=squeal_json::parse(&String::from_utf8(red.stdout).unwrap()).unwrap();
    println!("LINT initial {} proofs before edit {n} red seen {seen:?}: {:?} {}\nreturned at {finished:?}: {code:?} {text} {}\n{}",initial["revision"],red.status.code(),checked["selection"],v["selection"],relay.timeline());
    assert!(n>=2 && seen < ms(3150));
    assert_eq!(red.status.code(),Some(1));
    assert_ne!(code, Some(0),"pass after edit when waking late for lint");
}

#[test]
fn review_unrecorded_edit() {
    let r = Repo::new();
    fs::write(r.root.join("squeal.config.json"),r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"inputs":{"*.test.mjs":["*.txt"]},"coverage":{"enabled":false}}"#).unwrap();
    fs::write(r.root.join("data.txt"),"one").unwrap();
    fs::write(r.root.join(PASSED),"import test from 'node:test';test('a',()=>{});").unwrap();
    let mut daemon=r.start();
    r.status(&["--wait=10000",PASSED],0);
    blocked(&r,RUNS,"");
    r.status(&["--wait=300",RUNS],3);
    r.status(&["--wait=10000",PASSED],0);
    let initial=r.status(&["data.txt"],3);
    println!("before: {}",initial["selection"]);
    let (child,start)=super::pace::spawn(&r,&["--wait=3500","data.txt"]);
    sleep(ms(1650).saturating_sub(start.elapsed()));
    let signal=|name:&str|assert!(r.cmd("kill").args([name,&daemon.id().to_string()]).status().unwrap().success());
    // As in the CLI's alive test, hold the real owner busy through the deadline.
    signal("-STOP");
    fs::write(r.root.join("data.txt"),"edited on disk").unwrap();
    let output=child.wait_with_output();
    signal("-CONT");
    release(&r);
    let out=output.unwrap();
    let v=squeal_json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap();
    let text=String::from_utf8(out.stderr).unwrap();
    println!("BUSY {:?} {:?} {}\n{} {}",start.elapsed(),out.status.code(),text,v["daemon"],v["selection"]);
    r.stop();
    daemon.wait().unwrap();
    assert_eq!(out.status.code(),Some(3));
    assert_eq!(v["selection"],v["wait"]);
    assert_eq!(v["selection"]["unseen"][0]["path"],"data.txt", "dropped disk edit");
    assert_eq!(state(&v["selection"],PASSED)["state"],"unseen-edit");
}

fn locked(kind:&str) {
    let eslint=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/eslint");
    let r=Repo::new();
    let put=|p:&str,t:&str|fs::write(r.root.join(p),t).unwrap();
    std::os::unix::fs::symlink(eslint.canonicalize().unwrap(),r.root.join("node_modules/eslint")).unwrap();
    put(".gitignore","node_modules/\n");
    put("package.json","{}");
    put("eslint.config.mjs","export default [{rules:{'no-debugger':'error'}}];");
    put("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"lint":{"enabled":true,"tools":["eslint"],"include":["**/*.mjs"]},"coverage":{"enabled":false}}"#);
    put(RUNS,"import test from 'node:test'; debugger; test('pass',()=>{});");
    let mut daemon=r.start();
    r.run(&["run","lint","--wait","20000"],1);
    let initial=r.status(&[RUNS,"--wait=15000"],0);
    let db=rusqlite::Connection::open(r.root.join(".git/squeal/lint.sqlite")).unwrap();
    assert!(db.execute("UPDATE meta SET value=json_set(value, '$.revision', -1) WHERE key LIKE 'lint-cursor:%'",[]).unwrap()>0);
    // Hold the pending byte after the general status snapshot, for the named lint read only.
    let home=r.home.clone();
    let lock=home.join("locked");
    let mut locker=r.cmd("python3").args(["-c",r#"
import fcntl,pathlib,time
root=pathlib.Path('..'); start=time.monotonic()
with open('.git/squeal/lint.sqlite','r+b') as f:
 while not (root/'arm').exists() and time.monotonic()-start<6: time.sleep(.001)
 fcntl.lockf(f,fcntl.LOCK_EX,1,1073741824)
 (root/'locked').touch()
 while not (root/'unlock').exists() and time.monotonic()-start<8: time.sleep(.001)
"#]).spawn().unwrap();
    let relay=Relay::new(&r, move |s:&Seen| {
        if s.tag==STATUS && !home.join("arm").exists() { sleep(ms(850)); }
        if s.pass>ms(900) && s.checkpoint==2 && !home.join("arm").exists(){
            fs::write(home.join("arm"),"").unwrap();
            let stop=Instant::now()+ms(500);
            while !home.join("locked").exists() && Instant::now()<stop { sleep(ms(1)); }
        }
        false
    });
    let paths = match kind {
        "dir" => vec!["."],
        "glob" => vec!["*.test.mjs",RUNS],
        "alias" => vec![RUNS,"./x.test.mjs"],
        _ => vec![RUNS],
    };
    let (mut child,start)=spawn_via(&r,&relay,&[&["--wait=2490"][..], &paths].concat());
    while !lock.exists() && start.elapsed()<ms(2750) {sleep(ms(2));}
    sleep(ms(65));
    let at=start.elapsed();
    let n=proofs(&relay,false);
    let open=child.try_wait().unwrap().is_none();
    let signal=|name:&str|assert!(r.cmd("kill").args([name,&daemon.id().to_string()]).status().unwrap().success());
    signal("-STOP");
    if kind=="deleted" { fs::remove_file(r.root.join(RUNS)).unwrap(); }
    else if kind!="control" {put(RUNS,"import test from 'node:test';test('red',()=>{throw Error('new red')});");}
    sleep(ms(160));
    fs::write(r.home.join("unlock"),"").unwrap();
    let unlocked=start.elapsed();
    let out=child.wait_with_output();
    let elapsed=start.elapsed();
    signal("-CONT");
    let out=out.unwrap();
    assert!(locker.wait().unwrap().success());
    let v=squeal_json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap();
    relay.drain();
    let code=out.status.code();
    println!("LOCK {kind} initial={} edit={at:?} proofs={n} waiting={open} release={unlocked:?} elapsed={elapsed:?} code={code:?} {}\n{}\n{}",initial["revision"],v["selection"], String::from_utf8_lossy(&out.stderr),relay.timeline());
    if kind!="control" && kind!="deleted" {
        let red=r.status(&["--wait=10000",RUNS],1);
        println!("Confirmed red after resume {kind}: {}",red["selection"]);
    }
    r.stop();
    assert!(daemon.wait().unwrap().success());
    assert!(lock.exists() && open && n==2 && unlocked<ms(2380));
    assert_eq!(v["wait"],v["selection"]);
    if kind!="control" { assert_ne!(code, Some(0),"passed after {kind} edit during locked lint read"); }
}
#[test] fn review_locked_dir(){locked("dir");}
#[test] fn review_locked_alias(){locked("alias");}
#[test] fn review_locked_deleted(){locked("deleted");}
#[test] fn review_locked_glob(){locked("glob");}
#[test] fn review_locked_control(){locked("control");}
