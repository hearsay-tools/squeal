mod proxy;
mod tls;

use squeal_worktree::WorktreeEnv;
fn env(vars: &[(&str, &str)]) -> WorktreeEnv {
    let temp = std::env::temp_dir();
    WorktreeEnv::new(
        temp.clone(),
        temp.clone(),
        temp,
        "/usr/bin/git".into(),
        None,
        vars.iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect(),
    )
    .unwrap()
}
