//! Probe: copies worktrees to fresh "machines" at once. HOME TREE...
use squeal_remote::{provider::SshTarget, providers::bootstrap::*};
use squeal_worktree::WorktreeEnv;
use std::{path::PathBuf, time::Instant};
fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let home = PathBuf::from(&args[0]);
    let start = Instant::now();
    std::thread::scope(|s| {
        for tree in &args[1..] {
            let home = &home;
            s.spawn(move || {
                let vars = [
                    ("PATH".into(), std::env::var_os("PATH").unwrap()),
                    ("HOME".into(), home.into()),
                ];
                let env = WorktreeEnv::new(
                    home.join(tree),
                    home.into(),
                    home.into(),
                    home.join("git"),
                    None,
                    vars.into(),
                )
                .unwrap();
                let ssh = SshTarget {
                    destination: "user@guest".into(),
                    ssh: Some(home.join("ssh")),
                    ..Default::default()
                };
                let machine = format!("machine-{tree}");
                let got = ensure_git_tree(&env, &ssh, &machine, BOOTSTRAP_DEADLINES, None).unwrap();
                assert_eq!(got.state(), local_git_state(&env, None).unwrap().as_ref());
                println!("  {tree} {:.1}s", start.elapsed().as_secs_f64());
            });
        }
    });
    println!("  all {:.1}s", start.elapsed().as_secs_f64());
}
