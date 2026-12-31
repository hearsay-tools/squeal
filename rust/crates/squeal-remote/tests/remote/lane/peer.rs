//! A deterministic wire peer for races and failure replies the bundled
//! runner-host won't emit on demand. All state belongs to this scratch HOME.
use super::{real::*, *};
use squeal_json::{Value, array, object};
use squeal_remote::{connect::*, lane::*, provider::*, summary::LaneState};
use squeal_wire::{HostRunner, Method};
use squeal_worktree::WorktreeEnv;
use std::{fs, sync::Mutex};
pub(super) fn peer(env: &Arc<WorktreeEnv>, body: &str) -> LaneOptions {
    peer_logged(env, body, Arc::new(|_| {}))
}
pub(super) fn peer_logged(env: &Arc<WorktreeEnv>, body: &str, log: Logger) -> LaneOptions {
    let source = r#"
const marker='\x01squeal-runner-host ';
const emit=v=>process.stdout.write(marker+JSON.stringify(v)+'\n');
const fs=require('node:fs');
const file={project:'unit',path:'a.test.mjs'};
const core={nodeVersion:process.version,platform:'linux',arch:'arm64',installedDependencies:'none',env:{}};
let n=0,token,edits=[];
require('readline').createInterface({input:process.stdin}).on('line',line=>{
 const {id,m,a}=JSON.parse(line.slice(marker.length));
 const reply=r=>emit({id,r});const reject=message=>emit({id,e:{message}});
 const done=(extra={})=>reply({end:'completed',durationMs:17,completedFiles:a[0],fileErrors:[],results:[],failure:null,proof:a[1].expected,...extra});
 if(m==='tree')return reply({missing:[]});
 if(m==='write'||m==='affected')return reply([]);
 if(m==='install')return reply({ran:false,command:null});
 if(m==='start')return reply({protocol:1,version:a[0].version,host:{pid:1,nodeVersion:process.version,platform:'linux',arch:'arm64'},adapter:{name:a[0].runner,adapterVersion:'1',focuses:false,members:[]},values:{omittedTestFiles:0,widths:null}});
 BODY
 if(m==='close'){fs.appendFileSync('closed','x');reply(null);process.exit(0)}
 if(m==='admit'){token=a[0].token;return reply({grant:a[0].want})}
 if(m==='coreEnvironment')return reply(core);
 if(m==='environment')return reply([]);
 if(m==='blobs')return reply({});
 if(m==='closure')return reply({paths:[a[0].path]});
 if(m==='invalidate')return reply({recreatedProjects:[]});
 if(m==='testFiles')return reply([file]);
 if(m==='run')return done();
 reject('unexpected '+m);
});"#;
    fs::write(env.home().join("peer.cjs"), source.replace("BODY", body)).unwrap();
    crate::script(
        &env.temp().join("ssh"),
        r#"cd "$HOME" || exit 1
for cmd; do :; done
case "$cmd" in
 *' runner-host '*) exec node peer.cjs;;
 *) echo '{"node":"vFake","bundle":"present"}';;
