//! 032-1363: a change that takes long to send, and an install after it. Each
//! message to the machine has a limit of its own, so neither of them costs the
//! connection and the list, and a machine that stops answering is still told.
use super::*;
use squeal_remote::connect::Deadlines;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};

/// The engine's own limit, for the time between two messages.
const BUDGET: Duration = Duration::from_secs(2);

fn open(
    t: &Scratch,
    delay: Option<(&str, &str)>,
    limit: Option<u64>,
) -> (WorktreeEngine, Arc<AtomicI64>) {
    let clock = Arc::new(AtomicI64::new(0));
    t.write("package-lock.json", "{}");
    if let Some((method, seconds)) = delay {
        script(
            &t.0.join("delay"),
            &format!(
                r#"while IFS= read -r line; do
  if [ -e slow ]; then case "$line" in *'"m":"{method}"'*) echo {method} >> slow; /bin/sleep {seconds};; esac; fi
  printf '%s\n' "$line"
done"#
            ),
        );
    }
    let mut reg = t.reg();
    reg.call_timeout = BUDGET;
    let pools = object! {"repositories"=>object!{t.0.join("repo").to_str().unwrap()=>lane("box", "not-run")}};
    let config = t.0.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("pools.json"), to_string(&pools)).unwrap();
    let mut e = with_peer(t, single(), None, reg, |o| {
        let clock = clock.clone();
        o.now = Arc::new(move || clock.load(SeqCst));
        if let Some(ms) = limit {
            o.deadlines = Deadlines {
                call_ms: ms,
                install_ms: ms,
                ..Deadlines::default()
            };
        }
    });
    listed(&mut e, 0);
    (e, clock)
}

fn listed(e: &mut WorktreeEngine, after: i64) {
    until_in(20, || {
        pump(e, 0);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        e.control().ready && e.control().revision >= after
    });
}

/// The edited test file and what comes with it. The revision to wait for.
fn change(t: &Scratch, e: &mut WorktreeEngine, n: usize, with: impl Fn(&Scratch)) -> i64 {
    let revision = e.control().revision;
    with(t);
    t.write("a.test.mjs", &format!("export default {n};"));
    e.reconcile();
    until(|| {
        pump(e, 0);
        e.control().revision > revision
    });
    e.control().revision
}
fn lockfile(t: &Scratch) {
    let now = fs::read_to_string(t.0.join("repo/package-lock.json")).unwrap();
    t.write("package-lock.json", &format!("{now} "));
}
fn lines(t: &Scratch, name: &str, with: &str) -> usize {
    let text = fs::read_to_string(t.0.join(name)).unwrap_or_default();
    text.lines().filter(|l| l.contains(with)).count()
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_install_longer_than_the_budget_keeps_the_connection() {
    let t = Scratch::new("long-install");
    let (mut e, _) = open(&t, Some(("install", "4")), None);
    fs::write(t.0.join("slow"), "").unwrap();
    let revision = change(&t, &mut e, 2, lockfile);
    until(|| {
        pump(&mut e, 0);
        e.remote()
            .unwrap()
            .summary()
            .contains(": awake (its package install runs);")
    });
    listed(&mut e, revision);
    assert_eq!(lines(&t, "slow", "install"), 1);
    assert_eq!(lines(&t, "calls", "start"), 1);
    assert!(e.remote().unwrap().summary().contains(": awake;"));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn many_large_files_keep_the_connection() {
    let t = Scratch::new("large-change");
    let (mut e, _) = open(&t, Some(("write", "1")), None);
    fs::write(t.0.join("slow"), "").unwrap();
    let revision = change(&t, &mut e, 2, |t| {
        for i in 0..4 {
            t.write(&format!("bundle{i}.mjs"), &"0".repeat(5 << 20));
        }
    });
    listed(&mut e, revision);
    let parts = lines(&t, "slow", "write");
    assert!(parts >= 4, "{parts} parts");
    assert_eq!(lines(&t, "calls", "start"), 1);
    e.shutdown().unwrap();
}

/// The next edit waits in the queue of the lane, and is then the one listed.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_during_an_install_is_listed_after_it() {
    let t = Scratch::new("edit-in-install");
    let (mut e, _) = open(&t, Some(("install", "4")), None);
    fs::write(t.0.join("slow"), "").unwrap();
    change(&t, &mut e, 2, lockfile);
    until(|| {
        pump(&mut e, 0);
        lines(&t, "slow", "install") == 1
    });
    let revision = change(&t, &mut e, 3, |_| {});
    listed(&mut e, revision);
    // The second answer is quick: nothing has changed since the first.
    assert!(lines(&t, "slow", "install") <= 2);
    assert_eq!(lines(&t, "calls", "start"), 1);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_machine_that_stops_answering_is_told_in_each_step() {
    for method in [
        "write",
        "install",
        "invalidate",
        "testFiles",
        "environment",
        "closure",
    ] {
        let t = Scratch::new(method);
        let (mut e, clock) = open(&t, None, Some(2_000));
        let hold = t.0.join(format!("hold-{method}"));
        fs::write(&hold, "").unwrap();
        change(&t, &mut e, 2, lockfile);
        let start = Instant::now();
        until(|| {
            pump(&mut e, 0);
            e.control().problem.is_some()
        });
        let took = start.elapsed();
        assert!(took > BUDGET / 2 && took < BUDGET * 3, "{method}: {took:?}");
        let (message, _) = e.listing_failure().unwrap();
        assert!(
            message.contains(&format!("did not answer {method} within 2000 ms")),
            "{method}: {message}"
        );
        fs::remove_file(&hold).unwrap();
        // The lane asks again by itself, after its pause.
        clock.fetch_add(31_000, SeqCst);
        until(|| {
            pump(&mut e, 60_000);
            e.control().ready && e.control().problem.is_none()
        });
        assert_eq!(lines(&t, "calls", "start"), 2, "{method}");
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_stop_does_not_wait_for_an_install() {
    let t = Scratch::new("stop-in-install");
    let (mut e, _) = open(&t, None, None);
    fs::write(t.0.join("hold-install"), "").unwrap();
    change(&t, &mut e, 2, lockfile);
    until(|| {
        pump(&mut e, 0);
        lines(&t, "calls", "held install") == 1
    });
    let start = Instant::now();
    e.shutdown().unwrap();
    let took = start.elapsed();
    assert!(took < Duration::from_secs(6), "{took:?}");
}
