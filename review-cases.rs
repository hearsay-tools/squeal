
#[test]
fn review_edit_adds_reader() {
    let r = reader("");
    let old = r.status(&["data.txt"],3)["revision"].as_i64().unwrap();
    let relay = moving(&r);
    let (sel, why) = wait(&r, &relay, || {
        fs::write(r.root.join("extra.test.mjs"), "import test from 'node:test'; test('extra',()=>{});").unwrap();
        fs::write(r.root.join("data.txt"), "edited").unwrap();
        release(&r);
    });
    println!("EDIT original {old}, returned {sel}\n{}",relay.timeline());
    let now = r.status(&["--wait=10000","data.txt"],0);
    assert_eq!(now["selection"]["testFiles"].as_array().unwrap().len(),3);
    assert!(proofs(&relay,false)>0 && proofs(&relay,true)>0);
    assert!(sel["verdict"]["revision"].as_i64().unwrap() > old, "edit was hidden: {why}");
    assert_eq!(sel["reason"],"unsynced");
    assert_eq!(sel["complete"].as_bool(), Some(false));
    assert_eq!(sel["testFiles"].as_array().unwrap().len(),3);
}

#[test]
fn review_hold() {
    use squeal_json::{object,to_string};
    let r = reader("");
    let relay = moving(&r);
    let (child,start)=spawn_via(&r,&relay,&["--wait=6000","data.txt"]);
    sleep(ms(2300).saturating_sub(start.elapsed()));
    let db = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap();
    db.busy_timeout(ms(5000)).unwrap();
    let id = squeal_store::layout::worktree_id_for(&r.root).unwrap();
    let held = object! {"v"=>1,"entries"=>vec![object!{
        "command"=>"review","token"=>"t","since"=>1,"until"=>9_000_000_000_000_i64,
        "child"=>Value::Null,"wrapper"=>Value::Null,"placement"=>"p","remoteMachineId"=>"m"
    }]};
    db.execute("INSERT INTO meta VALUES (?,?)", (format!("command-hold:{id}"), to_string(&held))).unwrap();
    let (code,v,text)=finish(child);
    release(&r);
    relay.drain();
    println!("HOLD {code:?} {text} {} {}\n{}",v["holds"],v["selection"],relay.timeline());
    assert!(proofs(&relay,false)>0);
    assert_eq!(code, Some(3));
    assert_eq!(v["wait"],v["selection"]);
    assert_eq!(v["selection"]["result"],"none");
    assert_eq!(v["holds"][0]["command"],"review");
    assert!(!text.contains("the last look that finished"));
}

fn delayed_status(r: &Repo, delay: u64) -> Relay {
    use std::sync::atomic::{AtomicBool, Ordering};
    let once=AtomicBool::new(false);
    Relay::new(r, move |s| {
        if s.tag==STATUS && !once.swap(true,Ordering::SeqCst) { sleep(ms(delay)); }
        false
    })
}

