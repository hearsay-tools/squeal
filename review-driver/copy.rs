use std::{env, path::PathBuf};
use squeal_worktree::WorktreeEnv;
use squeal_remote::{provider::SshTarget, providers::bootstrap::{ensure_git_tree, local_git_state, remote_git_state}};
fn main() {
    if let Some(cache)=env::args().nth(1) {
        print!("{}",squeal_remote::connect::repository_tree_dir(&cache,"fixture"));
        return;
    }
    let tmp = PathBuf::from(env::var_os("TMPDIR").unwrap());
    let root = env::current_dir().unwrap();
    let e = WorktreeEnv::new(root, tmp.clone(), tmp.clone(), env::var_os("GIT").unwrap().into(), None, env::vars_os().collect()).unwrap();
    let t = SshTarget {destination:"fixture".into(), args:vec![], ssh:Some(tmp.join("driver/transport")),env:None};
    let path = env::var("TREE").or_else(|_|env::var("OUT")).unwrap();
    let want = local_git_state(&e,None).unwrap().unwrap();
    let got = ensure_git_tree(&e,&t,&path,Default::default(),None);
    if env::var_os("CUT").is_some() {
        println!("aborted: {:?}",got);
        assert!(got.is_err());
        return;
    }
    let got=got.unwrap();
    println!("{}: {:?}",env::var("LABEL").unwrap(), got);
    assert_eq!(got.state(), Some(&want));
    assert_eq!(remote_git_state(&e,&t,&path,Default::default(),None).unwrap().as_ref(),Some(&want));
}
