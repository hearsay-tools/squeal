use super::busy::{backlog, busy, now, outcome, settle, starts};
use super::*;

// 032-354: a backlog tier (F0) whose run already answered can still be
// proving its environment on its own session (H0). No cut can reach it then,
// so an edit's queued work must not record a cut or the 20 s backlog quiet.
// Its slow file's FileEnded never reaches the scheduler here, as when the
// frame arrives after the reply, so the backlog rule would otherwise fire.

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_tier_proving_its_environment_records_no_cut() {
    let t = Scratch::new("busy-proving");
    let mut reg = t.reg();
    let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
    let prefix = squeal_json::Value::from(squeal_wire::MARKER);
    reg.cli = t.0.join("wrap.mjs");
    let wrapper = r#"
import {existsSync,readFileSync,writeFileSync} from 'node:fs';
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk, ...rest) => {
    const line = String(chunk);
    const h0 = existsSync('../starts') && readFileSync('../starts','utf8').split('\n')[0] === String(process.pid);
    if (line.startsWith(prefix) && h0 && existsSync('../h0-proving')) {
        const frame = JSON.parse(line.slice(prefix.length));
        if (frame.ev === 'fileEnded' && String(frame.testFile?.path).endsWith('slow.test.mjs')) return true;
        if (frame.r?.[0]?.runnerVersion) {
            writeFileSync('../env-asked', '');
            const out = () => existsSync('../env-go') ? write(chunk) : setTimeout(out, 10);
            out();
            return true;
        }
    }
    return write(chunk, ...rest);
};
await import(bundle);
"#;
    fs::write(
        &reg.cli,
        format!("const bundle={bundle}, prefix={prefix};\n{wrapper}"),
    )
    .unwrap();
    let mut e = busy(&t, reg);
    let f0 = backlog(&t, &mut e);
    // Detach F0 under a hold, so the edit lists on H1 but cuts nothing yet.
    e.hold_until(Some(u64::MAX));
    let rev = e.control().revision;
    t.write("leaf.mjs", "export default 2;");
    settle(&mut e, rev);
    assert_eq!(starts(&t).len(), 2);
    fs::write(t.0.join("h0-proving"), "").unwrap();
    fs::remove_file(t.0.join("gate")).unwrap();
    // F0's run answered; H0 now owes its environment.
    until(|| {
        pump(&mut e, now());
        t.0.join("env-asked").exists()
    });
    assert_eq!(e.active_tier().map(|t| t.id), Some(f0));
    // The edit's queued work is unheld while no cut can be sent.
    e.hold_until(None);
    let window = Instant::now() + Duration::from_millis(500);
    while Instant::now() < window {
        pump(&mut e, now());
        std::thread::sleep(Duration::from_millis(5));
    }
    fs::write(t.0.join("env-go"), "").unwrap();
    let batch = outcome(&mut e);
    assert_eq!((batch.end, batch.failure.clone()), (End::Completed, None));
    for p in ["slow.test.mjs", "other.test.mjs"] {
        let r = batch.files.iter().find(|r| r.file.path == p).unwrap();
        assert_eq!(r.decision, Decision::Accepted, "{p}");
    }
    // The leaf's edit tier, on H1.
    let next = outcome(&mut e);
    assert!(next.files.iter().any(|r| r.file.path == "leaf.test.mjs"));
    // No backlog quiet was recorded: a backlog request starts at once,
    // well inside the 20 s a cut would hold the lane.
    let other = super::busy::file(&e, "other.test.mjs").file;
    e.request_live_forced(&[other]).unwrap();
    let again = Instant::now();
    let rerun = outcome(&mut e);
    assert!(rerun.files.iter().any(|r| r.file.path == "other.test.mjs"));
    assert!(
        again.elapsed() < Duration::from_secs(10),
        "{:?}",
        again.elapsed()
    );
    e.shutdown().unwrap();
}
