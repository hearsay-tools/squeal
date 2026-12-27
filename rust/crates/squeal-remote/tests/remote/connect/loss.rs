use super::*;
use std::sync::mpsc;

const EXIT: &str = "the node-test runner host exited (code 255): remote closed connection";
const CRASH: &str = "require('fs').writeSync(2,'remote closed connection\\n');process.exit(255);";

fn launch(r: &mut Rig, body: &str, idle: bool) -> (RemoteHost, mpsc::Receiver<JsString>) {
    let mut o = peer(r, body);
    let path = r.env.home().join("fake.cjs");
    let source = fs::read_to_string(&path).unwrap().replace(
        "process.stderr.write(marker+'not a frame\\n');",
        if idle { "setImmediate(crash);" } else { "" },
    );
    fs::write(path, format!("function crash(){{{CRASH}}}\n{source}")).unwrap();
    let (send, notes) = mpsc::channel();
    o.launch.log = Arc::new(move |line| {
        if line.to_string().contains("a new one starts") {
            send.send(line.clone()).unwrap();
        }
    });
    (start_remote_host(o).unwrap(), notes)
}

fn run(host: &RemoteHost, r: &Rig) -> Value {
    host.run(array![], object! {"timeoutMs"=>1500}, r.env.temp())
        .unwrap()
        .wait()
        .unwrap()
}

fn assert_crash(report: Value, reason: &str) {
    assert_eq!(report["end"], Value::from("crashed"));
    assert_eq!(report["failure"], Value::from(reason));
    for key in ["results", "completedFiles", "fileErrors"] {
        assert_eq!(report[key], array![]);
    }
}

fn assert_note(notes: &mpsc::Receiver<JsString>, reason: &str) {
    assert_eq!(
        notes.recv_timeout(Duration::from_secs(3)).unwrap(),
        JsString::from(format!("{reason}; a new one starts at the next call"))
    );
}

#[test]
fn exit_255_reports_the_same_crash_twice_and_notifies_once() {
    let mut r = Rig::new();
    let (host, notes) = launch(&mut r, "if(m==='run') crash();", false);
    assert_crash(run(&host, &r), EXIT);
    assert_crash(run(&host, &r), EXIT);
    assert_note(&notes, EXIT);
    drop(host);
    assert_eq!(notes.try_iter().count(), 0);
}

#[test]
fn idle_loss_notifies_without_polling_or_submitting() {
    let mut r = Rig::new();
    let (host, notes) = launch(&mut r, "", true);
    assert_note(&notes, EXIT);
    assert_crash(run(&host, &r), EXIT);
    assert_eq!(host.close().unwrap_err().to_string(), EXIT);
    assert_eq!(notes.try_iter().count(), 0);
}

#[test]
fn normal_close_does_not_notify() {
    let mut r = Rig::new();
    let (host, notes) = launch(&mut r, "", false);
    host.close().unwrap();
    assert_eq!(notes.try_iter().count(), 0);
}

#[test]
fn stdout_eof_before_exit_still_drains_bounded_diagnostic() {
    let mut r = Rig::new();
    let (host, notes) = launch(
        &mut r,
        r#"
        if(m==='run') {
            require('fs').closeSync(1);
            // Or Node on macOS crashes, see eof_without_exit_is_not_enough.
            require('fs').openSync('/dev/null');
            setTimeout(()=>{
                require('fs').writeSync(2,'discard'+ 'é'.repeat(1999) + '\n');
                process.exit(255);
            }, 20);
        }
    "#,
        false,
    );
    let reason = format!(
        "the node-test runner host exited (code 255): {}",
        "é".repeat(1999)
    );
    assert_crash(run(&host, &r), &reason);
    assert_note(&notes, &reason);
}

#[test]
fn exited_leader_does_not_wait_for_or_kill_inherited_pipe_holder() {
    let mut r = Rig::new();
    let (host, notes) = launch(
        &mut r,
        r#"
        if(m==='run') {
            const holder = require('child_process').spawn('sleep',['20'],{stdio:'inherit'});
            require('fs').writeFileSync('holder', String(holder.pid));
            crash();
        }
    "#,
        false,
    );
    let start = Instant::now();
    let report = run(&host, &r);
    let holder = Pid::from_raw(
        fs::read_to_string(r.env.home().join("holder"))
            .unwrap()
            .parse()
            .unwrap(),
    )
    .unwrap();
    let alive = test_kill_process(holder);
    let _ = kill_process(holder, Signal::KILL);
    assert!(alive.is_ok());
    assert!(start.elapsed() < Duration::from_secs(3));
    assert_crash(report, EXIT);
    assert_note(&notes, EXIT);
}