esac"#,
    );
    let mut o = lane_options(env);
    let mut l = Launch::new(
        env.clone(),
        SshTarget {
            destination: "box".into(),
            ssh: Some(env.temp().join("ssh")),
            ..Default::default()
        },
        RemotePlaces {
            node: "node".into(),
            cache: ".cache".into(),
            tree: None,
        },
        cli(),
        HostRunner::Vitest,
    );
    l.log = log;
    l.deadlines.call_ms = 3000;
    l.deadlines.run_margin_ms = 50;
    l.deadlines.start_ms = 3000;
    l.deadlines.close_ms = 500;
    o.connect = Arc::new(move |_| {
        Ok(start_remote_host(RemoteHostOptions::new(
            l.clone(),
            object! {},
            policy(),
        ))?)
    });
    o
}
#[test]
fn a_rejected_delete_is_retained_and_wins_over_the_next_change() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let lane = Lane::new(peer(
        &env,
        r#"
 if(m==='invalidate'){if(!n++)return reject('try again'); edits=a[0];return reply({recreatedProjects:['unit']})}
 if(m==='testFiles')return reply(edits);
 "#,
    ));
    assert_eq!(lane.first_connect().state, LaneState::Ready);
    let edit = |kind: &str| object! {"path"=>"a.test.mjs","kind"=>kind};
    assert!(matches!(
        lane.invalidate(&[edit("delete")]),
        Err(Error::Rejected(_))
    ));
    assert_eq!(
        lane.invalidate(&[edit("change")]).unwrap()["relist"],
        Value::Bool(true)
    );
    assert_eq!(
        lane.plan(Method::TestFiles, vec![]).unwrap(),
        array![edit("delete")]
    );
    lane.close().unwrap();
}
#[test]
fn retry_a_lost_admission_once_and_prove_against_the_run_selection() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let mut o = peer(
        &env,
        r#"
 if(m==='admit'&&!fs.existsSync('offline')){fs.writeFileSync('offline','');return reject('capacity host lost')}
 if(m==='run'){
   if(a[1].admitToken!==token || !('selected' in a[1].expected)) return reject('wrong token/inputs');
   if(!n++)return reply({unadmitted:true});
 }
 "#,
    );
    let reads = Arc::new(AtomicUsize::new(0));
    let n = reads.clone();
    o.hooks.declared_inputs = Arc::new(move |_, _| {
        n.fetch_add(1, SeqCst);
        Some(vec!["selected".into()])
    });
    let lane = Lane::new(o);
    let out = lane.run(&[file()], &request(&env, "r")).unwrap();
    assert_eq!(out["remote"], "box", "{out}");
    assert_eq!(reads.load(SeqCst), 1);
    assert_eq!(lane.remote_grant(), Some(1));
    lane.close().unwrap();
}
#[test]
fn coverage_from_the_proven_sibling_survives_remote_only_refusal() {
    remote_only_refusal(false);
}
#[test]
fn unavailable_git_classifier_preserves_proven_sibling_and_refuses_remote_only() {
    remote_only_refusal(true);
}
fn remote_only_refusal(hide_git: bool) {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let mut o = peer(
        &env,
        r#"
 if(m==='run'){
 if(fs.existsSync('hide-git'))fs.renameSync('../here/.git','../here/hidden');
 const only=a[0][1];const record=require('node:zlib').deflateRawSync(JSON.stringify({v:1,sources:[],unread:[]})).toString('base64');
 return done({proof:{...a[1].expected,generated:'blob'},observed:[{testFile:only,paths:['generated']}],unsynced:['generated'],coverage:a[0].map(testFile=>({testFile,record}))});
 }
 "#,
    );
    if hide_git {
        fs::write(env.home().join("hide-git"), "").unwrap();
    }
    let covered = Arc::new(Mutex::new(Vec::new()));
    let c = covered.clone();
    o.hooks.coverage =
        Arc::new(move |id, f, _| c.lock().unwrap().push((id.to_string(), f.path.to_string())));
    let lane = Lane::new(o);
    let out = lane
        .run(
            &[file(), object! {"project"=>"unit","path"=>"b"}],
            &request(&env, "r"),
        )
        .unwrap();
    assert_eq!(out["completedFiles"], array![file()]);
    assert_eq!(out["notRun"]["kind"], "remote-refused");
    assert_eq!(out["notRun"]["proofRefused"].as_bool(), Some(true));
    assert_eq!(
        *covered.lock().unwrap(),
        [("r".into(), "a.test.mjs".into())]
    );
    lane.close().unwrap();
}
#[test]
fn a_local_fallback_does_not_make_a_siblings_completed_proof_refusal_retryable() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    fs::write(env.root().join(".gitignore"), "private\n").unwrap();
    fs::write(env.root().join("private"), "here").unwrap();
    let lane = Lane::new(peer(
        &env,
        r#"
 if(m==='run')return done({proof:{...a[1].expected,private:null,generated:'blob'},
   observed:[{testFile:a[0][0],paths:['private']},{testFile:a[0][1],paths:['generated']}],
   unsynced:['generated']});
 "#,
    ));
    let out = lane
        .run(
            &[file(), object! {"project"=>"unit","path"=>"b"}],
            &request(&env, "mixed"),
        )
        .unwrap();
    assert_eq!(out["completedFiles"], array![file()], "{out}");
    assert_eq!(out["notRun"]["kind"], "remote-refused");
    assert_eq!(out["notRun"]["proofRefused"].as_bool(), Some(true), "{out}");
    lane.close().unwrap();
}
#[test]
fn mid_run_edit_stays_with_the_scheduler_and_does_not_consume_a_retry() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let mut o = peer(
        &env,
        r#"
 if(m==='run'){if(n++)return reject('second attempt');fs.writeFileSync('../here/a.test.mjs','new');return done()}
 "#,
    );
    let lines = Arc::new(Mutex::new(Vec::new()));
    let l = lines.clone();
    o.log = Arc::new(move |line| l.lock().unwrap().push(line.to_owned()));
    let lane = Lane::new(o);
    let out = lane.run(&[file()], &request(&env, "r")).unwrap();
    assert_eq!(out["completedFiles"], array![file()]);
    assert!(
        lines
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.contains("changed here during the run"))
    );
    lane.close().unwrap();
}
#[test]
fn repairs_a_config_once_but_refuses_a_rewritten_one() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let mut o = peer(
        &env,
        r#"
 if(m==='environment')return reply([{project:'unit',runnerName:'vitest',runnerVersion:'1',adapterVersion:'1',files:['config'],resolvedConfig:'hash'}]);
 if(m==='blobs')return reply({config: n===1&&!fs.existsSync('again') ? null:'stale'});
 if(m==='invalidate'){n++;return reply({recreatedProjects:[]})}
 "#,
    );
    let lines = Arc::new(Mutex::new(Vec::new()));
    let l = lines.clone();
    o.log = Arc::new(move |line| l.lock().unwrap().push(line.to_owned()));
    let lane = Lane::new(o);
    let report = lane.first_connect();
    assert_eq!(report.state, LaneState::Ready, "{report:?}");
    fs::write(env.home().join("again"), "").unwrap();
    let out = lane.run(&[file()], &request(&env, "r")).unwrap();
    assert!(
        out["failure"]
            .as_str()
            .unwrap()
            .contains("after one resend")
    );
    assert_eq!(
        lines
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.contains("config and setup files differ at config; sending again"))
            .count(),
        2
    );
    lane.close().unwrap();
}

