use super::*;
use squeal_remote::connect::Deadlines;

const BUDGET: Duration = Duration::from_secs(2);
/// More than the lane is asked for at once.
const FILES: usize = 40;
const WALKS: usize = 16;

fn delayed(t: &Scratch, delay: &str) -> WorktreeEngine {
    with_delay(t, "closure", delay)
}

fn with_delay(t: &Scratch, method: &str, delay: &str) -> WorktreeEngine {
    limited(t, method, delay, Deadlines::default())
}

fn limited(t: &Scratch, method: &str, delay: &str, deadlines: Deadlines) -> WorktreeEngine {
    let mut reg = t.reg();
    reg.call_timeout = BUDGET;
    let files = (0..FILES)
        .map(|i| {
            let path = format!("{i}.test.mjs");
            t.write(&path, "export default 1;");
            Value::from(path)
        })
        .collect();
    let Value::Object(mut entry) = lane("box", "not-run") else {
        unreachable!()
    };
    entry.insert("start", "on-demand");
    entry.insert("listWhenDormant", false);
    // Delay only the chosen method, not unrelated calls or teardown. The SSH
    // peer still answers over the real pump with the normal proof and keys.
    script(
        &t.0.join("delay"),
        &format!(
            r#"while IFS= read -r line; do
  case "$line" in *'"{method}"'*) echo {method} >> walks; /bin/sleep {delay};; esac
  printf '%s\n' "$line"
done"#
        ),
    );
    let pools =
        object! {"repositories"=>object!{t.0.join("repo").to_str().unwrap()=>Value::from(entry)}};
    let config = t.0.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("pools.json"), to_string(&pools)).unwrap();
    let peer = object! {"files"=>Value::Array(files)};
    let e = with_peer(t, peer, None, reg, |o| o.deadlines = deadlines);
    e.wake_remote(true).unwrap();
    e
}

fn walks(t: &Scratch) -> usize {
    fs::read_to_string(t.0.join("walks"))
        .unwrap_or_default()
        .lines()
        .count()
}

fn ready(e: &mut WorktreeEngine) {
    until(|| {
        pump(e, 0);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        e.control().ready
    });
    assert_eq!(e.control().files, FILES);
    assert!(e.listing_failure().is_none());
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn routed_scan_can_outlive_one_call_budget() {
    let t = Scratch::new("steady");
    let mut e = delayed(&t, "0.1");
    ready(&mut e);
    assert_eq!(walks(&t), FILES);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn superseded_scan_stops_before_walking_the_remaining_files() {
    let t = Scratch::new("superseded");
    let mut e = delayed(&t, "0.05");
    until(|| {
        pump(&mut e, 0);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        walks(&t) > 0
    });
    // A refresh without a file delta replaces the scan but reuses the host.
    e.reconcile();
    pump(&mut e, 0);
    // The scan is dropped now. Each walk answered before made room for one more,
    // none on a quick machine. The lane answers one by one: the last is not.
    let answered = walks(&t) - 1;
    ready(&mut e);
    let count = walks(&t);
    let most = FILES + WALKS + answered;
    assert!(count > FILES && count <= most, "{count} walks, not {most}");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn stalled_routed_closure_reports_current_failure_and_stops() {
    let t = Scratch::new("stalled");
    // Only the first walk stalls. This lane answers one by one.
    let stall = "$([ -e stalled ] && echo 0 || echo 5; : > stalled)";
    let limit = Deadlines {
        call_ms: BUDGET.as_millis() as u64,
        ..Deadlines::default()
    };
    let mut e = limited(&t, "closure", stall, limit);
    until(|| {
        pump(&mut e, 0);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        walks(&t) == 1
    });
    let start = Instant::now();
    until(|| {
        pump(&mut e, 0);
        e.control().problem.is_some()
    });
    let elapsed = start.elapsed();
    assert!(elapsed > BUDGET / 2 && elapsed < BUDGET * 2, "{elapsed:?}");
    let (message, reason) = e.listing_failure().unwrap();
    assert!(
        message.contains("did not answer closure within 2000 ms"),
        "{message}"
    );
    assert_eq!(reason.unwrap()["state"], "unreachable");
    assert!(!e.control().ready);
    assert_eq!(e.control().files, 0);
    e.shutdown().unwrap();
    assert!(walks(&t) <= WALKS, "{} walks", walks(&t));
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn listing_refusal_does_not_follow_an_edit() {
    let t = Scratch::new("refusal");
    let mut e = setup(&t, lane("down", "not-run"), single());
    e.wake_remote(true).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.control().problem.is_some()
    });
    let (_, reason) = e.listing_failure().unwrap();
    assert!(reason.is_some());
    let revision = e.control().revision;
    t.write("a.test.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        pump(&mut e, 1000);
        e.control().revision > revision
    });
    assert!(e.listing_failure().is_none());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn cold_remote_install_does_not_spend_the_closure_budget() {
    let t = Scratch::new("cold");
    let mut e = with_delay(&t, "install", "2.5");
    ready(&mut e);
    assert_eq!(walks(&t), 1);
    e.shutdown().unwrap();
}

/// 032-553. After a pause the first question can be about an edit.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn cold_remote_install_does_not_spend_the_budget_of_an_edit() {
    let t = Scratch::new("cold-edit");
    let mut e = with_delay(&t, "install", "2.5");
    e.hold_until(Some(u64::MAX));
    ready(&mut e);
    until(|| {
        pump(&mut e, 0);
        e.quiet().unwrap()
    });
    let revision = e.control().revision;
    t.write("0.test.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        e.control().revision > revision && e.control().ready
    });
    assert_eq!(walks(&t), 2);
    e.shutdown().unwrap();
}
