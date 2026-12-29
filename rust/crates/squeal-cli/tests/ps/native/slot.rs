//! 032-1127. No pre-seeded queue: the first publication must reach ps.
use super::*;
use squeal_presence::host::pool::{Owner, take_permit};

#[test]
fn a_first_run_waiting_for_a_group_slot_is_pending_in_ps() {
    let (tmp, bin) = fixture();
    let home = tmp.path();
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/claude-code/dist");
    symlink(dist.join("cli/squeal.mjs"), home.join("runner-host.mjs")).unwrap();
    fs::create_dir_all(home.join(".config/squeal")).unwrap();
    fs::write(
        home.join(".config/squeal/config.json"),
        r#"{"capacity":{"groupSlotScope":"user"}}"#,
    )
    .unwrap();
    let (server, scratch) = native(home, &bin, "--serve-live");
    let root = scratch.common_dir().parent().unwrap();
    fs::write(root.join("squeal.config.json"),r#"{
      "baseline":{"onStart":"lookup-then-run-missing"},
      "checks":[{"name":"browser","runner":"nodeTest","tests":["**/x.test.cjs"],"at":"edit","limits":{"maxParallel":1}}],
      "nodeTest":[{"name":"app","include":["**/*.test.cjs"]}],"coverage":{"enabled":false}}"#).unwrap();
    fs::write(
        root.join("x.test.cjs"),
        "require('node:test')('pass',()=>{});",
    )
    .unwrap();
    let slot = take_permit(
        &home.join("run/squeal/group.browser.0.lock"),
        &Owner {
            pid: std::process::id(),
            worktree_id: "holder".into(),
        },
        &|| 1,
    )
    .unwrap()
    .unwrap();
    let start = run(command(home, root, &bin).arg("start"));
    assert!(start.status.success(), "{start:?}");
    let db = rusqlite::Connection::open(scratch.common_dir().join("squeal/store.sqlite")).unwrap();
    let limit = Instant::now() + Duration::from_secs(15);
    let waiting = "SELECT EXISTS(SELECT 1 FROM meta WHERE key LIKE 'group-tier:%'
                    AND json_extract(value,'$.browser.for')='slot')";
    while !db.query_row(waiting, [], |r| r.get::<_, bool>(0)).unwrap() {
        assert!(Instant::now() < limit, "{start:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
    let ps = snapshot(home, &bin);
    let row = daemon_row(&ps, scratch.common_dir(), &server);
    assert_eq!(number(&row["work"]["pending"]), 1., "{row:?}");
    let text = run(command(home, root, &bin).args(["ps", "--repo"]));
    assert!(
        String::from_utf8_lossy(&text.stdout).contains("1 pending (waiting for group slot)"),
        "{text:?}"
    );
    drop(slot);
    let limit = Instant::now() + Duration::from_secs(30);
    let pass = "SELECT EXISTS(SELECT 1 FROM results WHERE outcome='pass')";
    while !db.query_row(pass, [], |r| r.get::<_, bool>(0)).unwrap() {
        assert!(Instant::now() < limit, "file never finished");
        std::thread::sleep(Duration::from_millis(20));
    }
    let ps = snapshot(home, &bin);
    let row = daemon_row(&ps, scratch.common_dir(), &server);
    assert_eq!(number(&row["work"]["pending"]), 0.);
}
