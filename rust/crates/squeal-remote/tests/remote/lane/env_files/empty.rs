//! Empty environment inputs need no blob read; discovered inputs still do.
use super::*;
use squeal_remote::summary::LaneState;
use squeal_worktree::WorktreeEnv;

fn fixture(
    here: &'static [&'static str],
    planning: Planning,
) -> (tempfile::TempDir, Arc<WorktreeEnv>, Arc<Lane>) {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let mut o = peer(
        &env,
        r#"
 if(m==='environment'){
   if(fs.existsSync('bad-environment'))return reply([{project:'unit'}]);
   let files=[];
   if(fs.existsSync('env-files'))files=JSON.parse(fs.readFileSync('env-files','utf8'));
   if(fs.existsSync('env-queue')){
     const queue=JSON.parse(fs.readFileSync('env-queue','utf8'));
     files=queue.shift();
     if(queue.length)fs.writeFileSync('env-queue',JSON.stringify(queue));else fs.unlinkSync('env-queue');
   }
   return reply([{project:'unit',runnerName:'vitest',runnerVersion:'1',adapterVersion:'1',files,resolvedConfig:'c'}]);
 }
 if(m==='blobs'){
   fs.appendFileSync('blob-asks',JSON.stringify(a[0])+'\n');
   if(fs.existsSync('reject-blobs'))return reject('blob read refused');
   if(fs.existsSync('bad-blobs'))return reply(null);
   if(fs.existsSync('bad-once')){fs.unlinkSync('bad-once');return reply(null)}
   return reply(Object.fromEntries(a[0].map(p=>[p,null])));
 }
 if(m==='run'&&fs.existsSync('no-proof'))return done({proof:null});
 "#,
    );
    o.eager = false;
    o.config.planning = planning;
    o.local = Arc::new(Local(here));
    (d, env, Lane::new(o))
}

fn asks(env: &WorktreeEnv) -> Value {
    let text = fs::read_to_string(env.home().join("blob-asks")).unwrap_or_default();
    Value::Array(
        text.lines()
            .map(|s| squeal_json::parse(s).unwrap())
            .collect(),
    )
}

fn clear(env: &WorktreeEnv) {
    fs::write(env.home().join("blob-asks"), "").unwrap();
}

fn ran(lane: &Arc<Lane>, env: &WorktreeEnv, id: &str) {
    let out = lane.run(&[file()], &request(env, id)).unwrap();
    assert_eq!(out["remote"], "box", "{out}");
    assert_eq!(out["completedFiles"], array![file()], "{out}");
    assert_eq!(out["executedCore"]["arch"], "arm64", "{out}");
    assert!(lane.report().proven_at.is_some());
}

#[test]
fn empty_environment_files_skip_blobs_on_connect_and_each_run() {
    for planning in [Planning::Local, Planning::Remote] {
        let (_d, env, lane) = fixture(&[], planning);
        assert_eq!(lane.first_connect().state, LaneState::Ready);
        ran(&lane, &env, "one");
        ran(&lane, &env, "two");
        assert_eq!(asks(&env), array![], "{planning:?}");
        lane.close().unwrap();
    }
}

