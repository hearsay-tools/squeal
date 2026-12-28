//! 032-1096. The runner on another machine names an env file that Git ignores
//! here, so that is never sent. Its tests keep their results there.
use super::*;

fn calls(t: &Scratch, what: &str) -> usize {
    let calls = fs::read_to_string(t.0.join("calls")).unwrap_or_default();
    calls.lines().filter(|l| l.contains(what)).count()
}

/// Each change is a new key and a new process there, on the machine it has.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_ignored_env_file_moves_the_key_and_keeps_the_results_of_a_lane() {
    let t = Scratch::new("env");
    t.write(".gitignore", ".env.local\n");
    let pool = object! {"stack"=>array!["a","b"],"whenFull"=>"wait","start"=>"on-demand"};
    let peer = object! {"files"=>array!["a.test.mjs"],"envFiles"=>array![".env",".env.local"]};
    let mut e = setup(&t, pool, peer);
    // Count starts for env changes, not a pre-baseline export (032-1108).
    assert!(pump(&mut e, 0).is_none());
    assert!(e.ledger().head().is_some());
    e.remote().unwrap().wake();
    let mut keys = vec![];
    for step in [None, Some("A=1"), Some("A=2")] {
        if let Some(text) = step {
            t.write(".env.local", text);
            e.reconcile();
        }
        let file = result(&mut e, 0).files.remove(0);
        assert_eq!(file.decision, Decision::Accepted, "{step:?}");
        assert_eq!(file.remote.as_deref(), Some("box"), "{step:?}");
        keys.push(file.key);
        assert_eq!((calls(&t, " start "), slots(&t)), (keys.len(), 1));
    }
    assert!(keys[0] != keys[1] && keys[1] != keys[2] && keys[2] != keys[0]);
    e.shutdown().unwrap();
}
