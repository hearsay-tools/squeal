use super::*;
use crate::common::git;
const FILE:&str="probe.test.mjs";
fn project(root:&Path, case:&str, log:&Path) {
    for (p,s) in [("package.json",r#"{"type":"module","private":true}"#), ("package-lock.json",r#"{"lockfileVersion":3}"#),
    ("squeal.config.json",r#"{"baseline":{"onStart":"lookup-then-run-missing"},"lint":{"enabled":false},"coverage":{"enabled":false}}"#),
    (".gitignore","node_modules\nsandbox/tmp-*\n"),("sandbox/keep","2"),("data/value","2")] {world::put(root,p,s);}
    world::put(root,"vitest.config.mjs",&world::config(2));
    fs::create_dir(root.join("node_modules")).unwrap();
    std::os::unix::fs::symlink(world::vitest(), root.join("node_modules/vitest")).unwrap();
    let body=match case {
        "loop" => r#"const d='sandbox/tmp-'+randomUUID(); fs.mkdirSync(d);
            if(fs.existsSync(d+'/unused')) throw Error('unexpected');"#,
        "parent" => r#"const d=fs.mkdtempSync('sandbox/tmp-');
            if(fs.existsSync(d+'/unused'))throw Error('unexpected');"#,
        "missing" => r#"const d='sandbox/tmp-'+randomUUID(); fs.mkdirSync(d);
            fs.symlinkSync(path.resolve('data'),d+'/into','dir');
            if(fs.existsSync(d+'/into/blocked'))throw Error('blocked');"#,
        "child" => r#"const d=fs.mkdtempSync('sandbox/tmp-');
            fs.symlinkSync(path.resolve('data'),d+'/into','dir');
            even(execFileSync(process.execPath,['-e',`process.stdout.write(require('node:fs').readFileSync('${d}/into/value'))`]).toString());"#,
        _=>panic!()
    };
    world::put(root,FILE,&world::test(&format!(r#"
import {{randomUUID}} from 'node:crypto';import path from 'node:path';import {{execFileSync}} from 'node:child_process';
test('probe',()=>{{fs.appendFileSync({log:?},'x');{body}
fs.rmSync(d,{{recursive:true,force:true}});}});
"#)));
}
fn runs(log:&Path)->usize {fs::read(log).unwrap_or_default().len()}
fn start(r:&Repo)->Life {Life::new(r,&r.root,"review",Some(Rc::new(Machine::new())))}
fn verdict(r:&Repo,l:&Life)->Option<bool> {
    r.read(|tx|tx.query_row("SELECT min(s.outcome='pass') FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND s.validity='current' AND c.test_path=?",(&l.id,FILE),|row|row.get(0)))
}
fn info(r:&Repo,l:&Life,case:&str,when:&str) {
    let reads:Vec<String>=r.read(|tx|tx.prepare("SELECT CAST(value AS TEXT) FROM meta WHERE key LIKE 'observed%'")?.query_map([],|row|row.get(0))?.collect());
    let keys:Vec<String>=r.read(|tx|tx.prepare("SELECT key FROM test_file_keys WHERE worktree_id=? AND key IS NOT NULL")?.query_map([&l.id],|row|row.get(0))?.collect());
    eprintln!("REVIEW {case} {when} {FILE} verdict={:?} keys={keys:?} reads={reads:?}",verdict(r,l));
}
fn measure(r:&Repo,l:&mut Life,log:&Path,case:&str,when:&str,n:usize) -> Vec<usize> {
    let mut before=runs(log);let mut numbers=vec![];
    for i in 0..n {
        if i>0 {l.look();}
        l.round();
        let now=runs(log);numbers.push(now-before);before=now;
        eprintln!("REVIEW {case} {when} {FILE} round={} starts={} current={:?}",i+1,numbers[i],verdict(r,l));
    }
    info(r,l,case,when);
    numbers
}
#[test] #[ignore]
fn five() {
    let tmp=tempfile::tempdir().unwrap();let log=tmp.path().join("start");
    let r=Repo::init(|root|project(root,"loop",&log));let mut l=start(&r);
    let counts=measure(&r,&mut l,&log,"loop","no edits",5);
    eprintln!("REVIEW {FILE} five rounds {counts:?}");
    if std::env::var("SIDE").unwrap()=="base" {assert!(counts.iter().sum::<usize>()>1);} else {
        assert_eq!(&counts[2..],&[0,0,0]);assert_eq!(verdict(&r,&l),Some(true));
    }
    l.end();
}
fn examine(case:&str) {
    let tmp=tempfile::tempdir().unwrap();let log=tmp.path().join("start");
    let r=Repo::init(|root|project(root,case,&log)); let mut l=start(&r);
    assert!(world::plain(&r.root)[FILE]);
    measure(&r,&mut l,&log,case,"initial",4);
    match case {
        "parent"=>fs::rename(r.root.join("sandbox"),r.root.join("moved")).unwrap(),
        "missing"=>world::put(&r.root,"data/blocked","stop"),
        "child"=>world::put(&r.root,"data/value","3"),
        _=>panic!()
    }
    git(&r.root,&["add","-A"]);
    l.look(); info(&r,&l,case,"first look");
    measure(&r,&mut l,&log,case,"after edit",4);
    let warm=verdict(&r,&l);
    let c=Repo::init(|root|copy(&r.root,root));let mut cold=start(&c);
    measure(&c,&mut cold,&log,case,"cold fresh store",4);
    let fresh=verdict(&c,&cold); let plain=world::plain(&c.root)[FILE];
    eprintln!("COMPARE {case} {FILE} warm={warm:?} cold={fresh:?} plain={plain}");
    assert!(!plain);assert_ne!(fresh,Some(true));assert_ne!(warm,Some(true),"wrong pass: {case}");
    if std::env::var("SIDE").unwrap()=="head" {assert_eq!(fresh,Some(false));assert_eq!(warm,fresh);}
    cold.end();l.end();
}
#[test] #[ignore] fn parent(){examine("parent")}
#[test] #[ignore] fn missing(){examine("missing")}
#[test] #[ignore] fn child(){examine("child")}
