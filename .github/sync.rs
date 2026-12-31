use squeal_remote::{provider::SshTarget,providers::bootstrap::*};
use squeal_worktree::WorktreeEnv;
use std::{env,path::PathBuf};
fn main(){
 let a:Vec<_>=env::args().collect();
 let env=WorktreeEnv::new(PathBuf::from(&a[1]),PathBuf::from(&a[2]),PathBuf::from(&a[3]),PathBuf::from(&a[4]),None,[("PATH".into(),env::var_os("PATH").unwrap())].into()).unwrap();
 let ssh=SshTarget{destination:"fake".into(),ssh:Some(a[5].clone().into()),..Default::default()};
 let d=BOOTSTRAP_DEADLINES;
 let sent=ensure_git_tree(&env,&ssh,&a[6],d,None).unwrap();
 let local=local_git_state(&env,None).unwrap().unwrap();
 assert_eq!(sent.state(),Some(&local));
 assert_eq!(remote_git_state(&env,&ssh,&a[6],d,None).unwrap(),Some(local));
 println!("pack verified");
}
