//! Race a real node:test or Vitest terminal frame with Stop. The positive receipt and
//! incomplete-file case is `super::node_test_stop` (also exercised by Vitest).
use super::*;
use squeal_engine::assembly::kit::KitRun;
use std::sync::Arc;

// The routed node:test races hold the frame until the first cancel reply
// proves the worker sent Stop. The Vitest race forwards it without delay.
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
        const path = frame.r.completedFiles[0]?.path ?? 'incomplete';
        mark(mode === 'vitest' ? path : 'ready', JSON.stringify(frame.r));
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

fn start(t: &Scratch, mode: &str, routed: Option<&str>) -> WorktreeEngine {
    let mut reg = t.reg();
    let bundle = Value::from(reg.cli.to_str().unwrap());
    let prefix = Value::from(squeal_wire::MARKER);
    reg.cli = t.0.join("wrap.mjs");
    fs::write(
        &reg.cli,
        format!("const bundle={bundle}, prefix={prefix}, mode='{mode}';\n{WRAPPER}"),
    )
    .unwrap();
    start_kit(t, reg, routed)
}

pub(super) fn start_kit(t: &Scratch, reg: Registration, routed: Option<&str>) -> WorktreeEngine {
    if let Some(runner) = routed {
        fs::create_dir_all(t.0.join(".config/squeal")).unwrap();
        let settings = object! {"repositories"=>object!{t.0.join("repo").to_str().unwrap()=>object!{
            "target"=>"fake", "runners"=>array![runner], "lanes"=>"all", "start"=>"on-demand", "planning"=>"local", "whenLost"=>"local", "diskCheck"=>object!{"enabled"=>false}
        }}};
        fs::write(t.0.join(".config/squeal/pools.json"), settings.to_string()).unwrap();
    }
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    if routed.is_some() {
        e.configure_remote(|o| o.start_host = Arc::new(|_| Err("offline".into())))
            .unwrap();
        e.wake_remote(true).unwrap();
    }
    e.enable_kit();
    e
}

pub(super) fn finish(e: &mut WorktreeEngine, origin: Instant, cut: Instant) -> KitRun {
    let token = loop {
        assert!(cut.elapsed() < Duration::from_secs(5), "{:?}", e.status());
        let at = origin.elapsed().as_millis() as u64;
        e.step(at, 1000 + at as i64).unwrap();
        if let Some((token, write)) = e.pending() {
            if matches!(write, Write::Results(_)) {
                break token;
            }
            e.ack(token).unwrap();
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let before = e.pending_kit_report().cloned();
    assert!(e.ack(token + 1).is_err());
    assert_eq!(e.pending_kit_report(), before.as_ref());
    e.ack(token).unwrap();
    let run = e.take_kit_run().unwrap();
    assert_eq!(run.raw, before);
    assert!(cut.elapsed() < Duration::from_secs(5));
    run
}

fn race(mode: &str) -> KitRun {
    let t = Scratch::new("terminal");
    t.write("n.mjs", "export default 2;");
    let mut e = start(&t, mode, mode.starts_with("routed").then_some("node-test"));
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
    let run = finish(&mut e, origin, cut);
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

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn routed_vitest_stop_during_pass_teardown() {
    teardown(false, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn split_local_stop_during_pass_teardown() {
    teardown(true, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn split_local_pass_teardown_without_stop() {
    teardown(true, false);
}

fn teardown(split: bool, stop: bool) {
    let t = Scratch::new("teardown");
    link(
        &t,
        "vitest",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest").into(),
    );
    t.write("package.json", r#"{"type":"module"}"#);
    t.write(
        "squeal.config.json",
        r#"{"checks":[{"name":"suite","runner":"vitest","at":"edit"}],"coverage":{"enabled":false},
        "baseline":{"onStart":"lookup-then-run-missing"},"remote":{"alwaysLocal":["**/a.test.mjs"]}}"#,
    );
    t.write(
        "a.test.mjs",
        "import {it} from 'vitest'; it('bad', () => { throw Error('wrong') });",
    );
    if split {
        t.write(
            "b.test.mjs",
            "import {it} from 'vitest'; it('good', () => {});",
        );
    }
    t.write(
        "vitest.config.mjs",
        if split {
            "export default {test:{cache:false,include:['a.test.mjs','b.test.mjs'],globalSetup:['./boot.mjs']}};"
        } else {
            "export default {test:{include:['a.test.mjs'],globalSetup:['./boot.mjs']}};"
        },
    );
    t.write(
        "boot.mjs",
        r#"import {writeFileSync} from 'node:fs';
export default function setup() { return async () => {
  writeFileSync('../closing', 'yes');
  await new Promise(resolve => setTimeout(resolve, 3500));
}; }"#,
    );
    // Forward the terminal unchanged. Only the real group adapter's close stalls.
    let mut e = start(&t, "vitest", Some("vitest"));
    let origin = Instant::now();
    let now = || origin.elapsed().as_millis() as u64;
    let marker = t.0.join(if split { "b.test.mjs" } else { "a.test.mjs" });
    while !marker.exists() {
        assert!(now() < 12_000, "{:?}", e.status());
        assert!(pump(&mut e, now()).is_none());
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(25));
    assert!(t.0.join("closing").exists());
    let cut = Instant::now();
    if stop {
        assert!(e.cancel_with(CancelCause::Stop).unwrap());
    }
    let run = finish(&mut e, origin, cut);
    assert_eq!(run.end(), Some("completed"));
    let frame = |name| squeal_json::parse(&fs::read_to_string(t.0.join(name)).unwrap()).unwrap();
    let a = frame("a.test.mjs");
    assert_eq!(a["end"], "completed");
    assert_eq!(a["completedFiles"][0]["path"], "a.test.mjs");
    assert_eq!(a["results"][0]["outcome"], "fail");
    if split {
        let b = frame("b.test.mjs");
        assert_eq!(b["end"], "completed");
        assert_eq!(b["completedFiles"][0]["path"], "b.test.mjs");
        assert_eq!(b["results"][0]["outcome"], "pass");
        let expected = squeal_remote::lane::merge_reports(&[("here", a), ("here", b)]);
        assert_eq!(run.raw, Some(expected));
    } else {
        assert_eq!(run.raw, Some(a));
    }
    assert_eq!(run.delivered, None);
    assert_eq!(run.committed.files.len(), if split { 2 } else { 1 });
    assert_eq!(
        run.committed.end,
        if stop { End::Lost } else { End::Completed }
    );
    for file in &run.committed.files {
        let raw = run.file(&file.file).unwrap();
        assert!(raw.completed);
        let outcome = if file.file.path == "a.test.mjs" {
            "fail"
        } else {
            "pass"
        };
        assert_eq!(raw.results[0].outcome, outcome);
        if stop {
            assert_eq!(file.decision, Decision::Stale);
            assert!(
                file.states.is_empty() && file.failures.is_empty() && file.transitions.is_empty()
            );
        } else {
            assert_eq!(file.decision, Decision::Accepted);
        }
    }
    if stop {
        let status = e.status();
        assert_eq!(status.files.len(), run.committed.files.len());
        assert!(status.files.iter().all(|f| !f.current));
    }
    e.shutdown().unwrap();
}

#[path = "coverage.rs"]
mod coverage;
