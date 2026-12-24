use super::*;

fn proof(loss: &str) {
    for (read, wrote, keep) in [
        ("shots/image.png", "shots", true),
        ("runtime", "other", true),
        ("shots/image.png", "other", false),
        ("data/image.png", "data", false),
    ] {
        let t = Scratch::new(loss);
        t.write(
            "a.test.mjs",
            "import test from 'node:test';test('only',()=>{})",
        );
        t.write(".gitignore", "shots/\n");
        t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"runtimeFiles":[{"project":"app","tests":["a.test.mjs"],"paths":["runtime"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
        let mut e = setup(
            &t,
            lane("box", loss),
            object! {"files"=>array!["a.test.mjs"],"read"=>read,"written"=>array![wrote]},
        );
        e.wake_remote(true).unwrap();
        let b = result(&mut e, 0);
        let f = &b.files[0];
        if keep {
            assert_eq!(f.remote.as_deref(), Some("box"), "{read} {b:?}");
            assert_eq!(f.decision, Decision::Accepted, "{read} {b:?}");
        } else {
            assert!(f.remote.is_none(), "{b:?}");
            assert_eq!(f.decision == Decision::Accepted, loss == "local", "{b:?}");
        }
        e.shutdown().unwrap();
    }
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn proof_when_lost_local() {
    proof("local")
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn proof_when_lost_not_run() {
    proof("not-run")
}

/// 032-566. A lane proves the blobs of the key's files before the run and after
/// it. What the run read more it proves only after, so nobody knows which bytes
/// the test read. The next run's proof has it at both ends.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_file_the_start_proof_did_not_name_needs_another_run() {
    let t = Scratch::new("start-proof");
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    t.write(
        "a.test.mjs",
        "import test from 'node:test';test('only',()=>{})",
    );
    t.write("data.txt", "good");
    let row = r#"{"a.test.mjs":{"paths":["data.txt"],"proven":["data.txt"]}}"#;
    t.write("../reads", row);
    let peer = object! {"files"=>array!["a.test.mjs"]};
    let mut e = setup(&t, lane("box", "not-run"), peer);
    e.wake_remote(true).unwrap();
    let first = result(&mut e, 0).files[0].clone();
    assert_ne!(first.decision, Decision::Accepted, "{first:?}");
    let next = result(&mut e, 0).files[0].clone();
    assert_eq!(next.decision, Decision::Accepted, "{next:?}");
    assert_eq!(next.remote.as_deref(), Some("box"));
    assert_ne!(next.key, first.key);
    e.shutdown().unwrap();
}
