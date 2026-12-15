use super::*;

#[test]
fn building_uses_start_budget_and_progress_returns_to_guard() {
    let Some(dir) = fixture("eslint") else { return };
    let mut opts = options(dir.path());
    opts.script = dir.path().join("steps.mjs");
    opts.guard_ms = 200;
    opts.start_ms = 3000;
    fs::write(
        &opts.script,
        r#"
import {parentPort as port} from 'node:worker_threads';
const declaration={tool:'eslint',toolVersion:'10',providerVersion:6,configFiles:[]};
const env={closure:[],packages:[],program:[],env:{}};
const delta={held:[],walked:[['a','x']],lookups:[['dir','racy\nf a']]};
port.on('message', async ({type,id,files})=>{
 const send=m=>port.postMessage({...m,id});
 const done=answer=>send({type:'done',answer});
 if(type==='open')return done({type,declaration});
 if(type==='refresh')return done({type:'snapshot',declaration,env,delta});
 send({type:'building',what:'program'});
 await new Promise(resolve=>setTimeout(resolve,350));
 send({type:'progress'});
 if(files[0].text==='hang')return;
 done({type:'linted',env,delta:{held:[],walked:[['a',null]],lookups:[]},results:[]});
});"#,
    )
    .unwrap();
    let mut p = EslintProvider::new(opts);
    p.open(ObjectFormat::Sha1).unwrap();
    let r = p.lint(&[file("")]).unwrap();
    assert!(r.environment.walked.is_empty());
    assert_eq!(r.environment.lookups["dir"], "racy\nf a");
    assert_eq!(
        p.lint(&[file("hang")]).unwrap().results["a.js"],
        LintFileResult::Unknown {
            unknown: "timed out after 0.2 s".into(),
            timed_out: true
        }
    );
}

#[test]
fn stalled_socket_start_times_out_once_and_removes_rendezvous() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut opts = options(root);
    opts.start_ms = 300;
    opts.node = root.join("stall");
    let link = root.join("x".repeat(120));
    std::os::unix::fs::symlink(root, &link).unwrap();
    opts.env.insert("TMPDIR".into(), link.into());
    fs::write(&opts.node, "#!/bin/sh\necho $$ >> pid\nfor path do :; done\nprintf %s \"$path\" > socket\nexec sleep 30\n").unwrap();
    fs::set_permissions(&opts.node, fs::Permissions::from_mode(0o700)).unwrap();
    let mut p = EslintProvider::new(opts);
    assert_eq!(
        p.open(ObjectFormat::Sha1).unwrap_err().off,
        "timed out after 0.3 s"
    );
    let ids = pid(root);
    assert_eq!(ids.lines().count(), 1);
    gone(ids.trim());
    let socket = fs::read_to_string(root.join("socket")).unwrap();
    assert!(socket.len() < 100);
    assert!(!Path::new(&socket).parent().unwrap().exists());
}

#[test]
fn timeout_close_and_drop_kill_the_whole_worker_group() {
    let Some(dir) = fixture("eslint") else { return };
    let root = dir.path();
    let spawn = r#"
import {spawn} from 'node:child_process';
const child = spawn('sleep', ['30'], {stdio:'ignore'});
writeFileSync('child', String(child.pid));
"#;
    fs::write(
        root.join("eslint.config.mjs"),
        format!("{spawn}{}", rule("for (;;) {}")),
    )
    .unwrap();
    for finish in ["timeout", "close", "drop"] {
        let mut opts = options(root);
        opts.guard_ms = 300;
        let mut p = EslintProvider::new(opts);
        p.open(ObjectFormat::Sha1).unwrap();
        let leader = pid(root);
        let child = fs::read_to_string(root.join("child")).unwrap();
        match finish {
            "timeout" => assert!(matches!(
                p.lint(&[file("debugger;")]).unwrap().results["a.js"],
                LintFileResult::Unknown {
                    timed_out: true,
                    ..
                }
            )),
            "close" => p.close(),
            _ => drop(p),
        }
        gone(&leader);
        // The orphan's reaper may run after the leader has already been waited.
        std::thread::sleep(std::time::Duration::from_millis(100));
        gone(&child);
    }
}
