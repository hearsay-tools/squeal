//! Spec 026 D16.4 and 030 D4. Publish the claim only after the sweep and
//! its record update succeed. A crash leaves either `taking` or `dirty`.
use super::{
    lock::{locked, nonce},
    sweep::{self, state},
};
use crate::package_manager::read_json;
use squeal_json::{JsString, Value, object, to_string};
use std::{collections::HashSet, fs, io, path::Path};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TreeOwner {
    pub worktree_id: JsString,
    pub sole: bool,
}
impl TreeOwner {
    pub fn json(&self) -> Value {
        if self.sole {
            object! {"worktreeId"=>&self.worktree_id,"sole"=>true}
        } else {
            object! {"worktreeId"=>&self.worktree_id}
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TreeHold {
    pub worktree_id: JsString,
    pub mark: JsString,
}
#[derive(Debug)]
pub struct HandOver {
    pub switched: bool,
    pub cleaned: bool,
    pub deleted: usize,
    pub hold: TreeHold,
}

pub fn read_owner(at: &Path) -> Option<JsString> {
    read_json(at)["worktreeId"]
        .as_js_str()
        .filter(|s| !s.is_empty())
        .cloned()
}
pub fn holds(root: &Path, hold: &TreeHold) -> bool {
    let Ok(state) = state(root) else { return false };
    let record = read_json(&state.join("owner.json"));
    !hold.worktree_id.is_empty()
        && !hold.mark.is_empty()
        && record["worktreeId"].as_js_str() == Some(&hold.worktree_id)
        && record["mark"].as_js_str() == Some(&hold.mark)
}
fn record(at: &Path, value: Value) -> io::Result<()> {
    let next = at.with_added_extension(format!("{}.{}.squeal-part", std::process::id(), nonce()));
    fs::write(&next, format!("{}\n", to_string(&value)))?;
    fs::rename(next, at)
}
fn finish(at: &Path, hold: &TreeHold) -> io::Result<()> {
    record(
        at,
        object! {"worktreeId"=>&hold.worktree_id,"mark"=>&hold.mark},
    )
}

pub fn hand_over(
    root: &Path,
    owner: &TreeOwner,
    given: &HashSet<JsString>,
    live: impl FnMut(&str) -> bool,
    settle: impl FnOnce(&HandOver) -> io::Result<()>,
) -> io::Result<HandOver> {
    let state = state(root)?;
    let _guard = locked(&state.join("owner.lock"))?;
    let at = state.join("owner.json");
    let before = read_json(&at);
    let previous = before["worktreeId"].as_js_str();
    let same = previous.is_some_and(|id| !id.is_empty() && id == &owner.worktree_id);
    let switched = !same && previous.is_some();
    let cleaned = same && before["dirty"].as_bool() == Some(true);
    let mark = before["mark"].as_js_str().filter(|s| same && !s.is_empty());
    let hold = TreeHold {
        worktree_id: owner.worktree_id.clone(),
        mark: mark.cloned().unwrap_or_else(|| nonce().into()),
    };
    let mut result = HandOver {
        switched,
        cleaned,
        deleted: 0,
        hold,
    };
    if mark.is_some() && !cleaned {
        return Ok(result);
    }
    if switched {
        record(
            &at,
            object! {"worktreeId"=>"","taking"=>&owner.worktree_id,"mark"=>&result.hold.mark},
        )?;
    }
    if !same && owner.sole {
        sweep::other_trees(state)?;
    }
    if switched || cleaned {
        result.deleted = sweep::leftovers(root, given, switched)?;
        if switched {
            sweep::runs(state, live)?;
        }
        settle(&result)?;
    }
    finish(&at, &result.hold)?;
    Ok(result)
}

pub fn mark_dirty(root: &Path, hold: &TreeHold) -> io::Result<bool> {
    let state = state(root)?;
    let _guard = locked(&state.join("owner.lock"))?;
    if !holds(root, hold) {
        return Ok(false);
    }
    record(
        &state.join("owner.json"),
        object! {"worktreeId"=>&hold.worktree_id,"mark"=>&hold.mark,"dirty"=>true},
    )?;
    Ok(true)
}

/// Snapshot and settle both run under owner.lock. The snapshot may also
/// carry a merged record to settle, not just the names to retain.
pub fn sweep_dirty<T>(
    root: &Path,
    hold: &TreeHold,
    snapshot: impl FnOnce() -> (HashSet<JsString>, T),
    settle: impl FnOnce(T, &HashSet<JsString>) -> io::Result<()>,
) -> io::Result<Option<usize>> {
    let state = state(root)?;
    let _guard = locked(&state.join("owner.lock"))?;
    if !holds(root, hold) {
        return Ok(None);
    }
    let (names, shared) = snapshot();
    let deleted = sweep::leftovers(root, &names, false)?;
    settle(shared, &names)?;
    finish(&state.join("owner.json"), hold)?;
    Ok(Some(deleted))
}
