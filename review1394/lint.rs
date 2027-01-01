#[test]
fn review1394_lint(){
    use std::{thread,time::Duration};
    for warm in [true,false] {
        let tmp=repo();let path=tmp.path().join("repo").canonicalize().unwrap();let root=path.to_str().unwrap();
        fs::create_dir(path.join("node_modules")).unwrap();
        let pkg=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/oxlint");
        symlink(pkg.canonicalize().unwrap(),path.join("node_modules/oxlint")).unwrap();
        fs::create_dir(path.join("data")).unwrap();
        let put=|n:&str,s:&str|fs::write(path.join(n),s).unwrap();
        put("package.json","{}");put(".gitignore","node_modules/\n*.tmp\n");
        put(".oxlintrc.json",r#"{"rules":{"no-debugger":"error"}}"#);
        let vt=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
        symlink(vt.canonicalize().unwrap(),path.join("node_modules/vitest")).unwrap();
        put("vitest.config.mjs","export default {test:{cache:false,include:['*.test.mjs']}};");
        put("squeal.config.json",r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"lint":{"enabled":true,"tools":["oxlint"],"include":["data/*.js"]}}"#);
        put("a.test.mjs","import fs from 'node:fs';import {test} from 'vitest';test('read',()=>{if(fs.readdirSync('data').includes('bad.tmp'))throw 1});");
        let clean="export const x=1;";let bad="debugger;";
        put("data/case.js",if warm{clean}else{bad});
        let d=Daemon::init(&path);let registration=d.register(root,None,false);let id=registration["registration"].as_str().unwrap();
        let status=||d.call("status",&[root,id,"files"]);
        let check=|at:&str,n:i64,reader:bool|{
            let mut k=0;
            wait(||{let s=status();let l=&s["observation"]["lint"];k+=1;
                if k==90{println!("waiting {at} {s}");}
                let ready=l["fail"]==n && l["pending"].as_bool()==Some(false) && s["files"].as_array().is_some_and(|files|!files.is_empty() && files[0]["current"].as_bool()==Some(reader));
                if ready{println!("LINT {at} {l} current={reader}");}ready});
        };
        if warm{
            check("before",0,true);
            let mut files=0;
            for i in 0..50 {
                put(&format!("data/m{i}.tmp"),"x");files+=1;
                d.call("refresh",&[root,id]);thread::sleep(Duration::from_millis(70));
                if tmp.path().join("hidden1394").exists(){break;}
            }
            assert!(tmp.path().join("hidden1394").exists(),"no hiding");
            println!("HIDDEN after {files}");
            put("data/case.js",bad);check("during",1,false);
            check("timer",1,true);
            put("data/case.js",clean);check("after",0,true);
        }else{check("cold",1,true);}
        d.shutdown();
    }
}
