use squeal_daemon::registration::evidence::{Evidence, File};

pub fn snapshot_data(worktree: &str, files: Vec<File>) -> Evidence {
    let mut e = Evidence::new(
        worktree,
        "reg",
        squeal_policy::LoadedPolicy::defaults().into(),
        1,
    );
    e.fresh = true;
    e.ready = true;
    e.omitted = Some(0);
    e.growth = Some(0);
    e.files = files;
    e
}
