use super::*;
use squeal_daemon::{hook_registration::environment, journal::Journal, scratch, writer::Writers};
use squeal_engine::{
    assembly::{ProcessProject, Registration},
    outcomes::Outcome,
};
use std::os::unix::fs::DirBuilderExt;

// Only a trusted Rust caller supplies ProcessProject argv. Exercise the
// daemon journal without granting that authority to socket clients.
#[test]
fn native_process_settles_and_retires_without_node() {
    let (_tmp, s) = native_settings();
    fs::write(
        s.root.join("squeal.config.json"),
        r#"{"baseline":{"onStart":"lookup-then-run-missing"}}"#,
    )
    .unwrap();
    fs::write(s.root.join("check.sh"), "! command -v node").unwrap();
    let scratch = scratch::Scratch::initialize(&s.root).unwrap();
    let temp = s.home.join("tmp");
    fs::DirBuilder::new().mode(0o700).create(&temp).unwrap();
    let env = environment(&scratch, &s, &temp).unwrap();
    let mut reg = Registration::new(env, s.bundle, "process".into());
    reg.processes.push(ProcessProject {
        project: "shell".into(),
        file: "check.sh".into(),
        argv: vec!["/bin/sh".into(), "check.sh".into()],
    });
    let writers = Writers::open(&scratch).unwrap();
    let mut j = Journal::start(&scratch, &writers.writer(StoreKind::Main), reg, 0, 1000).unwrap();
    wait(|| {
        if j.engine().pending().is_none() {
            j.sync_shared().unwrap();
        }
        j.engine_mut().step_granted(1, 1000).unwrap();
        j.poll(1000).unwrap();
        let status = j.engine().status();
        assert!(status.problem.is_none(), "{status:?}");
        status.ready && status.files.first().is_some_and(|f| f.current)
    });
    let file = &j.engine().status().files[0];
    assert_eq!(
        file.known.as_ref().unwrap().states[0].outcome,
        Outcome::Pass
    );
    assert_native(&scratch);
    j.retire().unwrap();
    writers.close().unwrap();
}
