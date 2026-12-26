use super::*;

const WRAPPER: &str = r#"
import {existsSync, writeFileSync} from 'node:fs';
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk, ...rest) => {
    const line = String(chunk);
    if (!line.startsWith(prefix)) return write(chunk, ...rest);
    const frame = JSON.parse(line.slice(prefix.length));
    if (frame.r === false) {
        const gate = setInterval(() => {
            if (existsSync(new URL('release', import.meta.url))) {
                clearInterval(gate);
                write(chunk, ...rest);
            }
        }, 2);
        return true;
    }
    const sent = write(chunk, ...rest);
    if (frame.r?.completedFiles) writeFileSync(new URL('ready', import.meta.url), '');
    return sent;
};
await import(bundle);
"#;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn local_receipt_deadline_respects_shorter_close() {
    // The Vitest host needs up to 6.5 s to stop tests that do not end by
    // themselves. A cut for other work waits for it, a stop does not.
    for (cause, grace) in [
        (CancelCause::Stop, 2_000),
        (CancelCause::Backlog, 10_000),
        (CancelCause::Yield, 10_000),
        (CancelCause::Supersession, 10_000),
        (CancelCause::Stop, 100),
    ] {
        let t = Scratch::new("receipt");
        let mut reg = t.reg();
        assert_eq!(reg.close_timeout, Duration::from_secs(5));
        if grace == 100 {
            reg.close_timeout = Duration::from_millis(grace);
        }
        // Forward the terminal frame but withhold the negative receipt. Only
        // the virtual clock advances to the cut, not the wire clock.
        let bundle = Value::from(reg.cli.to_str().unwrap());
        reg.cli = t.0.join("wrap.mjs");
        let prefix = Value::from(squeal_wire::MARKER);
        fs::write(
            &reg.cli,
            format!("const bundle={bundle}, prefix={prefix};\n{WRAPPER}"),
        )
        .unwrap();
        let mut e = terminal::start_kit(&t, reg, None);
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            e.control().executing
        });
        until(|| t.0.join("ready").exists());
        assert!(e.cancel_with(cause).unwrap());
        // A stop that comes later is not held by the longer limit.
        let grace = if cause == CancelCause::Yield {
            assert!(!e.cancel_with(CancelCause::Stop).unwrap());
            2_000
        } else {
            grace
        };
        assert!(pump(&mut e, grace - 1).is_none());
        assert!(e.control().last_loss.is_none());
        e.step(grace, 1000).unwrap();
        assert!(
            e.control()
                .last_loss
                .is_some_and(|s| s.contains("cancellation grace")),
            "{:?}",
            e.status()
        );
        fs::write(t.0.join("release"), "").unwrap();
        e.shutdown().unwrap();
    }
}
