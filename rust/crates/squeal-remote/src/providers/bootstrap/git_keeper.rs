use super::{BootstrapDeadlines, GitState, GitTree, ensure_git_tree, local_git_state};
use crate::{
    connect::tree_dir,
    provider::{RemotePlaces, SshTarget},
    providers::config::owned_env,
};
use squeal_worktree::WorktreeEnv;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct GitPlace {
    pub tree: String,
    pub env: WorktreeEnv,
    pub deadlines: BootstrapDeadlines,
}
pub fn git_place(
    places: &RemotePlaces,
    env: &WorktreeEnv,
    deadlines: BootstrapDeadlines,
) -> GitPlace {
    GitPlace {
        tree: tree_dir(places, env.root()),
        env: owned_env(env),
        deadlines,
    }
}
pub struct GitKeeper {
    place: GitPlace,
    found: Option<String>,
    here: Option<String>,
}
pub fn git_keeper(place: GitPlace, reached: Option<&GitState>) -> GitKeeper {
    let found = reached.map(|s| s.key.clone());
    GitKeeper {
        place,
        here: found.clone(),
        found,
    }
}
impl GitKeeper {
    pub fn current(&self) -> bool {
        self.found.is_some() && self.here == self.found
    }
    /// A mutable receiver serializes updates. The caller supplies its logger
    /// on the stack; borrowed MachineRequest callbacks cannot outlive acquire.
    pub fn sync(
        &mut self,
        ssh: Option<&SshTarget>,
        cancel: Option<&AtomicBool>,
        log: &dyn Fn(&str),
    ) -> bool {
        let place = &self.place;
        self.here = local_git_state(&place.env, cancel)
            .ok()
            .flatten()
            .map(|s| s.key);
        let Some(ssh) = ssh else {
            return self.current();
        };
        if self.here.is_none()
            || self.current()
            || cancel.is_some_and(|c| c.load(Ordering::Acquire))
        {
            return self.current();
        }
        let host = &ssh.destination;
        match ensure_git_tree(&place.env, ssh, &place.tree, place.deadlines, cancel) {
            Ok(got) => {
                self.found = got.state().map(|s| s.key.clone());
                match got {
                    GitTree::Sent { commit, .. } => {
                        log(&format!("{host}: git history brought to {commit}"))
                    }
                    GitTree::None { why } => log(&format!("{host}: no git history ({why})")),
                    _ => (),
                }
            }
            Err(e) => {
                self.found = None;
                log(&format!("{host}: git history not brought current: {e}"));
            }
        }
        self.current()
    }
}
