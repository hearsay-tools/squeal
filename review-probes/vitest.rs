#[test]
#[ignore]
fn review_real_vitest_200_rounds() {
    use std::{collections::BTreeMap, time::Instant};
    let r = Repo::new();
    fs::remove_file(r.root.join("x.test.mjs")).unwrap();
    fs::write(r.root.join(".gitignore"), "node_modules/\n*.ignored\n").unwrap();
    std::os::unix::fs::symlink(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"), r.root.join("node_modules/vitest")).unwrap();
    fs::write(r.root.join("package.json"), "{\"type\":\"module\"}").unwrap();
    fs::write(r.root.join("squeal.config.json"), "{\"coverage\":{\"enabled\":false},\"tierSize\":20}").unwrap();
    fs::write(r.root.join("vitest.config.mjs"), "export default {test:{cache:false,isolate:true,include:['*.test.mjs'],maxWorkers:1}};").unwrap();
    fs::create_dir(r.root.join("box")).unwrap();
    fs::write(r.root.join("box/input.txt"), "input").unwrap();
    for (name, body) in [
        ("names", "import {readdirSync} from 'node:fs';it('names',()=>expect(readdirSync(new URL('./box',import.meta.url)).sort()).toEqual(['input.txt']));"),
        ("recursive", "import {readdirSync} from 'node:fs';it('recursive',()=>expect(readdirSync(new URL('./box',import.meta.url),{recursive:true}).sort()).toEqual(['input.txt']));"),
        ("glob", "const files=import.meta.glob('./box/**/*',{query:'?raw',import:'default',eager:true});it('glob',()=>expect(Object.keys(files).sort()).toEqual(['./box/input.txt']));"),
    ] {
        fs::write(r.root.join(format!("{name}.test.mjs")), format!("import {{it,expect}} from 'vitest';{body}")).unwrap();
    }
    let mut child = r.start();
    r.run(&["warmup"],0);
    let initial = r.status(&["--wait=60000", "."],0);
    assert_eq!(initial["selection"]["result"], "pass", "{initial}");
    let mut saved = Instant::now();
    let mut changed = saved;
    let mut finished = 0;
    let mut mismatch = Vec::new();
    for round in 0..200 {
        let delay = [0,10,100,1900,2100][(round/6)%5];
        let elapsed = saved.elapsed();
        if elapsed < Duration::from_millis(delay) { std::thread::sleep(Duration::from_millis(delay)-elapsed); }
        let age_saved=saved.elapsed().as_millis();
        let age_change=changed.elapsed().as_millis();
        let kind=(round/2)%3;
        let name=["hot.ignored","empty","hot.txt"][kind];
        let p=r.root.join("box").join(name);
        let add=round%2==0;
        if add { if kind==1 { fs::create_dir(&p).unwrap(); } else { fs::write(&p,"added").unwrap(); } }
        else if kind==1 { fs::remove_dir(&p).unwrap(); } else { fs::remove_file(&p).unwrap(); }
        changed=Instant::now();
        let out = r.cmd(env!("CARGO_BIN_EXE_squeal")).args(["status","--json","--wait=60000","."]).output().unwrap();
        let json=String::from_utf8_lossy(&out.stdout);
        let value=parse(&json).unwrap_or_else(|e|panic!("round {round}: {e}: {json}"));
        let sel=&value["selection"];
        if sel["outcome"]!="settled" || sel["testFiles"].as_array().is_none_or(|a|a.len()!=3) {
            eprintln!("VITEST UNFINISHED round={round} code={:?} state={sel}",out.status.code());
            mismatch.push(round);
            continue;
        }
        let got: BTreeMap<String,String> = sel["testFiles"].as_array().unwrap().iter().map(|f| {
            assert_eq!(f["state"], "current", "round={round} {f}");
            (f["path"].as_str().unwrap().into(),f["verdict"].as_str().unwrap().into())
        }).collect();
        saved=Instant::now();
        let report=r.home.join("plain.json");
        let plain=r.cmd("node").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest/vitest.mjs")).args(["run","--reporter=json","--outputFile"]).arg(&report).output().unwrap();
        let raw=fs::read_to_string(&report).unwrap_or_else(|e|panic!("plain round {round}: {e}: {plain:?}"));
        let plain_json=parse(&raw).unwrap();
        let want:BTreeMap<String,String>=plain_json["testResults"].as_array().unwrap().iter().map(|f| {
            (std::path::Path::new(f["name"].as_str().unwrap()).file_name().unwrap().to_str().unwrap().to_string(),if f["status"]=="passed" {"pass".to_string()} else {"fail".to_string()})
        }).collect();
        eprintln!("VITEST round={round} add={add} kind={name} requested_ms={delay} since_save_ms={age_saved} since_change_ms={age_change} squeal={got:?} plain={want:?} code={:?}",out.status.code());
        if got!=want { mismatch.push(round); }
        finished+=1;
    }
    r.stop();
    child.wait().unwrap();
    eprintln!("VITEST FINAL finished={finished} unfinished_or_mismatched={mismatch:?}");
    assert_eq!(finished,200);
    assert!(mismatch.is_empty());
}
