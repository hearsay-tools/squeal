//! Pinned sessions keep their own copies. Cleanup is best effort; never
//! guess that a copy is unused if the process list cannot be read.
use super::{
    paths::{is_newer, is_version},
    store::read_current,
};
use std::{collections::BTreeSet, fs, path::Path, process::Command, time::Duration};

pub(super) fn pins(data: &Path) -> BTreeSet<String> {
    fs::read_dir(data.join("runtime/sessions"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != "json" {
                return None;
            }
            let v = squeal_json::parse(&fs::read_to_string(path).ok()?).ok()?;
            v["sessionId"].as_str()?;
            let version = v["version"].as_str()?;
            (v["schema"] == 1 && is_version(version)).then(|| version.to_owned())
        })
        .collect()
}

pub(super) fn clean_staging(data: &Path) {
    let Ok(entries) = fs::read_dir(data.join("runtime/staging")) else {
        return;
    };
    for entry in entries.flatten() {
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with("squeal-runtime-")
        {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

pub(super) fn prune(data: &Path, winner: &str) {
    let dir = data.join("versions");
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    let others: Vec<_> = entries
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|v| v != winner && is_version(v))
        .collect();
    if others.len() < 2 {
        return;
    }
    let Some(keep) = others
        .iter()
        .reduce(|a, b| if is_newer(b, a) { b } else { a })
    else {
        return;
    };
    let Ok(ps) = Command::new("ps").args(["-A", "-o", "args="]).output() else {
        return;
    };
    if !ps.status.success() {
        return;
    }
    let running = String::from_utf8_lossy(&ps.stdout);
    let pinned = pins(data);
    let Ok(current) = read_current(data) else {
        return;
    };
    for other in &others {
        if other == keep || pinned.contains(other) || current.as_ref() == Some(other) {
            continue;
        }
        let path = dir.join(other);
        if running.contains(&format!("{}/", path.display())) {
            continue;
        }
        let old = path
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age >= Duration::from_secs(86400));
        if old {
            let gone = dir.join(format!(".{other}.{}.gone", std::process::id()));
            if fs::rename(path, &gone).is_ok() {
                let _ = fs::remove_dir_all(gone);
            }
        }
    }
}
