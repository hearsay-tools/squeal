//! 032-1340. A result of another worktree or of CI, at a key with the Node and
//! the install here, where the tests run on a machine.
use super::*;
use squeal_engine::outcomes::Known;
use squeal_store::repos::TestFileRef;

const CONFIG: &str = r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#;

/// What a worktree with no machine found in this state.
fn elsewhere(t: &Scratch) -> Known {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let batch = result(&mut e, 0);
    assert_eq!(batch.files[0].decision, Decision::Accepted);
    let mut known = e.status().files.remove(0).known.unwrap();
    e.shutdown().unwrap();
    known.run.worktree = "elsewhere".into();
    known
}

/// Its tests run on a machine from the first start, and the listing is made here.
fn start(t: &Scratch, mode: &str, known: &Known) -> WorktreeEngine {
    let root = t.0.join("repo");
    let settings = object! {"repositories"=>object!{root.to_str().unwrap()=>object!{
        "target"=>"fake", "runners"=>array!["node-test"], "lanes"=>"all", "start"=>"eager", "planning"=>"local", "environmentMode"=>mode, "whenLost"=>"not-run", "diskCheck"=>object!{"enabled"=>false}
    }}};
    let mut e = remote::loopback_pool(t, Seed::default(), settings);
    let known = known.clone();
    e.dormant_results(move |files| {
        let hit = |(_, key): &&(TestFileRef, String)| Some(key) == known.key.as_ref();
        let found = files.iter().filter(hit);
        Ok(found.map(|(f, _)| (f.clone(), known.clone())).collect())
    });
    e
}

/// Steps until the listing of the present state is published. Nothing runs.
fn listed(e: &mut WorktreeEngine, state: &str) {
    until(|| {
        assert!(pump(e, 0).is_none(), "{state}: a run");
        e.status().ready
    });
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_result_at_a_key_of_this_computer_needs_no_machine() {
    for mode in ["match-local", "remote-key"] {
        for lost in [true, false] {
            let state = format!("{mode}, lost: {lost}");
            let t = Scratch::new(&format!("stored-there-{mode}-{lost}"));
            let known = elsewhere(&t);
            t.write("squeal.config.json", CONFIG);
            if lost {
                fs::write(t.0.join("lost"), "").unwrap();
            }
            let mut e = start(&t, mode, &known);
            listed(&mut e, &state);
            let file = e.status().files.remove(0);
            assert_eq!(Some(&file.key), known.key.as_ref(), "{state}");
            assert!(file.current, "{state}: {file:?}");
            assert_eq!(file.known.as_ref(), Some(&known), "{state}");

            // The result says nothing of a later state.
            t.write("n.mjs", "export default 1; // edit");
            e.reconcile();
            let batch = result(&mut e, 0);
            let edited = e.status().files.remove(0);
            assert_ne!(Some(&edited.key), known.key.as_ref(), "{state}");
            assert_eq!(edited.current, !lost, "{state}");
            if lost {
                assert_eq!(batch.files[0].decision, Decision::Unknown, "{state}");
            } else {
                assert_eq!(batch.files[0].decision, Decision::Accepted, "{state}");
                assert_eq!(batch.files[0].remote.as_deref(), Some("fake"), "{state}");
            }

            // And it is the one of its own state again.
            t.write("n.mjs", "export default 1;");
            e.reconcile();
            until(|| {
                assert!(pump(&mut e, 0).is_none(), "{state}: a run");
                e.status().ready && e.status().files[0].current
            });
            let back = e.status().files.remove(0);
            assert_eq!(Some(&back.key), known.key.as_ref(), "{state}");
            e.shutdown().unwrap();
        }
    }
}
