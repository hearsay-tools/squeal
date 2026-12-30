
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