#[test]
fn files_appearing_and_disappearing_between_runs_keep_cold_and_warm_reads() {
    let (_d, env, lane) = fixture(&[], Planning::Remote);
    fs::write(env.home().join("env-files"), r#"["config"]"#).unwrap();
    assert_eq!(lane.first_connect().state, LaneState::Ready);
    assert_eq!(asks(&env), array![array!["config"]]);
    clear(&env);
    ran(&lane, &env, "warm");
    assert_eq!(asks(&env), array![array!["config"]]);
    fs::write(env.home().join("env-files"), "[]").unwrap();
    clear(&env);
    ran(&lane, &env, "empty");
    assert_eq!(asks(&env), array![]);
    fs::write(env.home().join("env-files"), r#"["config"]"#).unwrap();
    ran(&lane, &env, "appeared");
    assert_eq!(asks(&env), array![array!["config"]]);
    lane.close().unwrap();
}

#[test]
fn local_planning_reads_local_only_files_before_refusing_the_difference() {
    let (_d, env, lane) = fixture(&["config"], Planning::Local);
    let report = lane.first_connect();
    assert_eq!(report.state, LaneState::Refused);
    assert!(
        report
            .reason
            .unwrap()
            .contains("config and setup files differ: config")
    );
    assert_eq!(asks(&env), array![array!["config"]]);
    lane.close().unwrap();
}

#[test]
fn newly_discovered_files_still_take_the_fallback_read() {
    let (_d, env, lane) = fixture(&[], Planning::Remote);
    assert_eq!(lane.first_connect().state, LaneState::Ready);
    clear(&env);
    fs::write(env.home().join("env-queue"), r#"[[],["config"]]"#).unwrap();
    ran(&lane, &env, "discovered");
    assert_eq!(asks(&env), array![array!["config"]]);
    lane.close().unwrap();
}

#[test]
fn malformed_speculation_still_falls_back_even_when_files_disappeared() {
    for files in [r#"["config"]"#, "[]"] {
        let (_d, env, lane) = fixture(&[], Planning::Remote);
        assert_eq!(lane.first_connect().state, LaneState::Ready);
        clear(&env);
        fs::write(
            env.home().join("env-queue"),
            format!(r#"[["config"],{files}]"#),
        )
        .unwrap();
        fs::write(env.home().join("bad-once"), "").unwrap();
        ran(&lane, &env, "fallback");
        let expected = squeal_json::parse(&format!(r#"[["config"],{files}]"#)).unwrap();
        assert_eq!(asks(&env), expected);
        lane.close().unwrap();
    }
}

#[test]
fn nonempty_blob_failures_and_invalid_environments_still_refuse() {
    for flag in ["reject-blobs", "bad-blobs", "bad-environment"] {
        let (_d, env, lane) = fixture(&[], Planning::Remote);
        fs::write(env.home().join("env-files"), r#"["config"]"#).unwrap();
        fs::write(env.home().join(flag), "").unwrap();
        assert_eq!(lane.first_connect().state, LaneState::Refused, "{flag}");
        assert_eq!(
            asks(&env),
            if flag == "bad-environment" {
                array![]
            } else {
                array![array!["config"]]
            },
            "{flag}"
        );
        lane.close().unwrap();
    }
}

#[test]
fn malformed_or_rejected_speculation_cannot_hide_behind_disappearing_files() {
    for flag in ["reject-blobs", "bad-blobs"] {
        let (_d, env, lane) = fixture(&[], Planning::Remote);
        assert_eq!(lane.first_connect().state, LaneState::Ready);
        clear(&env);
        fs::write(env.home().join("env-queue"), r#"[["config"],[]]"#).unwrap();
        fs::write(env.home().join(flag), "").unwrap();
        let out = lane.run(&[file()], &request(&env, "refused")).unwrap();
        assert_eq!(out["notRun"]["kind"], "remote-refused", "{out}");
        assert_eq!(
            asks(&env),
            if flag == "bad-blobs" {
                array![array!["config"], array![]]
            } else {
                array![array!["config"]]
            }
        );
        lane.close().unwrap();
    }
}

#[test]
fn empty_environment_inputs_do_not_skip_run_proof_validation() {
    let (_d, env, lane) = fixture(&[], Planning::Remote);
    assert_eq!(lane.first_connect().state, LaneState::Ready);
    fs::write(env.home().join("no-proof"), "").unwrap();
    let out = lane.run(&[file()], &request(&env, "unproven")).unwrap();
    assert_eq!(out["notRun"]["kind"], "remote-refused", "{out}");
    assert!(out["failure"].as_str().unwrap().contains("no proof"));
    assert!(lane.report().proven_at.is_none());
    lane.close().unwrap();
}
