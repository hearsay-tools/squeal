use super::*;
use rustix::process::{Pid, Signal, kill_process, test_kill_process};
use squeal_wire::{BUNDLE_VERSION, Cancel, Event, Method};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

// A wire peer independent of the bundled host. Exercise numeric spellings,
// diagnostics, split lines, events, cancellation and concurrent requests.
fn peer(r: &mut Rig, body: &str) -> RemoteHostOptions {
    let source = r#"
const marker = '\x01squeal-runner-host ';
const write = v => process.stdout.write('prefix'+marker+JSON.stringify(v)+'\n');
let pending;
require('readline').createInterface({input:process.stdin}).on('line',line=>{
  const {id,m,a}=JSON.parse(line.slice(marker.length));
  const reply=r=>write({id,r});
  if (m==='tree') return reply({missing:[]});
  if (m==='install') return reply({ran:false,command:null});
  if (m==='start') {
    if (a[0].policy.coverage || a[0].options.coverage) process.exit(1);
    process.stderr.write(marker+'not a frame\n');
    const r={protocol:1,version:'VERSION',host:{pid:1,nodeVersion:'node',platform:'linux',arch:'arm64'},
      adapter:{name:'node-test',adapterVersion:'1',focuses:false,members:[]},values:{omittedTestFiles:0,widths:null}};
    return process.stdout.write(marker+JSON.stringify({id,r}).replace('"protocol":1','"protocol":1.0')+'\n');
  }
  if (m==='close'){reply(null);process.exit(0)}
  BODY
});"#;
    fs::write(
        r.env.home().join("fake.cjs"),
        source
            .replace("VERSION", BUNDLE_VERSION)
            .replace("BODY", body),
    )
    .unwrap();
    r.script(
        r#"case "$cmd" in
    *' runner-host '*) exec node fake.cjs;;
    *) echo '{"node":"vFake","bundle":"present"}';;
esac"#,
    );
    let mut o = r.options();
    o.options = object! {"childEnv"=>object!{},"coverage"=>object!{}};
    o.launch.deadlines.call_ms = 3000;
    o.launch.deadlines.close_ms = 500;
    o.launch.deadlines.start_ms = 3000;
    o
}

#[test]
fn cancel_requires_a_boolean_receipt() {
    let mut r = Rig::new();
    let o = peer(&mut r, "if(m==='cancel')reply(a[0]===1 ? false : null);");
    let h = start_remote_host(o).unwrap();
    assert!(!h.cancel_id(1, Cancel::Signal, None).unwrap());
    assert!(matches!(
        h.cancel_id(2, Cancel::Stop, None),
        Err(Error::Other(_))
    ));
    h.close().unwrap();
}

#[test]
fn stop_submits_both_controllers_before_waiting_and_checks_both_replies() {
    let mut r = Rig::new();
    let mut o = peer(
        &mut r,
        r#"
    if (m !== 'cancel') process.exit(1);
    const [run, mode, reason] = a;
    if (mode === 'stop' && a.length === 2) {
      pending = {run, reply}; // No receipt until signal arrives.
      return;
    }
    if (mode !== 'signal' || a.length !== 3 || reason !== 'stop' || run !== pending.run) process.exit(1);
    const [stop, signal] = [[true,true],[false,true],[true,false],[false,null],[null,true]][run-1];
    reply(signal);
    pending.reply(stop);
    pending = undefined;
    "#,
    );
    o.launch.deadlines.cancel_ms = 1000;
    let h = start_remote_host(o).unwrap();
    assert!(h.cancel_stop_id(1).unwrap());
    assert!(!h.cancel_stop_id(2).unwrap());
    assert!(!h.cancel_stop_id(3).unwrap());
    assert!(matches!(h.cancel_stop_id(4), Err(Error::Other(_))));
    assert!(matches!(h.cancel_stop_id(5), Err(Error::Other(_))));
    h.close().unwrap();
}

