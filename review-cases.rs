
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
