use super::*;
use std::sync::Arc;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn routed_local_plan_falls_back_without_accepting_false_remote_provenance() {
    let t = Scratch::new("routed");
    fs::create_dir_all(t.0.join(".config/squeal")).unwrap();
    let settings = object! {"repositories"=>object!{t.0.join("repo").to_str().unwrap()=>object!{
        "target"=>"fake", "runners"=>array!["node-test"], "lanes"=>"all", "start"=>"on-demand", "planning"=>"local", "whenLost"=>"local", "diskCheck"=>object!{"enabled"=>false}
    }}};
    fs::write(
        t.0.join(".config/squeal/pools.json"),
        squeal_json::to_string(&settings),
    )
    .unwrap();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.configure_remote(|o| {
        o.start_host = Arc::new(|_| Err("offline".into()));
        o.log = Arc::new(|s| eprintln!("{s}"));
    })
    .unwrap();
    assert!(e.remote().unwrap().dormant());
    e.wake_remote(true).unwrap();
    let report = result(&mut e, 0);
    assert_eq!(report.files[0].decision, Decision::Accepted);
    assert_eq!(report.files[0].remote, None);
    e.shutdown().unwrap();
}
