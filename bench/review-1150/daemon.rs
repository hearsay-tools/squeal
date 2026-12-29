//! Independent real-daemon probe B. Snapshot polls create no named demand.
use super::*;

fn stable(r: &Repo, args: &[&str], code: i32) {
    let cli=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/claude-code/dist/cli/squeal.mjs");
    let out=r.cmd("node").arg(cli).args(args).output().unwrap();
    assert_eq!(out.status.code(),Some(code),"stable {args:?}: {out:?}");
}
fn settled(r: &Repo, fail: bool, old: bool) {
    let end=Instant::now()+Duration::from_secs(30);
    loop {
        let mut cmd=if old { let mut c=r.cmd("node"); c.arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/claude-code/dist/cli/squeal.mjs")); c } else {r.cmd(env!("CARGO_BIN_EXE_squeal"))};
        let out=cmd.args(["status","--json"]).output().unwrap();
        let s=parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
        let n=s["testFileCounts"]["current"].as_i64().unwrap_or(0);
        let f=s["knownFailures"].as_array().map_or(0,|v|v.len());
        if n==1 && s["revision"]==s["refinedRevision"] && (f>0)==fail { return; }
        assert!(Instant::now()<end,"automatic validation did not settle fail={fail}: {s:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}
#[test]
fn review_b_displaced_import_returns_50_rounds() {
    let r=Repo::new();
    fs::write(r.root.join("squeal.config.json"),r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"complexity":{"enabled":false}}"#).unwrap();
    fs::write(r.root.join("leaf.mjs"),"export const value=1;\n").unwrap();
    fs::write(r.root.join("other.mjs"),"export const value=1;\n").unwrap();
    let bridge="export {value} from './leaf.mjs';\n";
    fs::write(r.root.join("bridge.mjs"),bridge).unwrap();
    fs::write(r.root.join("x.test.mjs"),"import test from 'node:test';import {value} from './bridge.mjs';test('indirect',()=>{if(value!==1)throw Error('indirect failure')});\n").unwrap();
    // Stable is a real daemon on this store before Rust. stop waits for its exit.
    stable(&r,&["start"],0); stable(&r,&["run","--all","--force","--wait"],0); rounds(&r,"stable-before",true); stable(&r,&["stop"],0);
    let mut child=r.start();
    r.run(&["run","--all","--force","--wait"],0);
    rounds(&r,"rust",false);
    let scratch=r.layout().unwrap(); let end=Instant::now()+Duration::from_secs(10);
    let owner=socket::ping(&scratch,end).unwrap();
    let stats=socket::call(&scratch,&owner,&Request::Stats,end).unwrap().unwrap();
    eprintln!("RAW B native_stats={}",squeal_json::to_string(&stats));
    r.stop(); assert!(child.wait().unwrap().success());
    stable(&r,&["start"],0); stable(&r,&["run","--all","--force","--wait"],0);
    rounds(&r,"stable-after",true);
    fs::write(r.root.join("leaf.mjs"),"export const value=0; // stable afterwards\n").unwrap();
    stable(&r,&["status","--wait","30000","x.test.mjs"],1);
    stable(&r,&["run","--all","--force","--wait"],1); stable(&r,&["stop"],0);
    eprintln!("FINAL B rust_rounds=50 stable_before_rounds=50 stable_after_rounds=50 stable_before=pass stable_after=pass_and_fail rollback=readable");
}

fn rounds(r: &Repo, phase: &str, old: bool) {
    let bridge="export {value} from './leaf.mjs';\n";
    for round in 0..50 {
        let previous_key:String=r.store().query_row("SELECT key FROM test_file_keys WHERE path='x.test.mjs' LIMIT 1",[],|row|row.get(0)).unwrap();
        fs::write(r.root.join("bridge.mjs"),format!("export {{value}} from './other.mjs'; // round {round}\n")).unwrap();
        // Force a hook to capture the edit, but never demand the target test.
        r.run(&["status","--json"],0); std::thread::sleep(Duration::from_millis(100));
        let end=Instant::now()+Duration::from_secs(30);
        loop {
            let now:Option<String>=r.store().query_row("SELECT key FROM test_file_keys WHERE path='x.test.mjs' LIMIT 1",[],|row|row.get(0)).unwrap();
            if now.as_ref().is_some_and(|k|k!=&previous_key){break;}
            assert!(Instant::now()<end,"bridge displacement not observed"); std::thread::sleep(Duration::from_millis(20));
        }
        fs::write(r.root.join("bridge.mjs"),bridge).unwrap();
        let end=Instant::now()+Duration::from_secs(30);
        loop {
            let now:Option<String>=r.store().query_row("SELECT key FROM test_file_keys WHERE path='x.test.mjs' LIMIT 1",[],|row|row.get(0)).unwrap();
            if now.as_ref()==Some(&previous_key){break;}
            assert!(Instant::now()<end,"undo did not restore key"); std::thread::sleep(Duration::from_millis(20));
        }
        let before:i64=r.store().query_row("SELECT count(*) FROM runs",[],|row|row.get(0)).unwrap();
        fs::write(r.root.join("leaf.mjs"),format!("export const value=0; // {phase} failure {round}\n")).unwrap();
        settled(r,true,old);
        let after:i64=r.store().query_row("SELECT count(*) FROM runs",[],|row|row.get(0)).unwrap();
        assert!(after>before,"dependency edit did not run test");
        let fresh=r.cmd("node").args(["--test","x.test.mjs"]).output().unwrap(); assert_eq!(fresh.status.code(),Some(1),"{fresh:?}");
        if old {stable(r,&["run","--all","--force","--wait"],1);} else {r.run(&["run","--all","--force","--wait"],1);}
        fs::write(r.root.join("leaf.mjs"),"export const value=1;\n").unwrap(); settled(r,false,old);
        let fresh=r.cmd("node").args(["--test","x.test.mjs"]).output().unwrap(); assert!(fresh.status.success(),"{fresh:?}");
        eprintln!("RAW B phase={phase} round={round} displaced_key={previous_key} runs_before={before} runs_after={after} auto_fail=1 fresh_full_fail=1 recovery_pass=1");
    }
}
