//! A deterministic wire peer for races and failure replies the bundled
//! runner-host won't emit on demand. All state belongs to this scratch HOME.
use super::{real::*, *};
use squeal_json::{Value, array, object};
use squeal_remote::{connect::*, lane::*, provider::*, summary::LaneState};
use squeal_wire::{HostRunner, Method};
use squeal_worktree::WorktreeEnv;
use std::{fs, sync::Mutex};
fn peer(env: &Arc<WorktreeEnv>, body: &str) -> LaneOptions {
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
 if(m==='close'){reply(null);process.exit(0)}
 BODY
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
    l.deadlines.call_ms = 3000;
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
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let mut o = peer(
        &env,
        r#"
 if(m==='run'){
 const only=a[0][1];const record=require('node:zlib').deflateRawSync(JSON.stringify({v:1,sources:[],unread:[]})).toString('base64');
 return done({proof:{...a[1].expected,generated:'blob'},observed:[{testFile:only,paths:['generated']}],unsynced:['generated'],coverage:a[0].map(testFile=>({testFile,record}))});
 }
 "#,
    );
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
    assert_eq!(
        *covered.lock().unwrap(),
        [("r".into(), "a.test.mjs".into())]
    );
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
fn concurrent_runs_keep_their_own_compared_core_and_admission() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let lane = Lane::new(peer(
        &env,
        r#"
 if(m==='coreEnvironment')return reply({...core,arch:`machine-${++n}`});
 if(m==='run'){
   if(a[1].runId==='first') {global.first=()=>done(); fs.writeFileSync('running','');return}
   done();global.first();return;
 }
 "#,
    ));
    let first = lane.clone();
    let req = request(&env, "first");
    let handle = std::thread::spawn(move || first.run(&[file()], &req).unwrap());
    let until = std::time::Instant::now() + Duration::from_secs(8);
    while !env.home().join("running").exists() {
        assert!(std::time::Instant::now() < until);
        std::thread::sleep(Duration::from_millis(10));
    }
    let second = lane.run(&[file()], &request(&env, "second")).unwrap();
    let first = handle.join().unwrap();
    lane.close().unwrap();
    assert_eq!(first["executedCore"]["arch"], "machine-2");
    assert_eq!(second["executedCore"]["arch"], "machine-3");
}
#[test]
fn stop_while_taking_back_permits_keeps_the_proven_sibling_without_a_refusal() {
    struct Stops;
    impl Permits for Stops {
        fn away(&self) {}
        fn back(&self, r: &RunRequest) -> Option<usize> {
            r.stop.store(true, SeqCst);
            Some(1)
        }
    }
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    fs::write(env.root().join(".gitignore"), "private\n").unwrap();
    fs::write(env.root().join("private"), "local").unwrap();
    let lane = Lane::new(peer(
        &env,
        r#"
 if(m==='run')return done({proof:{...a[1].expected,private:null},observed:[{testFile:a[0][1],paths:['private']}]});
 "#,
    ));
    let mut r = request(&env, "r");
    r.permits = Some(Arc::new(Stops));
    let out = lane
        .run(&[file(), object! {"project"=>"unit","path"=>"other"}], &r)
        .unwrap();
    assert_eq!(out["completedFiles"], array![file()]);
    assert!(out.get("notRun").is_none());
    assert!(r.cancelled());
    lane.close().unwrap();
}
