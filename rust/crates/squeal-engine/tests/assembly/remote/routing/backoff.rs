use super::*;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};

// First connect binds the pool. Lose SSH during discovery, not in the
// walk: a successful command wake still returns the same, unreachable guest.
fn bound(t: &Scratch, clock: Arc<AtomicI64>) -> WorktreeEngine {
    let e = unbound(t, clock);
    e.remote().unwrap().wake();
    assert!(e.remote().unwrap().summary().contains("pool guests:"));
    e
}

/// Its provider has no machine while `$HOME/down` exists, and says so once that is not empty.
fn unbound(t: &Scratch, clock: Arc<AtomicI64>) -> WorktreeEngine {
    let provider = t.0.join("provider");
    script(
        &provider,
        r#"echo "$1${SQUEAL_MACHINE_ID:+ $SQUEAL_MACHINE_ID}" >> "$HOME/operations"
while [ -f "$HOME/down" ]; do [ -s "$HOME/down" ] && exit 1; /bin/sleep 0.02; done
if [ "$1" = acquire ]; then echo '{"v":1,"id":"one","destination":"box"}'; fi"#,
    );
    let hook = |op: &str| array![provider.to_str().unwrap(), op];
    let pool = object! {
        "provider"=>"command", "providerConfig"=>object! {
            "acquire"=>hook("acquire"), "wake"=>hook("wake"), "release"=>hook("release")
        },
        "maxLeases"=>1, "runners"=>"all", "lanes"=>"all", "planning"=>"remote",
        "whenLost"=>"not-run", "environmentMode"=>"remote-key", "diskCheck"=>object!{"enabled"=>false}
    };
    let config = t.0.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    let settings = object! {
        "repositories"=>object!{t.0.join("repo").to_str().unwrap()=>object!{"stack"=>array!["guests"],"whenFull"=>"not-run"}},
        "pools"=>object!{"guests"=>pool}
    };
    fs::write(config.join("pools.json"), to_string(&settings)).unwrap();
    script(
        &t.0.join("delay"),
        r#"while IFS= read -r line; do
  case "$line" in *'"testFiles"'*) if [ -f lose ]; then : > fail-pass; exit 255; fi;; esac
  printf '%s\n' "$line"
done"#,
    );
    with_peer(t, single(), None, t.reg(), |o| {
        o.now = Arc::new(move || clock.load(SeqCst));
    })
}

fn outage(e: &mut WorktreeEngine, now: u64) -> Value {
    until(|| {
        let next = e.step(now, 1000 + now as i64).unwrap();
        if let Some((token, write)) = e.pending() {
            assert!(matches!(write, Write::Revision(_)));
            e.ack(token).unwrap();
        }
        assert!(!e.control().ready);
        // Looked at again by itself, or only the lane asked meanwhile.
        (now + 1..=now + 1000).contains(&next) && e.listing_failure().is_some()
    });
    let (_, Some(reason)) = e.listing_failure().unwrap() else {
        panic!("{:?}", e.status())
    };
    assert_eq!(reason["kind"], "not-planned");
    assert_eq!(reason["state"], "unreachable");
    assert!(e.withheld().covers("app"));
    assert!(e.failed_runners()[0].reason.contains("unreachable"));
    assert!(e.control().problem.is_some());
    assert_eq!(reason["since"], "1970-01-01T00:00:00.000Z");
    reason
}

fn operations(t: &Scratch) -> String {
    fs::read_to_string(t.0.join("operations")).unwrap()
}

