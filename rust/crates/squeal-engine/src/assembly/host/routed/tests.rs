use super::*;
use squeal_json::array;
use squeal_wire::{BUNDLE_VERSION, MARKER, RUNNER_HOST_PROTOCOL};
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

// Close is a barrier: the pump has routed both run replies, but the
// worker has not polled the second one. No sleeps or Node required.
#[test]
fn retirement_drains_current_alongside_the_previous_leg() {
    let dir = std::env::temp_dir().join(format!("squeal-legs-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let program = dir.join("peer");
    let started = object! {
        "protocol"=>RUNNER_HOST_PROTOCOL, "version"=>BUNDLE_VERSION,
        "host"=>object! {"pid"=>123,"nodeVersion"=>"v26","platform"=>"linux","arch"=>"x64"},
        "adapter"=>object! {"name"=>"node:test","adapterVersion"=>"1","focuses"=>false,"members"=>array![]},
        "values"=>object! {"omittedTestFiles"=>0,"widths"=>Value::Null},
    };
    let mut script = String::from("#!/bin/sh\n");
    let leg = |p: &str| object! {"end"=>"completed","durationMs"=>1,"completedFiles"=>array![p],"results"=>array![],"fileErrors"=>array![],"failure"=>Value::Null};
    for (id, reply) in (1_i64..).zip([started, leg("a"), leg("b"), Value::Null]) {
        let frame = object! {"id"=>id, "r"=>reply};
        script.push_str(&format!("read -r line; printf '%s\\n' '{MARKER}{frame}'\n"));
    }
    // `cp` writes the program, not this process: Linux starts no file that is
    // open for writing, and a process another test starts would inherit it.
    let text = dir.join("peer.txt");
    fs::write(&text, script).unwrap();
    let mut cp = Command::new("cp");
    assert!(cp.args([&text, &program]).status().unwrap().success());
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    let launch = Launch {
        program,
        cli: dir.clone(),
        cwd: dir.clone(),
        temp: dir.clone(),
        env: Default::default(),
        nice: 0,
        sweeps: false,
    };
    let wait = Duration::from_secs(5);
    let mut client =
        Client::start(launch, HostRunner::NodeTest, object! {}, object! {}, wait).unwrap();
    let a = client.run_pending(array![], object! {}, wait).unwrap();
    let b = client.run_pending(array![], object! {}, wait).unwrap();
    client.close(wait).unwrap();
    fs::remove_dir_all(dir).unwrap();
    let mut state = DispatchEvidence::start();
    state.begin().unwrap();
    state.current = Some(a);
    assert_eq!(state.poll().unwrap(), Some(&leg("a")));
    state.begin().unwrap();
    state.current = Some(b);
    assert_eq!(state.retire().unwrap()["completedFiles"], array!["a", "b"]);
}