#[test]
fn review_failure_after_one_slow_plain_look() {
    let r=reader("throw Error('late-red')");
    let relay=delayed_status(&r,1100);
    let (child,start)=spawn_via(&r,&relay,&["--wait=2900", "data.txt"]);
    sleep(ms(2290).saturating_sub(start.elapsed()));
    release(&r);
    let red=r.status(&["--wait=400", RUNS],1);
    let seen=start.elapsed();
    let (code,v,text)=finish(child);
    let finished=start.elapsed();
    relay.drain();
    println!("LATE red seen at {seen:?}: {}\nreturned after {finished:?}: {code:?} {text} {}\n{}",red["selection"], v["selection"],relay.timeline());
    assert!(seen<ms(2900));
    assert_eq!(v["wait"],v["selection"]);
    assert_eq!(code,Some(1),"already visible failure was missed");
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
// A real SQLite read exclusion. The write variant instead holds the WAL writer
// lock: readers including the marker can go on, but recording an ask cannot.
const MAIN_LOCK: &str = r#"
import fcntl,pathlib,time,sys,sqlite3
root=pathlib.Path('..'); now=time.monotonic
stage,where=sys.argv[1:]; start=now()
main=open('.git/squeal/store.sqlite','r+b'); lint=open('.git/squeal/lint.sqlite','r+b') if where in ('both','lint') else None
def block(f):fcntl.lockf(f,fcntl.LOCK_EX,1,1073741824)
def free(f):fcntl.lockf(f,fcntl.LOCK_UN,1,1073741824)
(root/'ready3').touch()
while not (root/'arm3').exists() and now()-start<10:time.sleep(.001)
if stage=='writer':
 db=sqlite3.connect('.git/squeal/store.sqlite');db.execute('BEGIN IMMEDIATE')
elif stage=='lintread' and lint:block(lint)
elif where=='lint':pass
else:block(main)
if stage!='lintread' and lint:block(lint)
(root/'locked3').touch()
if stage=='lintread' and lint:time.sleep(.04);block(main)
if stage=='bursts':
 i=0
 while not (root/'end3').exists() and now()-start<27:
  time.sleep([.030,.065,.100][i%3]); free(main)
  if lint:free(lint)
  time.sleep(.045);i+=1;block(main)
  if lint:block(lint)
 print('BURSTS',where,i)
else:
 while not (root/'end3').exists() and now()-start<12:time.sleep(.001)
"#;
fn await3(p:&std::path::Path){let end=Instant::now()+ms(6000);while !p.exists(){assert!(Instant::now()<end,"missed {p:?}");sleep(ms(1));}}
fn main_case(stage:&'static str, where_:&'static str){
    let (r,mut daemon)=super::late::linted().unwrap();
    let normal=stage!="lintpause";
    if normal {
        let db=rusqlite::Connection::open(r.root.join(".git/squeal/lint.sqlite")).unwrap();
        assert!(db.execute("UPDATE meta SET value=json_set(value, '$.revision', 0) WHERE key LIKE 'lint-cursor:%'",[]).unwrap()>0);
    }
    let mut locker=r.cmd("python3").args(["-c",MAIN_LOCK,stage,where_]).spawn().unwrap();
    await3(&r.home.join("ready3"));
    let arm=r.home.join("arm3"); let lock=r.home.join("locked3");
    let mark=||{fs::write(&arm,"").unwrap();await3(&lock);};
    let pause=matches!(stage,"ordinary"|"deadline"|"lintpause");
    if stage=="ordinary" || stage=="deadline" { blocked(&r,RUNS,""); r.status(&["--wait=300",RUNS],3); }

    if stage=="bursts" {mark();}
    let at_marker=matches!(stage,"marker"|"snapshot"|"pathless"|"lintread"|"fast"|"slow-fail");
    let home=r.home.clone();
    if stage=="slow-fail" {fs::write(r.root.join(RUNS),"import test from 'node:test';test('red',()=>{throw Error('red')});").unwrap(); r.status(&["--wait=5000",RUNS],1);}
    let relay=Relay::new(&r,move |s|{
        if s.checkpoint==2 && !home.join("arm3").exists() && at_marker {
            fs::write(home.join("arm3"),"").unwrap(); await3(&home.join("locked3"));
        }
        false
    });
    let mut args=match stage {
        "snapshot"=>vec![RUNS], "pathless"=>vec!["--wait=1700"],"bursts"=>vec!["--wait=20000",RUNS],
        "deadline"|"ordinary"|"lintpause"=>vec!["--wait=1550",RUNS],
        "slow-fail"=>vec!["--wait=220",RUNS],
        _=>vec!["--wait=2250",RUNS],
    };
    if stage=="printing" {args.extend(vec![RUNS;1300]);}
    let (mut child,start)=spawn_via(&r,&relay,&args);
    let mut first=Vec::new();
    if stage=="printing" {
        use std::io::Read;
        let mut b=[0u8;1]; child.stdout.as_mut().unwrap().read_exact(&mut b).unwrap(); first.push(b[0]);
        super::late::signal("-STOP",child.id());mark();
    }
    if pause {
        sleep(ms(if stage=="deadline" {1450}else{690}).saturating_sub(start.elapsed()));
        super::late::signal("-STOP",child.id());mark();
    }
    await3(&lock);
    let locked=start.elapsed(); let mut changed=None;
    if stage!="bursts" {
        if stage=="fast" {sleep(ms(8));} else {sleep(ms(70));}
        if !matches!(stage,"fast"|"slow-fail"|"pathless") {
            fs::write(r.root.join(RUNS),"import test from 'node:test';test('red',()=>{throw Error('red')});").unwrap();
            changed=Some(start.elapsed());
        }
        if pause {sleep(ms(1620).saturating_sub(start.elapsed()));super::late::signal("-CONT",child.id());}
        if stage=="printing" {super::late::signal("-CONT",child.id());}
        if stage!="fast" {sleep(ms(190));}
        fs::write(r.home.join("end3"),"").unwrap();
        if stage=="ordinary" || stage=="deadline" {release(&r);}
    }
    let out=child.wait_with_output().unwrap(); let elapsed=start.elapsed();
    if stage=="bursts" {
        for k in 1..10 {
           sleep(ms(50));let t=Instant::now();let x=r.status(&["--wait=20000",RUNS],0);
           println!("PULSE {where_} k={k} ms={} waited={}",t.elapsed().as_millis(),x["selection"]["waitedMs"]);
        }
        fs::write(r.home.join("end3"),"").unwrap();
    }
    assert!(locker.wait().unwrap().success());relay.drain();first.extend(out.stdout);
    let v=squeal_json::parse(std::str::from_utf8(&first).unwrap()).unwrap();let sel=&v["selection"];
    let code=out.status.code(); let p=proofs(&relay,false);
    println!("MAIN {where_} {stage} lock={locked:?} edit={changed:?} ticks={p} elapsed={elapsed:?} code={code:?} revision={} result={} reason={} file={} lint={} outcome={}",v["revision"],sel["result"],sel["reason"],sel["testFiles"][0],sel["lint"]["pending"],v["wait"]["outcome"]);
    if stage!="printing" && changed.is_some() && code==Some(0) {println!("UNSAFE {stage} {where_}: {sel}\n{}",relay.timeline());}
    if changed.is_some() {r.status(&["--wait=10000",RUNS],1);}
    r.stop();assert!(daemon.wait().unwrap().success());
    if stage=="bursts" {assert!(code==Some(0) && elapsed < ms(20000));}
    if stage!="printing" && changed.is_some(){assert_ne!(code, Some(0));}
}
macro_rules! stages {($($test:ident:$stage:literal,$which:literal;)*)=>{$(#[test] fn $test(){main_case($stage,$which);})*}}
stages!{
review_main_marker:"marker","main"; review_both_marker:"marker","both";
review_main_snapshot:"snapshot","main"; review_both_snapshot:"snapshot","both";
review_main_pathless:"pathless","main"; review_both_pathless:"pathless","both";
review_main_ordinary:"ordinary","main"; review_both_ordinary:"ordinary","both";
review_main_deadline:"deadline","main"; review_both_deadline:"deadline","both";
review_main_lintpause:"lintpause","main"; review_both_lintpause:"lintpause","both";
review_both_lintread:"lintread","both";
review_main_fast:"fast","main"; review_both_fast:"fast","both";
review_main_printing:"printing","main"; review_both_printing:"printing","both";
review_main_bursts:"bursts","main"; review_both_bursts:"bursts","both";
review_lint_slow_fail:"slow-fail","lint";review_main_slow_fail:"slow-fail","main"; review_both_slow_fail:"slow-fail","both";
}
fn writer_case(where_:&str){
 let r=super::guard::configure_lookup();
 let mut daemon=r.start();let until=Instant::now()+ms(5000);
 while r.status(&[RUNS],3)["selection"]["reason"]!="not-current" {assert!(Instant::now()<until);}
 let _lint=rusqlite::Connection::open(r.root.join(".git/squeal/lint.sqlite")).unwrap();
 let mut locker=r.cmd("python3").args(["-c",MAIN_LOCK,"writer",where_]).spawn().unwrap();
 await3(&r.home.join("ready3"));
 let home=r.home.clone();let relay=Relay::new(&r,move|s|{if s.checkpoint==2 && !home.join("arm3").exists(){fs::write(home.join("arm3"),"").unwrap();await3(&home.join("locked3"));}false});
 let (child,start)=spawn_via(&r,&relay,&["--wait=5000",RUNS]);
 await3(&r.home.join("locked3"));sleep(ms(130));fs::write(r.home.join("end3"),"").unwrap();
 let (code,v,text)=finish(child);let elapsed=start.elapsed();relay.drain();assert!(locker.wait().unwrap().success());
 println!("WRITER {where_} elapsed={elapsed:?} code={code:?} proofs={} asked={} {text}",proofs(&relay,false),v["selection"]["asked"]);
 r.stop();daemon.wait().unwrap();assert_eq!(code,Some(0));assert!(proofs(&relay,false)>1);
}
#[test]fn review_main_writer(){writer_case("main");}
#[test]fn review_both_writer(){writer_case("both");}
// A known red with a blocked lint read, or a red and a running neighbour that
// just had a last look. Do not edit or interrupt either process during the lock.
fn tail_block(lint:bool,hold:u64){
    let (r,mut daemon)=super::late::linted().unwrap();
    fs::write(r.root.join(RUNS),"import test from 'node:test';test('red',()=>{throw Error('stored failure')});").unwrap();
    r.status(&["--wait=10000",RUNS],1);
    if !lint {blocked(&r,PASSED,""); r.status(&["--wait=300",PASSED],3);}
    let initial=r.status(&["--wait=5000",RUNS],1);
    let mut locker=r.cmd("python3").args(["-c",MAIN_LOCK,if lint{"lintread"}else{"marker"},if lint{"both"}else{"main"}]).spawn().unwrap();
    await3(&r.home.join("ready3"));
    let home=r.home.clone();
    let relay=Relay::new(&r,move|s|{
        if s.checkpoint==2 && !home.join("arm3").exists() && (lint || s.pass>=ms(1100)) {
            if lint{fs::write(home.join("arm3"),"").unwrap();await3(&home.join("locked3"));}
            else {fs::write(home.join("last3"),"").unwrap();}
        }
        false
    });
    let args: &[&str]=if lint{&["--wait=220",RUNS]}else{&["--wait=1200",RUNS,PASSED]};
    let (child,start)=spawn_via(&r,&relay,args);
    if !lint {await3(&r.home.join("last3"));sleep(ms(12));fs::write(r.home.join("arm3"),"").unwrap();}
    await3(&r.home.join("locked3"));let at=start.elapsed();let n=proofs(&relay,false);
    let home=r.home.clone();let ender=std::thread::spawn(move||{sleep(ms(hold));fs::write(home.join("end3"),"").unwrap();});
    let (code,v,text)=finish(child);let elapsed=start.elapsed();
    ender.join().unwrap();assert!(locker.wait().unwrap().success());relay.drain();if !lint{release(&r);}
    let s=&v["selection"];
    println!("TAIL lint={lint} hold={hold} lock={at:?} proofs={n} elapsed={elapsed:?} code={code:?} revision={} available={} result={} reason={} files={} fails={} known={} before={} msg={text}",v["revision"],v["available"],s["result"],s["reason"],s["testFiles"],s["verdict"]["failures"],v["knownFailures"].as_array().map_or(0,|x|x.len()),initial["revision"]);
    if v["available"].as_bool()!=Some(true) {println!("UNAVAIL {v}");}
    r.stop();daemon.wait().unwrap();assert_ne!(code, Some(0));
}
#[test] fn review_tail_both_normal(){tail_block(true,300);}
#[test] fn review_tail_both_first_retry(){tail_block(true,5600);}
#[test] fn review_tail_both_stop(){tail_block(true,10600);}
#[test] fn review_tail_main_normal(){tail_block(false,300);}
#[test] fn review_tail_main_first_retry(){tail_block(false,5600);}
#[test] fn review_tail_main_stop(){tail_block(false,10600);}
