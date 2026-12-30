
// A real recorded failure plus a second test held in its body. The helper is
// ready before the wait starts; it takes the pending byte only after a proof.
fn independent_tail(hold: u64) {
    use std::{io::{BufRead, BufReader, Write}, process::Stdio};
    let (r, mut daemon) = super::late::linted().expect("eslint fixture");
    fs::write(r.root.join(RUNS), "import test from 'node:test';test('known',()=>{throw Error('one red')});").unwrap();
    r.status(&["--wait=10000",RUNS],1);
    blocked(&r,PASSED,"");
    r.status(&["--wait=350",PASSED],3);
    let prior = r.status(&["--wait=5000",RUNS],1);
    assert_eq!(prior["selection"]["verdict"]["failures"]["tests"],1);
    assert!(prior["revision"].as_i64().unwrap() > 0);
    let mut helper = r.cmd("python3").args(["-u","-c", r#"
import fcntl,sys,time
with open('.git/squeal/store.sqlite','r+b') as db:
    print('ready')
    seconds = float(input())/1000
    fcntl.lockf(db, fcntl.LOCK_EX, 1, 1<<30)
    print('held')
    time.sleep(seconds)
"#]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut events=BufReader::new(helper.stdout.take().unwrap()).lines();
    assert_eq!(events.next().unwrap().unwrap(),"ready");
    let relay = Relay::new(&r, |_| false);
    let (child,start)=spawn_via(&r,&relay,&["--wait=1200", RUNS, PASSED]);
    sleep(ms(1185).saturating_sub(start.elapsed()));
    let n=proofs(&relay,false);
    writeln!(helper.stdin.take().unwrap(),"{hold}").unwrap();
    assert_eq!(events.next().unwrap().unwrap(),"held");
    let lock=start.elapsed();
    let (exit,v,text)=finish(child);
    let elapsed=start.elapsed();
    assert!(helper.wait().unwrap().success());
    release(&r); relay.drain(); r.stop(); daemon.wait().unwrap();
    let s=&v["selection"];
    println!("OBS hold={hold} lock={lock:?} proofs={n} elapsed={elapsed:?} exit={exit:?} prior={} rev={} available={} failures={} selection={s} stderr={text}",prior["revision"],v["revision"],v["available"],v["knownFailures"]);
    assert!(lock < ms(1200) && lock > ms(1170) && n>=2, "missed setup {}",relay.timeline());
    assert_eq!(exit,Some(3));
    assert_eq!(s["reason"],"unsynced");
    assert_eq!(s["result"],"none");
    assert_eq!(s,&v["wait"]);
    assert_eq!(state(s,RUNS)["verdict"],"fail");
    assert_eq!(state(s,PASSED)["state"],"pending");
    assert_eq!(s["verdict"]["failures"]["tests"],1,"lost the recorded failure");
    assert_eq!(v["available"].as_bool(),Some(true));
    assert_eq!(v["revision"],prior["revision"]);
    assert_eq!(s["verdict"]["revision"],prior["revision"]);
    assert_eq!(v["knownFailures"].as_array().unwrap().len(),1);
    assert!(!text.contains("Worktree: known failures 0"));
    assert_eq!(text.contains("the last look that finished"),hold>250);
    assert!(elapsed >= ms(1200+if hold>250 {235} else {60}) && elapsed < ms(1600));
}
#[test] fn independent_long() { independent_tail(8000); }
#[test] fn independent_brief() { independent_tail(100); }

// A publication in the gap between the last two successful reads. Hold lint
// inside the status transaction while an already-running test finishes.
#[test]
fn independent_publish() {
    use std::{io::{BufRead, BufReader, Write}, process::Stdio};
    let (r, mut daemon)=super::late::linted().unwrap();
    blocked(&r,PASSED,"throw Error('published in the gap');");
    let prior = r.status(&["--wait=750",PASSED],3);
    assert_eq!(prior["selection"]["reason"],"pending");
    let mut helper=r.cmd("python3").args(["-u","-c",r#"
import fcntl,sys,time,pathlib
main,lint=[open('.git/squeal/'+x+'.sqlite','r+b') for x in ('store','lint')]
print('ready'); input()
for db in (main,lint): fcntl.lockf(db, fcntl.LOCK_EX, 1, 1<<30)
print('held')
time.sleep(.045); main.close()
time.sleep(.055); pathlib.Path('../release').touch()
time.sleep(.130); lint.close()
"#]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut events=BufReader::new(helper.stdout.take().unwrap()).lines();
    assert_eq!(events.next().unwrap().unwrap(),"ready");
    let relay=Relay::new(&r, |_| false);
    let (child,start)=spawn_via(&r,&relay,&["--wait=1200",PASSED]);
    sleep(ms(1185).saturating_sub(start.elapsed()));
    writeln!(helper.stdin.take().unwrap()).unwrap();
    assert_eq!(events.next().unwrap().unwrap(),"held");
    let lock=start.elapsed();
    let (exit,v,text)=finish(child);
    let elapsed=start.elapsed();
    assert!(helper.wait().unwrap().success());
    relay.drain();
    let after=r.status(&["--wait=10000",PASSED],1);
    r.stop(); daemon.wait().unwrap();
    let s=&v["selection"];
    println!("GAP lock={lock:?} exit={exit:?} elapsed={elapsed:?} prior={} rev={} after={} known={} files={} counted={} reason={} text={text}",prior["revision"],v["revision"],after["revision"],v["knownFailures"],s["testFiles"],s["verdict"],s["reason"]);
    assert_eq!(exit,Some(3));
    assert!(lock < ms(1200) && proofs(&relay,false)>=2);
    assert_eq!(after["selection"]["verdict"]["failures"]["tests"],1);
}
