//! Block inside the real ESLint bridge, never inside a writer transaction.
use super::*;
use squeal_daemon::writer;
use squeal_store::StoreKind;
use std::{fs, os::unix::fs::symlink, path::Path};

fn eslint(at: &str) -> Repo {
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", false);
    configure(&repo.root, at, "*.js");
    repo
}

fn configure(root: &Path, at: &str, include: &str) {
    let config = root.join("squeal.config.json");
    let mut policy = squeal_json::parse(&fs::read_to_string(&config).unwrap()).unwrap();
    let squeal_json::Value::Object(ref mut p) = policy else {
        unreachable!()
    };
    p.insert("baseline", squeal_json::object! {"onStart"=>"lookup-only"});
    p.insert("lint",squeal_json::object!{"enabled"=>true,"tools"=>squeal_json::array!["eslint"],"include"=>squeal_json::array![include]});
    p.insert(
        "checks",
        squeal_json::array![squeal_json::object! {"name"=>"style","lint"=>true,"at"=>at}],
    );
    fs::write(config, squeal_json::to_string(&policy)).unwrap();
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/eslint");
    symlink(
        package.canonicalize().unwrap(),
        root.join("node_modules/eslint"),
    )
    .unwrap();
    fs::write(root.join("package.json"), "{}").unwrap();
    fs::write(
        root.join("eslint.config.mjs"),
        "export default [{rules:{'no-debugger':'error'}}];",
    )
    .unwrap();
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn stale_eslint_completion_cannot_publish_or_drop_a_newer_delta() {
    let repo = eslint("edit");
    let root = &repo.root;
    fs::write(root.join("eslint.config.mjs"),r#"
import {existsSync,writeFileSync} from 'node:fs';
const gate={create(context){return {DebuggerStatement(){
 if(!context.filename.endsWith('/old.js'))return;
 writeFileSync('../started','');
 const end=Date.now()+10000;
 while(!existsSync('../release')){
   if(Date.now()>end)throw Error('gate timed out');
   Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,10);
 }
}}}};
export default [{plugins:{probe:{rules:{gate}}},rules:{'no-debugger':'error','probe/gate':'error'}}];
"#).unwrap();
    let old = root.join("old.js");
    let new = root.join("new.js");
    fs::write(&old, "export default 0;").unwrap();
    fs::write(&new, "export default 1;").unwrap();
    let (pool, capacity) = single_slot(&repo);
    let h = pool.start(settings(root)).unwrap();
    h.refresh(false, end()).unwrap();
    let settled = |rev| {
        wait(|| {
            let progress = h.last().unwrap().analysis[1];
            assert!(!progress.problem, "{progress:?}");
            progress.revision == Some(rev) && !progress.pending
        })
    };
    settled(0);
    fs::write(&old, "debugger;").unwrap();
    wait(|| root.with_file_name("started").exists());
    assert_eq!(capacity.usage().unleased, 1);
    // While the first result is still computing, change a different file, then
    // supersede the blocked violation. Neither edit may have to wait for lint.
    fs::write(&new, "debugger; // current").unwrap();
    assert_eq!(h.refresh(false, end()).unwrap().observation.revision, 2);
    fs::write(&old, "export default 2;").unwrap();
    assert_eq!(h.refresh(false, end()).unwrap().observation.revision, 3);
    fs::write(root.with_file_name("release"), "").unwrap();
    settled(3);
    assert_eq!(capacity.usage(), Default::default());
    let paths = writer::snapshot(&repo.scratch, StoreKind::Lint, |tx| {
        tx.prepare("SELECT path FROM transitions t JOIN checks c ON t.check_id=c.id")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()
    })
    .unwrap();
    assert_eq!(paths, ["new.js"]);
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn manual_lint_releases_only_the_requested_snapshot() {
    let repo = eslint("manual");
    let file = repo.root.join("new.js");
    fs::write(&file, "debugger;").unwrap();
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    h.refresh(false, end()).unwrap();
    let held = |revision| {
        wait(|| {
            let status = h.last().unwrap().analysis[1];
            assert!(!status.problem);
            status.revision == Some(revision) && status.pending && status.wake_at.is_none()
        })
    };
    held(0);
    assert!(h.request_groups(&["style", "unknown"], end()).is_err());
    assert_eq!(h.request_groups(&["style"], end()).unwrap(), 0);
    wait(|| h.last().unwrap().analysis[1].fail == 1);
    fs::write(&file, "export default 2;").unwrap();
    h.refresh(false, end()).unwrap();
    held(1);
    let queued = crate::late::beside_edit(|| h.request_groups(&["style"], end()));
    assert_eq!(queued, 0);
    wait(|| {
        let status = h.last().unwrap().analysis[1];
        status.revision == Some(1) && !status.pending && status.fail == 0
    });
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn linked_source_is_unknown_without_reading_target_then_recovers() {
    let repo = Repo::live(journal::PASS, false);
    configure(&repo.root, "edit", "subject.js");
    let file = repo.root.join("subject.js");
    let target = repo.root.with_file_name("shared.js");
    fs::write(&target, "debugger;").unwrap();
    let untouched = std::time::UNIX_EPOCH;
    fs::File::open(&target)
        .unwrap()
        .set_times(fs::FileTimes::new().set_accessed(untouched))
        .unwrap();
    symlink("../shared.js", &file).unwrap();
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    h.refresh(false, end()).unwrap();
    wait(|| h.last().unwrap().analysis[1].revision == Some(0));
    let result = h.last().unwrap().analysis[1];
    assert_eq!(target.metadata().unwrap().accessed().unwrap(), untouched);
    assert!(!result.pending && !result.problem, "{result:?}");
    assert_eq!((result.unknown, result.fail), (1, 0));
    fs::remove_file(&file).unwrap();
    fs::write(&file, "debugger;").unwrap();
    h.refresh(false, end()).unwrap();
    wait(|| {
        let result = h.last().unwrap().analysis[1];
        !result.pending && result.unknown == 0 && result.fail == 1
    });
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn linked_first_lint_waits_for_the_shared_slot_then_retries() {
    let repo = Repo::live(BLOCK, true);
    let peer = repo.linked();
    configure(&peer, "edit", "subject.js");
    fs::write(peer.join("subject.js"), "debugger;").unwrap();
    let (pool, capacity) = single_slot(&repo);
    let a = pool.start(settings(&repo.root)).unwrap();
    wait(|| a.temp().join("starts").exists() && capacity.usage().local == 1);
    let b = pool.start(settings(&peer)).unwrap();
    b.refresh(false, end()).unwrap();
    wait(|| b.last().unwrap().analysis[1].revision == Some(0));
    let result = b.last().unwrap().analysis[1];
    assert!(
        result.pending && !result.problem && result.wake_at.is_some(),
        "{result:?}"
    );
    assert_eq!(result.fail, 0);
    let waits = || {
        writer::snapshot(&repo.scratch, StoreKind::Lint, |tx| {
            tx.query_row(
                "SELECT count(*) FROM meta WHERE key LIKE 'lint-cpu-wait:%'
                 AND json_extract(value,'$.cause')='queue' AND json_extract(value,'$.limit')=1",
                [],
                |row| row.get::<_, i64>(0),
            )
        })
        .unwrap()
    };
    assert_eq!(waits(), 1);
    assert_eq!(capacity.usage().local, 1);
    // 032-1085: what failed there is run here once, and takes its turn too.
    fs::write(b.temp().join("go"), "").unwrap();
    fs::write(a.temp().join("go"), "").unwrap();
    wait(|| {
        assert_eq!(capacity.usage().unleased, 0);
        let result = b.last().unwrap().analysis[1];
        result.revision == Some(0) && !result.pending && result.fail == 1
    });
    assert_eq!(waits(), 0);
    wait(|| b.temp().join("starts").exists() && capacity.usage() == Default::default());
    assert_eq!(fs::read(b.temp().join("starts")).unwrap(), b"x");
    assert!(!a.retire(end()).unwrap().failed);
    assert!(!b.retire(end()).unwrap().failed);
}

mod hosted;

#[test]
fn review1209_daemon_source_aba() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", false);
    let root=&repo.root;
    let home=root.parent().unwrap();
    let policy=root.join("squeal.config.json");
    let mut v=squeal_json::parse(&fs::read_to_string(&policy).unwrap()).unwrap();
    let squeal_json::Value::Object(ref mut obj)=v else {unreachable!()};
    obj.insert("lint",squeal_json::object!{"enabled"=>true,"tools"=>squeal_json::array!["oxlint"],"include"=>squeal_json::array!["subject.js"]});
    obj.insert("checks",squeal_json::array![squeal_json::object!{"name"=>"style","lint"=>true,"at"=>"edit"}]);
    fs::write(&policy,squeal_json::to_string(&v)).unwrap();
    symlink(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/oxlint").canonicalize().unwrap(),root.join("node_modules/oxlint")).unwrap();
    fs::write(root.join(".oxlintrc.json"),r#"{"rules":{"no-debugger":"error"}}"#).unwrap();
    let file=root.join("subject.js");
    fs::write(&file,"export default 0;").unwrap();
    let mut config=settings(root);
    let wrapper=home.join("node");
    let script=r#"#!/bin/sh
if [ "$2" = --format ]; then
 echo "$*" >> ../calls
 if [ -f ../arm ]; then
    echo > ../entered
    while [ ! -f ../read ]; do /bin/sleep .005; done
    NODE_BIN "$@" > ../report
    code=$?
    echo "$code" > ../done
    while [ ! -f ../return ]; do /bin/sleep .005; done
    /bin/cat ../report
    exit "$code"
 fi
fi
exec NODE_BIN "$@"
"#;
    fs::write(&wrapper,script.replace("NODE_BIN",config.node.to_str().unwrap())).unwrap();
    fs::set_permissions(&wrapper,fs::Permissions::from_mode(0o700)).unwrap();
    config.node=wrapper;
    let (pool,_capacity)=single_slot(&repo);
    let h=pool.start(config).unwrap();
    h.refresh(false,end()).unwrap();
    let settled=|rev| wait(||{
        let progress=h.last().unwrap().analysis[1];
        assert!(!progress.problem,"{progress:?}");
        progress.revision==Some(rev)&&!progress.pending
    });
    settled(0);
    fs::write(home.join("arm"),"").unwrap();
    let edit=|text:&str|{
        fs::write(&file,text).unwrap();
        let n=h.refresh(false,end()).unwrap().observation.revision;
        eprintln!("edit {n}: {text}");n
    };
    assert_eq!(edit("debugger;"),1);
    wait(||home.join("entered").exists());
    assert_eq!(edit("export default 2;"),2);
    fs::write(home.join("read"),"").unwrap();
    wait(||home.join("done").exists());
    eprintln!("in flight: {}",fs::read_to_string(home.join("report")).unwrap());
    assert_eq!(edit("debugger;"),3);
    fs::remove_file(home.join("arm")).unwrap();
    fs::write(home.join("return"),"").unwrap();
    settled(3);
    let status=h.last().unwrap().analysis[1];
    let rows=writer::snapshot(&repo.scratch,StoreKind::Lint,|tx|{
        tx.prepare("SELECT s.outcome, s.judged_revision, r.outcome FROM states s JOIN results r ON r.check_id=s.check_id AND r.key=s.judged_key")?
          .query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()
    }).unwrap();
    let transitions=writer::snapshot(&repo.scratch,StoreKind::Lint,|tx|{
        tx.prepare("SELECT kind FROM transitions ORDER BY id")?.query_map([],|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()
    }).unwrap();
    let output=std::process::Command::new(std::env::var_os("SQUEAL_NODE").unwrap()).arg(std::env::var_os("OXBIN").unwrap()).args(["--format","json","--threads","1","--","subject.js"]).current_dir(root).output().unwrap();
    let fresh=String::from_utf8(output.stdout).unwrap();
    eprintln!("daemon: {status:?} rows={rows:?} events={transitions:?} calls={} fresh={fresh}",fs::read_to_string(home.join("calls")).unwrap().lines().count());
    assert!(!h.retire(end()).unwrap().failed);
    assert!(fresh.contains("no-debugger"));
    assert_eq!(status.fail,1,"daemon differs from fresh oxlint");
    assert_eq!(transitions,["pass-to-fail"]);
}
