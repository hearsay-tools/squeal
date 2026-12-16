//! Race a real node:test terminal frame with Stop. The positive receipt and
//! incomplete-file case is `super::node_test_stop` (also exercised by Vitest).
use super::*;
use squeal_engine::assembly::kit::KitRun;
use std::sync::Arc;

// Forward the actual completed failure before stalling. For a routed run the
// worker polls independently, so withhold the frame until the first cancel
// reply proves the worker sent Stop. Stall there unless testing a negative ack.
const WRAPPER: &str = r#"
import {writeFileSync} from 'node:fs';
const write = process.stdout.write.bind(process.stdout);
const mark = (name, value) => writeFileSync(new URL(name, import.meta.url), value);
let pending;
process.stdout.write = (chunk, ...rest) => {
    const line = String(chunk);
    if (!line.startsWith(prefix)) return write(chunk, ...rest);
    const frame = JSON.parse(line.slice(prefix.length));
    if (frame.r?.completedFiles) {
        if (mode.startsWith('routed') || mode === 'crash' || mode === 'lost') {
            pending = frame;
            mark('ready', 'held');
            return true;
        }
        const ok = write(chunk, ...rest);
        mark('ready', JSON.stringify(frame.r));
        if (mode === 'stall') Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 3500);
        return ok;
    }
    if (frame.r === false && pending) {
        if (mode === 'lost') process.exit(1);
        if (mode === 'crash') pending.r = {end:'crashed', durationMs:2, failure:'lost worker',
            completedFiles:[], results:[], fileErrors:[]};
        write(prefix + JSON.stringify(pending) + '\n');
        mark('sent', JSON.stringify(pending.r));
        if (mode === 'routed-negative') {
            pending = undefined;
            return write(chunk, ...rest);
        }
        Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 3500);
        return true;
    }
    return write(chunk, ...rest);
};
await import(bundle);
"#;

fn start(t: &Scratch, mode: &str) -> WorktreeEngine {
    t.write("n.mjs", "export default 2;");
    let mut reg = t.reg();
    let bundle = Value::from(reg.cli.to_str().unwrap());
    let prefix = Value::from(squeal_wire::MARKER);
    reg.cli = t.0.join("wrap.mjs");
    fs::write(
        &reg.cli,
        format!("const bundle={bundle}, prefix={prefix}, mode='{mode}';\n{WRAPPER}"),
    )
    .unwrap();
    if mode.starts_with("routed") {
        fs::create_dir_all(t.0.join(".config/squeal")).unwrap();
        let settings = object! {"repositories"=>object!{t.0.join("repo").to_str().unwrap()=>object!{
            "target"=>"fake", "runners"=>array!["node-test"], "lanes"=>"all", "start"=>"on-demand", "planning"=>"local", "whenLost"=>"local", "diskCheck"=>object!{"enabled"=>false}
        }}};
        fs::write(t.0.join(".config/squeal/pools.json"), settings.to_string()).unwrap();
    }
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    if mode.starts_with("routed") {
        e.configure_remote(|o| o.start_host = Arc::new(|_| Err("offline".into())))
            .unwrap();
        e.wake_remote(true).unwrap();
    }
    e.enable_kit();
    e
}

fn race(mode: &str) -> KitRun {
    let t = Scratch::new("terminal");
    let mut e = start(&t, mode);
    let origin = Instant::now();
    let now = || origin.elapsed().as_millis() as u64;
    until(|| {
        assert!(pump(&mut e, now()).is_none());
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        e.control().executing
    });
    let marker = t.0.join("ready");
    until(|| marker.exists());
    std::thread::sleep(Duration::from_millis(25));
    let cut = Instant::now();
    assert!(e.cancel_with(CancelCause::Stop).unwrap());
    if matches!(mode, "crash" | "routed-wire") {
        // Let the wire timeout win before the first owner poll.
        until(|| t.0.join("sent").exists());
        std::thread::sleep(Duration::from_millis(2200));
    }
    until(|| {
        let at = now();
        e.step(at, 1000 + at as i64).unwrap();
        let Some((token, write)) = e.pending() else {
            return false;
        };
        if matches!(write, Write::Results(_)) {
            let before = e.pending_kit_report().cloned();
            assert!(e.ack(token + 1).is_err());
            assert_eq!(e.pending_kit_report(), before.as_ref());
            return true;
        }
        e.ack(token).unwrap();
        false
    });
    let before = e.pending_kit_report().cloned();
    e.ack(e.pending().unwrap().0).unwrap();
    assert!(cut.elapsed() < Duration::from_secs(5));
    let run = e.take_kit_run().unwrap();
    assert_eq!(run.raw, before);
    if mode != "lost" {
        let file = if mode.starts_with("routed") || mode == "crash" {
            t.0.join("sent")
        } else {
            marker
        };
        let sent = squeal_json::parse(&fs::read_to_string(file).unwrap()).unwrap();
        assert_eq!(run.raw.as_ref(), Some(&sent), "{:?}", e.status());
    }
    assert_eq!(run.delivered, None);
    if mode.ends_with("negative") {
        assert!(e.control().last_loss.is_none());
        assert_eq!(run.committed.end, End::Completed);
        assert_eq!(run.committed.files[0].decision, Decision::Accepted);
    } else {
        assert!(e.control().last_loss.is_some(), "{:?}", e.status());
        assert_eq!(run.committed.end, End::Lost);
        assert_eq!(run.committed.files[0].decision, Decision::Stale);
        assert!(!e.status().files[0].current);
    }
    // If the engine clock expires before the wire clock, retirement can
    // report the same missing receipt when joining the stalled host.
    if let Err(error) = e.shutdown() {
        let reason = error.to_string();
        assert!(
            mode == "stall" && reason.contains("cancel #") && reason.ends_with("timed out"),
            "{reason}"
        );
    }
    run
}

fn whole_failure(mode: &str) {
    let run = race(mode);
    assert_eq!(run.end(), Some("completed"));
    let file = run.file(&run.committed.files[0].file).unwrap();
    assert!(file.completed && file.results.iter().any(|r| r.outcome == "fail"));
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn stalled_after_failure() {
    whole_failure("stall");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn negative_receipts_after_failure() {
    whole_failure("negative");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn crash_before_missing_receipt() {
    let run = race("crash");
    assert_eq!(run.end(), Some("crashed"));
    assert_eq!(run.raw.unwrap()["failure"], "lost worker");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn loss_without_report() {
    let run = race("lost");
    assert!(run.raw.is_none());
    assert_eq!(run.committed.end, End::Lost);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn routed_failure_before_missing_receipt() {
    whole_failure("routed");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn routed_wire_loss_before_owner_poll() {
    whole_failure("routed-wire");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn routed_stop_flag_is_not_a_positive_receipt() {
    whole_failure("routed-negative");
}
