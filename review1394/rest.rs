#[test]
fn review1394_rest(){
    use std::{thread,time::{Instant,Duration}};
    let tmp=repo();let path=tmp.path().join("repo").canonicalize().unwrap();let root=path.to_str().unwrap();
    fs::create_dir(path.join("node_modules")).unwrap();
    fs::create_dir(path.join("data")).unwrap();
    let put=|n:&str,s:&str|fs::write(path.join(n),s).unwrap();
    put("package.json","{}");put(".gitignore","node_modules/\n*.tmp\n");
    let vt=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
    symlink(vt.canonicalize().unwrap(),path.join("node_modules/vitest")).unwrap();
    put("vitest.config.mjs","export default {test:{cache:false,include:['*.test.mjs']}};");
    put("squeal.config.json",r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    put("a.test.mjs","import fs from 'node:fs';import {test} from 'vitest';test('read',()=>{if(fs.readdirSync('data').includes('bad.tmp'))throw 1});");
    put("data/keep","x");
    let d=Daemon::init(&path);let registration=d.register(root,None,false);let id=registration["registration"].as_str().unwrap();
    let side=std::env::var("SIDE").unwrap();
    let status=||d.call("status",&[root,id,"files"]);
    let current=|s:&squeal_json::Value|s["files"].as_array().is_some_and(|files|!files.is_empty() && files[0]["current"].as_bool()==Some(true));
    let ticks=||{
        let st=fs::read_to_string(format!("/proc/{}/stat",d.pid())).unwrap();
        st.rsplit_once(')').unwrap().1.split_whitespace().skip(11).take(2).map(|s|s.parse::<u64>().unwrap()).sum::<u64>()
    };
    let looks=||fs::metadata(tmp.path().join("looks1394")).unwrap().len();
    let hidden=||tmp.path().join("hidden1394").exists();
    let free=||tmp.path().join("free1394").exists();
    wait(||current(&status()));println!("BEGIN {side} {}",status()["files"]);
    for i in 0..15 {
        put(&format!("data/m{i}.tmp"),"x");d.call("refresh",&[root,id]);thread::sleep(Duration::from_millis(70));
    }
    if side=="head"{assert!(hidden(),"not hidden");}
    put("data/bad.tmp","x");d.call("refresh",&[root,id]);
    let start=Instant::now();let before=looks();let mut freed=None;
    loop {
        let ms=start.elapsed().as_millis();
        if free() && freed.is_none(){freed=Some(ms);}
        let s=status();
        if (current(&s) && (side=="base" || free())) || ms>=60000 {
            println!("RECOVERY {side} ms={ms} hidden={} free_ms={freed:?} current={} looks={} {}",hidden(),current(&s),looks()-before,s["files"]);
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    thread::sleep(Duration::from_secs(2));
    let before=looks();let cpu=ticks();let begin=Instant::now();
    thread::sleep(Duration::from_secs(60));
    let used=ticks()-cpu;let n=looks()-before;
    println!("IDLE {side} ms={} ticks={used} looks={n}",begin.elapsed().as_millis());
    let end=status();println!("END {side} {}",end["files"]);assert!(current(&end));d.shutdown();
}
