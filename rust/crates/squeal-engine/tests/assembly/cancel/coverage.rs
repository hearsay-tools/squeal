use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_cut_run_keeps_the_coverage_of_a_file_that_had_ended() {
    let t = Scratch::new("coverage-cut");
    link(
        &t,
        "vitest",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest").into(),
    );
    t.write("package.json", r#"{"type":"module"}"#);
    t.write(".gitignore", "node_modules/\n");
    t.write(
        "a.test.mjs",
        "import {it} from 'vitest'; it('done',()=>{});",
    );
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":true}}"#,
    );
    let mut reg = t.reg();
    reg.coverage_provider = Some(
        reg.cli
            .canonicalize()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("coverage/provider.mjs"),
    );
    let bundle = Value::from(reg.cli.to_str().unwrap());
    let prefix = Value::from(squeal_wire::MARKER);
    reg.cli = t.0.join("wrap.mjs");
    // The real coverage frame precedes 'ready'. Hold the terminal response
    // until the host receives cancellation and confirms it was already done.
    fs::write(
        &reg.cli,
        format!("const bundle={bundle}, prefix={prefix}, mode='routed-negative';\n{WRAPPER}"),
    )
    .unwrap();
    let mut e = start_kit(&t, reg, None);
    let origin = Instant::now();
    let mut cut = false;
    until(|| {
        let now = origin.elapsed().as_millis() as u64;
        e.step_collect_coverage(
            now,
            1000 + now as i64,
            |ask| Some(squeal_scheduler::Grant::local(ask.want)),
            || None,
        )
        .unwrap();
        if !cut && t.0.join("ready").exists() {
            assert!(e.cancel_with(CancelCause::Stop).unwrap());
            cut = true;
        }
        if let Some((token, publication)) = e.pending() {
            if let Write::Results(r) = publication {
                assert!(cut);
                assert_eq!(r.files[0].decision, Decision::Accepted);
                let key = r.files[0].key.clone();
                let batch = e.take_local_coverage().unwrap();
                assert_eq!(batch.wires.len(), 1);
                assert_eq!(batch.wires[0]["files"][0]["testFile"]["path"], "a.test.mjs");
                let kept: Vec<_> = batch.keys.values().collect();
                assert_eq!(kept, [&key]);
                assert!(e.take_local_coverage().is_none());
                e.ack(token).unwrap();
                return true;
            }
            e.ack(token).unwrap();
        }
        false
    });
    e.shutdown().unwrap();
}