#[test]
fn lossless_events_admission_cancel_and_logs() {
    let mut r = Rig::new();
    let mut o = peer(
        &mut r,
        r#"
    if(m==='admit') {
      if (a[0].kind!=='checkpoint'||a[0].token!=='\ud801') process.exit(1);
      process.stdout.write(marker+'{"id":'+id+'.0,"r":{"grant":1e0,"refusal":"\\ud800"}}\n');
    }
    if(m==='run') {
      pending=id;
      write({ev:'note',text:'\ud800'});
      write({ev:'beforeForce',run:id,env:{}});
    }
    if(m==='forced')write({ev:'values',values:{omittedTestFiles:5,widths:null}});
    if(m==='testFiles')reply([]);
    if(m==='cancel') {
      if(a[0]!==pending || a[1]!=='stop' || a[2]!=='why')process.exit(1);
      reply(true);
      write({id:pending,r:{end:'stopped',proof:{'\ud800':null},coverage:[],logs:[{name:'../bad',data:'AA=='},{name:'nested/log',data:'AP8='}]}});
    }
    if(m==='environment') write({id,e:{message:'not ready'}});
    "#,
    );
    let events = Arc::new(Mutex::new(Vec::new()));
    let got = events.clone();
    o.event = Arc::new(move |ev| got.lock().unwrap().push(ev.clone()));
    let h = start_remote_host(o).unwrap();
    let answer = h
        .admit(&AdmitAsk {
            want: 2.,
            least: 1.,
            kind: Some(PoolTierKind::Checkpoint),
            token: Some(JsString::from_utf16(vec![0xd801])),
        })
        .unwrap();
    assert_eq!(answer.grant, 1.);
    assert_eq!(answer.refusal, Some(JsString::from_utf16(vec![0xd800])));
    assert!(matches!(
        h.call(Method::Environment, vec![]),
        Err(Error::Rejected(_))
    ));
    let logs = r.env.temp().join("logs");
    let run = h
        .run(array![], object! {"timeoutMs"=>10000}, &logs)
        .unwrap();
    let start = Instant::now();
    while h.values().omitted_test_files != 5 {
        assert!(start.elapsed() < Duration::from_secs(3));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        matches!(&events.lock().unwrap()[0],Event::Note{text,..} if text==&JsString::from_utf16(vec![0xd800]))
    );
    assert_eq!(h.call(Method::TestFiles, vec![]).unwrap(), array![]);
    assert!(h.cancel(&run, Cancel::Stop, Some("why".into())).unwrap());
    let report = run.wait().unwrap();
    assert_eq!(
        report.to_string(),
        r#"{"end":"stopped","proof":{"\ud800":null},"coverage":[]}"#
    );
    assert_eq!(fs::read(logs.join("nested/log")).unwrap(), [0, 255]);
    assert!(!r.env.temp().join("bad").exists());
    h.close().unwrap();
}

#[test]
fn heartbeats_do_not_renew_idle_progress_or_total_deadlines() {
    for timeout in [Value::Null, Value::from(180)] {
        let mut r = Rig::new();
        let mut o = peer(
            &mut r,
            "if(m==='run')setInterval(()=>write({ev:'alive',run:id}),10);",
        );
        o.launch.deadlines.run_margin_ms = 0;
        o.launch.deadlines.run_idle_ms = 180;
        let h = start_remote_host(o).unwrap();
        let report = h
            .run(array![], object! {"timeoutMs"=>timeout}, r.env.temp())
            .unwrap()
            .wait()
            .unwrap();
        assert_eq!(report["end"], Value::from("timed-out"));
        let next = h
            .run(array![], object! {"timeoutMs"=>180}, r.env.temp())
            .unwrap()
            .wait()
            .unwrap();
        assert_eq!(next["end"], report["end"]);
        assert_eq!(next["failure"], report["failure"]);
        assert!(matches!(
            h.lost(),
            Some(Error::Lost {
                timed_out: true,
                ..
            })
        ));
    }
}

#[test]
fn hung_channel_reaps_leader_not_shared_master_with_inherited_pipes() {
    let mut r = Rig::new();
    let mut o = peer(&mut r, "");
    r.script(
        r#"case "$cmd" in
      *' runner-host '*) trap '' TERM; echo $$ > leader; sleep 20 & echo $! > holder; wait;;
      *) echo '{"node":"vFake","bundle":"present"}';;
    esac"#,
    );
    o.launch.deadlines.call_ms = 300;
    let start = Instant::now();
    assert!(matches!(
        start_remote_host(o),
        Err(Error::Lost {
            timed_out: true,
            ..
        })
    ));
    let pid = |name| {
        Pid::from_raw(
            fs::read_to_string(r.env.home().join(name))
                .unwrap()
                .trim()
                .parse()
                .unwrap(),
        )
        .unwrap()
    };
    let holder = pid("holder");
    let alive = test_kill_process(holder);
    let _ = kill_process(holder, Signal::KILL);
    assert!(alive.is_ok());
    assert!(start.elapsed() < Duration::from_secs(4));
    assert!(test_kill_process(pid("leader")).is_err());
}

