import os, pathlib
root=pathlib.Path(os.environ['SOURCE'])
version=os.environ['VERSION']

def change(file, old, new):
    p=root/file
    s=p.read_text()
    assert s.count(old)==1, (version,file,s.count(old))
    p.write_text(s.replace(old,new))

cli='rust/crates/squeal-cli/src/status_wait/'
daemon='rust/crates/squeal-daemon/src/'
engine='rust/crates/squeal-engine/src/assembly/status.rs'
if version=='floor':
    change(cli+'live.rs','if page["withdrawals"].as_i64() < confirmed.max(obs["withdrawals"].as_i64()) {','if false {')
elif version=='dueask':
    change(cli+'ask.rs',' && f.live != Some(phases::Phase::Due)','')
elif version=='commitdue':
    change(engine,'Some("commit") => selecting,','Some("commit") => false,')
elif version=='pausedue':
    change(engine,'Some("pause" | "stop") => file.phase == Some(Phase::Queued) && paused(),','Some("pause" | "stop") => false,')
elif version=='stage':
    change(daemon+'registration/analysis/commit/mod.rs','if self.held || !c.ready || c.quiet || self.token.is_some() {','if self.dirty || self.held || !c.ready || c.quiet || self.token.is_some() {')
elif version=='selecthead':
    change(daemon+'registration/analysis/commit/mod.rs','.is_some_and(|head| e.ledger().head().and_then(|h| h.head.as_ref()) == Some(head))','.is_some_and(|_| true)')
elif version=='pendingwire':
    change(daemon+'service/output.rs','if f.moment_pending {','if false {')
elif version=='refreshfloor':
    change(cli+'mod.rs','confirmed = obs["withdrawals"].as_i64();','confirmed = None;')
elif version=='turnerror':
    change(daemon+'registration/drive.rs','Some(Err(error)) => Err(error),','Some(Err(error)) if false => Err(error),')
elif version=='phase':
    change(cli+'phases.rs','_ if row["momentPending"].as_bool() == Some(true) => Some(Phase::Due),','_ if false => Some(Phase::Due),')
elif version=='epochwire':
    change(daemon+'service/output.rs','if o.withdrawals > 0','if false')

if version not in ['stable','base']:
    p=root/'rust/crates/squeal-cli/tests/status_wait/moments.rs'
    p.write_text(p.read_text()+r'''

// Review-only probe: two stale pages after each of three unrelated HEADs.
#[test]
fn review_1140_repeated_closed_pages_do_not_outlive_the_refresh_floor() {
    use super::relay::Relay;
    use std::{sync::{Arc, Mutex}, time::{Duration, Instant}};
    let r = due("commit");
    let state = Arc::new(Mutex::new((None::<squeal_json::Object>, 0usize, 0usize)));
    let logged = state.clone();
    let relay = Relay::telling(&r, |_| false, move |cut| {
        if cut.get("withdrawals").is_some() {
            let mut s = logged.lock().unwrap();
            s.2 += 1;
            if s.1 > 0 {
                s.1 -= 1;
                *cut = s.0.as_ref().unwrap().clone();
            } else if s.0.is_none() {
                s.0 = Some(cut.clone());
            }
        }
    });
    let wait = || {
        let t = Instant::now();
        let out = r.cmd(env!("CARGO_BIN_EXE_squeal"))
            .env("XDG_RUNTIME_DIR", relay.runtime())
            .args(["status", "--wait=8000", "left.test.mjs", "--json"])
            .output().unwrap();
        assert_eq!(out.status.code(), Some(3), "{out:?}");
        let text = String::from_utf8_lossy(&out.stdout);
        let v = squeal_json::parse(&text).unwrap();
        assert_eq!(v["wait"]["reason"], "paused", "{text}");
        assert!(t.elapsed() < Duration::from_secs(5), "{text}");
        assert!(!r.home.join("ran").exists());
    };
    wait();
    assert!(state.lock().unwrap().0.is_some());
    for i in 0..3 {
        git(&r, &["commit", "--allow-empty", "-qm", &format!("unrelated-{i}")]);
        let before = { let mut s=state.lock().unwrap(); s.1=2; s.2 };
        wait();
        let s=state.lock().unwrap();
        assert_eq!(s.1, 0, "stale pages not exercised");
        assert!(s.2 >= before+3, "accepted one of two obsolete pages");
    }
    relay.drain();
}
''')