fn recover(t: &Scratch, mut e: WorktreeEngine, now: u64, expected: &str) {
    let mut batch = None;
    until(|| {
        batch = pump(&mut e, now);
        batch.is_some()
    });
    let batch = batch.unwrap();
    assert_eq!(batch.files.len(), 1);
    assert_eq!(batch.files[0].decision, Decision::Accepted);
    assert_eq!(batch.files[0].remote.as_deref(), Some("cmd:one"));
    assert!(e.listing_failure().is_none());
    assert!(e.control().problem.is_none());
    assert!(e.status().files[0].current);
    assert!(e.failed_runners().is_empty());
    assert_eq!(slots(t), 1);
    assert_eq!(operations(t), expected);
    assert!(!t.0.join("local").exists());
    e.shutdown().unwrap();
    assert_eq!(operations(t), format!("{expected}release one\n"));
    assert_eq!(
        fs::read_to_string(t.0.join("calls"))
            .unwrap()
            .matches(" run ")
            .count(),
        1
    );
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn listing_retries_keep_lane_backoff_and_recover_without_another_edit() {
    let t = Scratch::new("backoff");
    let clock = Arc::new(AtomicI64::new(0));
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#);
    let mut e = bound(&t, clock.clone());
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.control().ready
    });
    let revision = e.control().revision;
    fs::write(t.0.join("lose"), "").unwrap();
    t.write("a.test.mjs", "export default 2;");
    e.reconcile();
    let first = outage(&mut e, 0);
    assert!(e.control().revision > revision);
    for (tick, elapsed, wakes) in [(1, 1000, 0), (2, 29999, 0), (3, 30000, 1), (4, 89999, 1)] {
        clock.store(elapsed, SeqCst);
        let observed = outage(&mut e, tick * 1000);
        assert_eq!(
            operations(&t),
            format!("acquire\n{}", "wake one\n".repeat(wakes))
        );
        assert_eq!(observed["since"], first["since"]);
        if wakes == 1 {
            assert_eq!(observed["why"], "offline");
        }
        assert_eq!(slots(&t), 1);
    }
    fs::remove_file(t.0.join("fail-pass")).unwrap();
    fs::remove_file(t.0.join("lose")).unwrap();
    clock.store(90000, SeqCst);
    recover(&t, e, 5000, "acquire\nwake one\nwake one\n");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn explicit_reach_can_recover_during_listing_backoff() {
    let t = Scratch::new("explicit");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = bound(&t, clock);
    fs::write(t.0.join("lose"), "").unwrap();
    outage(&mut e, 0);
    let revision = e.control().revision;
    t.write("a.test.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 1000).is_none());
        e.control().revision > revision
    });
    assert!(e.listing_failure().is_none());
    fs::remove_file(t.0.join("fail-pass")).unwrap();
    fs::remove_file(t.0.join("lose")).unwrap();
    e.remote().unwrap().reach_now();
    until(|| operations(&t).contains("wake one"));
    recover(&t, e, 1000, "acquire\nwake one\n");
}

/// 032-1091: an explicit wake does not wait for its walk, so the listing began beside a walk that
/// then found no machine. The next wake that finds one lists and runs.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_wake_after_a_walk_without_a_machine_lists_and_runs() {
    let t = Scratch::new("no-machine");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = unbound(&t, clock.clone());
    let step = |e: &mut WorktreeEngine| {
        e.step(0, 1000).unwrap();
        if let Some((token, _)) = e.pending() {
            e.ack(token).unwrap();
        }
    };
    fs::write(t.0.join("down"), "").unwrap();
    e.admit_remote_wake();
    e.reconcile();
    let began = std::time::Instant::now();
    until(|| {
        step(&mut e);
        began.elapsed() > Duration::from_millis(500)
    });
    fs::write(t.0.join("down"), "now").unwrap();
    until(|| {
        step(&mut e);
        !e.failed_runners().is_empty()
    });
    let why = e.failed_runners().remove(0).reason;
    assert!(why.contains("no pool free (guests unreachable ("), "{why}");
    fs::remove_file(t.0.join("down")).unwrap();
    clock.store(60_000, SeqCst);
    e.admit_remote_wake();
    e.reconcile();
    recover(&t, e, 1000, "acquire\nacquire\n");
}
