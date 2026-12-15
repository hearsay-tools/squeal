//! Host-side tree protocol. A lost hold ends this host, not just the call.
use super::{
    git::materialize_from_git,
    lock::host_runs,
    owner::{self, TreeHold, TreeOwner},
    read_entry,
    record::Files,
    sweep::state,
};
use crate::{
    package_manager::remove,
    tree_wire::{TreeAnswer, TreeEntry, TreeWrite, inside_root, tree_blob, unpack_files},
};
use squeal_json::{JsString, Object, Value};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::HashSet,
    fmt, io,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub enum HostError {
    HostEnds(JsString),
    Error(JsString),
}
impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HostEnds(s) | Self::Error(s) => s.fmt(f),
        }
    }
}
impl std::error::Error for HostError {}
impl From<io::Error> for HostError {
    fn from(e: io::Error) -> Self {
        Self::Error(e.to_string().into())
    }
}

pub struct TreeHost {
    pub(super) env: WorktreeEnv,
    pub(super) state: PathBuf,
    pub(super) files: Files,
    hold: Option<TreeHold>,
    pub(super) running: HashSet<PathBuf>,
}
impl TreeHost {
    pub fn new(env: WorktreeEnv) -> io::Result<Self> {
        let state = state(env.root())?.to_owned();
        let files = Files::load(&state).unwrap_or_default();
        Ok(Self {
            env,
            state,
            files,
            hold: None,
            running: HashSet::new(),
        })
    }
    pub fn root(&self) -> &Path {
        self.env.root()
    }
    pub fn held(&self) -> bool {
        self.hold
            .as_ref()
            .is_none_or(|h| owner::holds(self.root(), h))
    }
    fn taken(&self) -> HostError {
        let current = owner::read_owner(&self.state.join("owner.json"))
            .unwrap_or_else(|| "a hand-over in progress".into());
        let mut msg = JsString::from(
            "runner host: its tree was handed to another worktree since it attached (owner.json names ",
        );
        msg.push_js(&current);
        msg.push_str(")");
        HostError::HostEnds(msg)
    }
    pub(super) fn require_held(&self) -> Result<(), HostError> {
        if self.held() {
            Ok(())
        } else {
            Err(self.taken())
        }
    }
    fn require_owner(&self) -> Result<&TreeHold, HostError> {
        self.require_held()?;
        self.hold.as_ref().ok_or_else(|| {
            HostError::Error(
                "runner host: a squeal exec needs a tree attached with its owner".into(),
            )
        })
    }
    pub fn tree(
        &mut self,
        entries: &[TreeEntry],
        owner: Option<&TreeOwner>,
    ) -> Result<TreeAnswer, HostError> {
        let root = self.env.root();
        let state = &self.state;
        let given = entries.iter().map(|e| e.path.clone()).collect();
        if let Some(claim) = owner {
            let handed = owner::hand_over(root, claim, &given, host_runs, |swept| {
                self.files.merge(state);
                self.files.reconcile(root, &given);
                if swept.switched && swept.deleted > 0 {
                    remove(&state.join("installed.json"))?;
                }
                self.files.save(state)
            })?;
            self.hold = Some(handed.hold);
            // A sibling may have recovered a dirty crash after our construction.
            if !handed.switched
                && !handed.cleaned
                && let Some(saved) = Files::load(state)
            {
                self.files = saved;
            }
        }
        self.require_held()?;
        self.files.remove_omitted(root, &given)?;
        let need: Vec<_> = entries
            .iter()
            .filter(|e| {
                self.files.get(&e.path) != Some(*e)
                    || !e
                        .path
                        .as_str()
                        .is_some_and(|p| inside_root(p) && root.join(p).symlink_metadata().is_ok())
            })
            .cloned()
            .collect();
        let done = materialize_from_git(&self.env, &need, |entry, bytes| {
            self.files.write(root, entry, bytes)
        });
        self.files.save(state)?;
        Ok(TreeAnswer {
            missing: need
                .into_iter()
                .map(|e| e.path)
                .filter(|p| !done.contains(p))
                .collect(),
        })
    }
    pub fn write(&mut self, write: &TreeWrite) -> Result<(), HostError> {
        self.require_held()?;
        for (file, bytes) in unpack_files(write).map_err(|why| HostError::Error(why.into()))? {
            if file.entry.blob != tree_blob(&bytes).as_str() {
                let mut msg = JsString::from("runner host: the bytes of ");
                msg.push_js(&file.entry.path);
                msg.push_str(" do not match their blob id");
                return Err(HostError::Error(msg));
            }
            self.files.write(self.env.root(), &file.entry, &bytes)?;
        }
        for path in &write.removed {
            self.files.remove(self.env.root(), path)?;
        }
        self.files.save(&self.state)?;
        Ok(())
    }
    fn blob(&self, path: &JsString) -> Value {
        read_entry(self.root(), path)
            .map(|(entry, _)| entry.blob)
            .into()
    }
    pub fn blobs(&self, paths: &[JsString]) -> Object {
        paths.iter().map(|p| (p, self.blob(p))).collect()
    }
    pub fn differing(&self, expected: &Object) -> Vec<JsString> {
        expected
            .iter()
            .filter(|(p, blob)| &self.blob(p) != *blob)
            .map(|(p, _)| p.clone())
            .collect()
    }
    pub fn unsynced(&self, paths: &[JsString]) -> Vec<JsString> {
        let saved = Files::load(&self.state).unwrap_or_default();
        paths
            .iter()
            .filter(|p| self.files.get(p).is_none() && saved.get(p).is_none())
            .cloned()
            .collect()
    }
    pub fn unmade(&self, paths: &[JsString]) -> Vec<JsString> {
        paths
            .iter()
            .filter(|p| {
                !p.as_str().is_some_and(|name| {
                    inside_root(name)
                        && self
                            .root()
                            .join(name)
                            .symlink_metadata()
                            .is_ok_and(|m| m.is_file())
                })
            })
            .cloned()
            .collect()
    }
    pub fn mark_dirty(&self) -> Result<(), HostError> {
        if owner::mark_dirty(self.root(), self.require_owner()?)? {
            Ok(())
        } else {
            Err(self.taken())
        }
    }
    pub fn sweep_dirty(&mut self) -> Result<usize, HostError> {
        let hold = self.require_owner()?.clone();
        let state = &self.state;
        let root = self.env.root();
        let mut shared = self.files.clone();
        owner::sweep_dirty(
            root,
            &hold,
            || {
                shared.merge(state);
                (shared.paths().cloned().collect(), shared)
            },
            |mut shared, names| {
                shared.reconcile(root, names);
                self.files = shared;
                self.files.save(state)
            },
        )?
        .ok_or_else(|| self.taken())
    }
}
