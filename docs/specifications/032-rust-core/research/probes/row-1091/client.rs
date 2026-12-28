//! Independent client-path probe. Installed under daemon/remote_walk on both revisions.
use super::*;

fn setup(case: usize, round: usize, repair: bool) -> (Repo, Gate, std::ffi::OsString) {
    let repo=Repo::new(); seed(&repo.root,&repo.runtime);
    let marker=repo.runtime.join("executions");
    fs::write(repo.root.join("x.test.mjs"),format!("import test from 'node:test'; import fs from 'node:fs'; test('one',()=>fs.appendFileSync({:?},'run\\n'));",marker.to_str().unwrap())).unwrap();
    fs::write(repo.root.join("squeal.config.json"),r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"},"stop":{"waitMs":0}}"#).unwrap();
    assert!(repo.command("git").args(["add","x.test.mjs"]).status().unwrap().success());
    commit(&repo);
    let config=repo.runtime.join(".config/squeal"); fs::create_dir_all(&config).unwrap();
    let pool=|target:&str| object!{"target"=>target,"maxLeases"=>2,"runners"=>array!["node-test"],"lanes"=>"all","planning"=>"remote","whenLost"=>"not-run","diskCheck"=>object!{"enabled"=>false}};
    let address=if repair {["node@123-worker.example.org","user@10.1.2.3","node@1box"][(round/5)%3]} else {"node@123-worker.example.org"};
    let settings=object!{"pools"=>object!{"box"=>pool(if case==4 {address} else {"bad"}),"second"=>pool("good")},"repositories"=>object!{repo.root.to_str().unwrap()=>object!{"start"=>"on-demand","whenFull"=>if case==2 || case==4 {"wait"} else {"not-run"},"stack"=>if case==3 {array!["box","second"]} else {array!["box"]}}}};
    fs::write(config.join("pools.json"),to_string(&settings)).unwrap();
    let failure=format!("{address}: Permission denied (publickey).{}",if repair {" tool node@22.19.0"} else {""});
    fs::write(repo.runtime.join("failure"),failure).unwrap();
    if matches!(case,0|2|3|4) {fs::write(repo.runtime.join("offline"),"").unwrap();}
    let ssh=repo.runtime.join("ssh");
    fs::write(&ssh,r#"#!/bin/sh
set -eu
target=bad
for arg; do if [ "$arg" = good ]; then target=good; fi; done
for cmd; do :; done
printf '%s\n' "$target" >> "$HOME/asks"
while [ ! -f "$HOME/go" ] && [ -d "$HOME" ]; do /bin/sleep 0.02; done
if [ "$target" = bad ] && [ -f "$HOME/offline" ]; then
  cat "$HOME/failure" >&2
  echo >&2
  exit 255
fi
HOME="$HOME/there"
export HOME
mkdir -p "$HOME"
cd "$HOME"
exec sh -c "$cmd"
"#).unwrap();
    fs::set_permissions(&ssh,fs::Permissions::from_mode(0o700)).unwrap();
    let path=squeal_worktree::path_first(&ssh,std::env::var_os("PATH").as_deref()).unwrap();
    let out=repo.cli().env("PATH",&path).arg("start").output().unwrap(); assert!(out.status.success(),"{out:?}");
    let gate=Gate(repo.runtime.clone()); (repo,gate,path)
}
fn executions(repo:&Repo)->usize {fs::read_to_string(repo.runtime.join("executions")).unwrap_or_default().lines().count()}

#[test]
fn independent_client_rounds() {
    let base=std::env::var("REVIEW_VERSION").unwrap()=="base";
    let pilot=std::env::var("REVIEW_PHASE").unwrap()=="pilot";
    let repair=std::env::var("REVIEW_PHASE").unwrap()=="repaired";
    let count=if pilot {2} else {25};
    let mut faults=0;
    for round in 0..count {
        let case=if pilot {if round==0 {0} else {4}} else {round%5};
        let (repo,gate,path)=setup(case,round,repair);
        let linked=sibling(&repo,&path);
        let opener=if case==1 {let p=repo.runtime.clone();Some(std::thread::spawn(move || {std::thread::sleep(Duration::from_secs(5));fs::write(p.join("go"),"").unwrap();}))} else {gate.open();None};
        let run=bounded(&repo,&["run","--all","--wait","15000"],Duration::from_secs(22));
        if let Some(t)=opener {t.join().unwrap();}
        let text=format!("{}{}",run.stdout,run.stderr);
        let status=bounded(&repo,&["status"],Duration::from_secs(5));
        let hook=repo.hook("codex","session-start","SessionStart");
        let responsive=owner_status(&repo,&linked,Duration::from_secs(5)).is_ok();
        let initially=executions(&repo);
        let mut recovered=None;
        if case==2 {
            fs::remove_file(repo.runtime.join("offline")).unwrap();
            std::thread::sleep(Duration::from_secs(62));
            let again=bounded(&repo,&["run","--all","--wait","15000"],Duration::from_secs(22));
            recovered=Some(again.code==Some(0) && executions(&repo)==1);
        }
        let cause=text.contains("Permission denied");
        let leaks=|s:&str| ["node@123-worker.example.org","user@10.1.2.3","node@1box"].iter().any(|a|s.contains(a));
        let leaked_run=leaks(&text);
        let leaked_status=leaks(&status.stdout);
        let leaked_hook=leaks(&hook);
        let keeps_version=!repair || matches!(case,1|3) || text.contains("node@22.19.0") && status.stdout.contains("node@22.19.0");
        let logs=fs::read_dir(repo.root.join(".git/squeal/logs")).into_iter().flatten().flatten().map(|f|fs::read_to_string(f.path()).unwrap_or_default()).collect::<String>();
        let new_log=logs.lines().filter(|l|l.contains("remote pool box unreachable (")).collect::<Vec<_>>().join("\n");
        let leaked_log=leaks(&new_log);
        let log_ok=!repair || matches!(case,1|3) || !new_log.is_empty() && !leaked_log && new_log.contains("node@22.19.0");
        let expected=if case==1 || case==3 {Some(0)} else {Some(3)};
        let fault=run.code!=expected || !responsive || initially!=usize::from(case==1 || case==3) || recovered==Some(false) || !keeps_version || !log_ok || leaked_run || leaked_status || leaked_hook || leaked_log || (!matches!(case,1|3) && !cause);
        faults+=usize::from(fault);
        let asks=fs::read_to_string(repo.runtime.join("asks")).unwrap_or_default();
        eprintln!("REVIEW_B round={round} case={case} code={:?} ms={} executions={initially} cause={cause} leaked_run={leaked_run} leaked_status={leaked_status} leaked_hook={leaked_hook} keeps_version={keeps_version} leaked_log={leaked_log} log_ok={log_ok} sibling={responsive} recovered={recovered:?} asks={} asks_bad={} asks_good={} fault={fault} text={text:?} status={:?}",run.code,run.took.as_millis(),asks.lines().count(),asks.lines().filter(|s|*s=="bad").count(),asks.lines().filter(|s|*s=="good").count(),status.stdout);
    }
    eprintln!("REVIEW_B_SUMMARY version={} rounds={count} faults={faults}",if base {"base"} else {"head"});
    // Collect every round, including failures, before giving the verdict.
    assert!(base || faults==0,"{faults} independent client faults");
}