#[test]
fn probe_failure_is_not_a_command_refusal() {
    let mut r = Rig::new();
    r.script(
        r#"case "$cmd" in
    *' check '*) echo '{"node":"vFake","bundle":"present"}';;
    *) echo offline >&2; exit 255;;
    esac"#,
    );
    let mut o = r.options();
    o.commands = squeal_remote::commands_there::command_needs(&array!["tool"]).unwrap();
    assert!(matches!(start_remote_host(o),Err(Error::Other(s)) if s.contains("offline")));
}

#[test]
fn rejects_version_and_protocol_mismatches_before_exposing_identity() {
    for (from, to) in [(BUNDLE_VERSION, "wrong"), ("protocol:1", "protocol:2")] {
        let mut r = Rig::new();
        let o = peer(&mut r, "");
        let path = r.env.home().join("fake.cjs");
        fs::write(&path, fs::read_to_string(&path).unwrap().replace(from, to)).unwrap();
        assert!(
            matches!(start_remote_host(o),Err(Error::Other(s)) if s.contains("refused Squeal"))
        );
    }
}

#[test]
fn lockfile_writes_then_installs_before_invalidation_touch_sends_no_write() {
    let mut r = Rig::new();
    let o = peer(
        &mut r,
        r#"
        if (m==='write') return reply(null);
        if (m==='invalidate') return reply({n:a.length});
        if (m==='testFiles') return reply(require('fs').readFileSync('steps','utf8'));
    "#,
    );
    let path = r.env.home().join("fake.cjs");
    let source = fs::read_to_string(&path).unwrap().replace(
        "const reply=",
        "require('fs').appendFileSync('steps',m+' ');const reply=",
    );
    fs::write(path, source).unwrap();
    let mut host = start_remote_host(o).unwrap();
    r.write("pnpm-lock.yaml", "changed");
    host.update_policy(object! {"tierSize"=>2}).unwrap();
    let touched = host
        .invalidate(&[object! {"path"=>"pnpm-lock.yaml","kind"=>"touch"}])
        .unwrap();
    assert_eq!(touched["n"].as_i64(), Some(1));
    let changed = host
        .invalidate(&[object! {"path"=>"pnpm-lock.yaml","kind"=>"change"}])
        .unwrap();
    assert_eq!(changed["n"].as_i64(), Some(1));
    assert_eq!(
        host.call(Method::TestFiles, vec![]).unwrap().as_str(),
        Some("tree install start policy invalidate write install invalidate testFiles ")
    );
    host.close().unwrap();
}

/// Each command there is a connection of its own, and over a slow line that
/// is a second (032-1032).
#[test]
fn the_folders_are_made_while_the_host_connects_and_before_its_first_request() {
    let mut r = Rig::new();
    let options = r.options().options;
    let mut o = peer(&mut r, "");
    o.options = options;
    r.script(
        r#"case "$cmd" in
    *' runner-host '*) : > connected; exec node fake.cjs;;
    *'pwd -P') i=0; while [ ! -e connected ]; do [ $i -lt 30 ] || exit 1; i=$((i+1)); sleep 0.1; done
      sleep 0.3; sh -c "$cmd"; : > made;;
    *) echo '{"node":"vFake","bundle":"present"}';;
esac"#,
    );
    o.launch.target = r.ssh.clone();
    let path = r.env.home().join("fake.cjs");
    let source = fs::read_to_string(&path).unwrap().replace(
        "const reply=",
        "if (!require('fs').existsSync('made')) process.exit(1);const reply=",
    );
    fs::write(path, source).unwrap();
    let host = start_remote_host(o).unwrap();
    assert!(r.tree().join("cache").is_dir());
    host.close().unwrap();
}

#[test]
fn rejects_source_launch_before_ssh_and_stops_before_tree_on_disk_failure() {
    let mut r = Rig::new();
    let mut o = peer(&mut r, "");
    o.launch.cli = "source.ts".into();
    assert!(
        matches!(start_remote_host(o),Err(Error::Other(s)) if s.contains("needs Squeal's bundle"))
    );
    let mut o = r.options();
    o.disk_check = Some(Box::new(|| {
        Err(Error::RemoteRefusal("disk too slow".into()))
    }));
    assert!(matches!(start_remote_host(o),Err(Error::RemoteRefusal(s)) if s=="disk too slow"));
    assert!(!r.tree().exists());
}

#[path = "force.rs"]
mod force;
#[path = "loss.rs"]
mod loss;
#[path = "stopping.rs"]
mod stopping;
