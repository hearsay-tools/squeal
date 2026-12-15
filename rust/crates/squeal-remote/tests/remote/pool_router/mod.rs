use squeal_remote::providers::{PROVIDER_KINDS, provider_of};

#[test]
fn built_ins_match_the_settings_and_keep_diagnostic_order() {
    assert_eq!(PROVIDER_KINDS, ["ssh", "command", "agent37", "proxmox"]);
    for &kind in PROVIDER_KINDS {
        assert_eq!(provider_of(kind).unwrap().traits().kind, kind);
    }
    assert!(provider_of("constructor").is_none());
}

use squeal_remote::{
    exec_host::MachineShare, machine_share::*, prune::registry_path, registry::Registry,
    settings::lane_of,
};
use squeal_worktree::WorktreeEnv;
use std::{path::Path, sync::Arc};

fn env(dir: &Path) -> Arc<WorktreeEnv> {
    Arc::new(
        WorktreeEnv::new(
            dir.into(),
            dir.into(),
            dir.into(),
            "/usr/bin/git".into(),
            None,
            [
                ("HOME".into(), dir.into()),
                ("PATH".into(), "/usr/bin:/bin".into()),
            ]
            .into(),
        )
        .unwrap(),
    )
}

fn options(dir: &Path, id: &str) -> ShareOptions {
    let lane = lane_of(&squeal_json::object! {"target"=>"build"})
        .unwrap()
        .0;
    ShareOptions::new(env(dir), lane, "repo", id, "v22")
}

#[test]
fn a_static_share_records_once_and_detaches_at_exit() {
    let d = tempfile::tempdir().unwrap();
    let path = registry_path(&env(d.path()));
    let share = share_machine(options(d.path(), "a")).unwrap();
    assert!(!share.awake());
    for _ in 0..2 {
        assert_eq!(share.reach().unwrap().machine_id, "build");
    }
    assert!(matches!(
        share.sleep().unwrap(),
        SleepOutcome::AlwaysOn { .. }
    ));
    share.release().unwrap();
    share.release().unwrap();
    assert!(share.reach().is_err());
    let rows = Registry::new(&path).read().machines;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].status,
        squeal_remote::provider::MachineStatus::Detached
    );
}
mod cloud;
mod command_exit;
mod lifecycle;

fn until(f: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !f() {
        assert!(
            std::time::Instant::now() < deadline,
            "condition did not become true"
        );
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
}
mod exec_exit;
mod handoff;
mod prune;
mod publication;
mod races;
mod routing;