#[test]
fn late_cancellation_strips_git_failure_and_remembers_local_placement() {
    use squeal_remote::settings::RemoteTier::Background;
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let mut o = peer(
        &env,
        r#"
 if(m==='run'){
   const record=require('node:zlib').deflateRawSync(JSON.stringify({v:1,sources:[],unread:[]})).toString('base64');
   return done({fileErrors:[{testFile:a[0][1],errors:[{message:'fatal: not a git repository'}]}],coverage:a[0].map(testFile=>({testFile,record}))});
 }
 "#,
    );
    struct NoFallback;
    impl Permits for NoFallback {
        fn away(&self) {}
        fn back(&self, _: &RunRequest) -> Option<Option<usize>> {
            panic!("a cancelled run must not take back local permits");
        }
    }
    let mut run = request(&env, "r");
    run.permits = Some(Arc::new(NoFallback));
    let cancel = run.cancel.clone();
    o.log = Arc::new(move |line| {
        if line.contains("run proven over") {
            cancel.store(true, SeqCst)
        }
    });
    let covered = Arc::new(Mutex::new(Vec::new()));
    let c = covered.clone();
    o.hooks.coverage = Arc::new(move |_, f, _| c.lock().unwrap().push(f.path.to_string()));
    let reads = Arc::new(AtomicUsize::new(0));
    let (policy, count) = (o.policy.clone(), reads.clone());
    o.policy = Arc::new(move || {
        count.fetch_add(1, SeqCst);
        policy()
    });
    let lane = Lane::new(o);
    let b = object! {"project"=>"unit","path"=>"b"};
    let out = lane.run(&[file(), b.clone()], &run).unwrap();
    assert!(run.cancelled());
    assert_eq!(out["completedFiles"], array![file()], "{out}");
    assert_eq!(out["fileErrors"], array![]);
    assert!(out.get("notRun").is_none());
    assert_eq!(*covered.lock().unwrap(), ["a.test.mjs"]);
    reads.store(0, SeqCst);
    let policy = Default::default();
    assert!(lane.runs_remotely(Background, &file(), &policy));
    assert!(!lane.runs_remotely(Background, &b, &policy));
    assert_eq!(reads.load(SeqCst), 1);
    lane.close().unwrap();
}
