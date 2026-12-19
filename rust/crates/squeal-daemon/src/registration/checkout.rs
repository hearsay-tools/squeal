//! Only a private installed lease can opt out of the editable registration.
//! Scratch already checked the linked root and its reciprocal git pointers.
use std::{fs, os::unix::fs::MetadataExt, path::Path};

pub(super) fn verified(common: &Path, root: &Path) -> bool {
    let Some(dir) = root.parent() else {
        return false;
    };
    if !root.ends_with("tree") || dir.parent() != Some(&common.join("squeal/checkouts")) {
        return false;
    }
    let private = |p: &Path| {
        p.symlink_metadata().is_ok_and(|m| {
            m.is_dir() && m.uid() == rustix::process::geteuid().as_raw() && m.mode() & 0o077 == 0
        })
    };
    let marker = dir.join("marker.json");
    if !private(dir)
        || !private(&dir.join("run"))
        || !marker.symlink_metadata().is_ok_and(|m| {
            m.is_file()
                && m.len() <= 16384
                && m.uid() == rustix::process::geteuid().as_raw()
                && m.mode() & 0o077 == 0
        })
    {
        return false;
    }
    let Some(m) = fs::read_to_string(marker)
        .ok()
        .and_then(|s| squeal_json::parse(&s).ok())
    else {
        return false;
    };
    let (Some(commit), Some(fp), Some(pid)) = (
        m["commit"].as_str(),
        m["fingerprint"].as_str(),
        m["daemon"]["pid"].as_i64(),
    ) else {
        return false;
    };
    m["v"] == 1
        && m["installed"].as_bool() == Some(true)
        && m["commonDir"].as_str() == common.to_str()
        && crate::primitives::git_oid(commit.as_bytes())
        && fp.len() == 16
        && fp.bytes().all(|b| b.is_ascii_hexdigit())
        && dir.ends_with(format!("commit-{commit}-{fp}"))
        && private(&dir.join(format!("run/native-{pid}")))
        && squeal_store::layout::git_dir_of(root)
            .ok()
            .flatten()
            .is_some_and(|git| {
                fs::read_to_string(git.join("HEAD")).is_ok_and(|s| s.trim() == commit)
                    && fs::read_to_string(git.join("locked")).is_ok_and(|s| s.trim() == "squeal")
            })
}
