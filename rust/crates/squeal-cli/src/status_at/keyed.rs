//! Read-only comparison uses a private shared-object clone, not a linked worktree.
//! No key is accepted merely because a path or a commit matches an old run.
use super::*;
use crate::{
    code_gate::{
        Stop, cache, deadline,
        runner::{self, Vars},
    },
    proof::command::{GIT_ENV, install},
};
use squeal_ci::endpoints::{here, object_format};
use squeal_keys::{
    check_key::{TestFile, check_key},
    files::blob_hash,
};
use std::{env, fs, os::unix::ffi::OsStrExt};

pub(super) fn vars() -> Vars {
    env::vars_os()
        .filter(|(k, _)| !GIT_ENV.iter().any(|name| k == name))
        .collect()
}
/// Compare raw bytes, not `git diff`: clean filters can hide a changed input.
pub(super) fn changed(call: &Call, tree: &Path) -> Result<Option<String>, String> {
    let format = object_format(tree)?;
    for path in sorted_unique(call.blobs.keys().filter(|p| !p.ends_with('/'))) {
        let file = tree.join(&path);
        let hash = match file.symlink_metadata() {
            Ok(m) if m.is_symlink() => fs::read_link(&file)
                .ok()
                .map(|p| blob_hash(p.as_os_str().as_bytes(), format)),
            Ok(m) if m.is_file() => here(tree, &path, format)?.0,
            _ => None,
        };
        if hash.as_ref() != call.blobs.get(&path) {
            return Ok(Some(path));
        }
    }
    Ok(None)
}
pub(super) fn prepare(
    call: &Call,
    tree: &Path,
    end: Instant,
) -> Result<(Option<CheckoutChange>, i64), String> {
    let start = Instant::now();
    let before = changed(call, tree)?;
    let t = start.elapsed();
    install(tree, &vars(), end).map_err(|e| format!("install: {}", e.message()))?;
    let start = Instant::now();
    let after = changed(call, tree)?;
    let changed = before
        .map(|s| (s, "git"))
        .or_else(|| after.map(|s| (s, "install")));
    Ok((changed, (start.elapsed() + t).as_millis() as i64))
}
fn read(
    call: &Call,
    root: &Path,
    at: bool,
    end: Instant,
    late: Option<&HashSet<File>>,
) -> Result<Side, Stop> {
    let mut side = Side::default();
    let format = object_format(root)?;
    let mut tracked = None;
    let mut inputs = at
        .then(|| inputs::Inputs::new(call, root, end))
        .transpose()?;
    for mut runner in runner::open(root, &vars(), end, None)? {
        let files = runner.files.clone();
        let filter = call
            .paths
            .iter()
            .all(|p| !root.join(p).exists() || files.iter().any(|f| selects(p, &f.path)));
        if at && !call.changed.is_empty() {
            let affected = runner
                .host
                .affected(&call.changed, Stop::left(end)?)?
                .wait()?;
            side.affected.extend(affected.direct);
            side.affected.extend(affected.transitive);
        }
        for file in files {
            if let Some(refs) = late {
                if !refs.contains(&file) {
                    continue;
                }
            } else if !call.paths.is_empty()
                && filter
                && !call.paths.iter().any(|p| selects(p, &file.path))
            {
                continue;
            }
            let closure = runner.closure(&file)?;
            let mut loads = closure.paths.clone();
            loads.push(file.path.clone());
            loads.extend(cache::observed(&call.root, &file).ok_or("cannot read observed inputs")?);
            let rules = cache::declared(&runner.policy["inputs"], &file.path);
            let matches = |p: &String| rules.iter().any(|m| m.matches(p));
            if !rules.is_empty() {
                let names = tracked.get_or_insert_with(|| {
                    names(
                        root,
                        &[
                            "ls-files",
                            "--cached",
                            "--others",
                            "--exclude-standard",
                            "-z",
                        ],
                    )
                });
                loads.extend(
                    names
                        .as_ref()
                        .map_err(Clone::clone)?
                        .iter()
                        .filter(|p| matches(p))
                        .cloned(),
                );
            }
            loads.retain(|p| !p.split('/').any(|s| s == "node_modules"));
            let loads = sorted_unique(loads);
            side.pick(call, &file, &loads);
            if let Some(check) = &mut inputs
                && check.needs(&loads)?.is_some()
            {
                side.refused.insert(file.path.clone());
            }
            if call.changed.contains(&file.path) || call.changed.iter().any(matches) {
                side.affected.insert(file.clone());
            }
            let Some((_, hash, deps)) = cache::environment(&runner, &closure, true) else {
                side.states.insert(file, undetermined("no runner keyed it"));
                continue;
            };
            let mut hashes = HashMap::new();
            for path in &loads {
                hashes.insert(path.as_str(), here(root, path, format)?.0);
            }
            let key = check_key(
                &hash,
                TestFile {
                    project: &file.project,
                    path: &file.path,
                },
                &loads,
                |p| hashes[p].clone(),
                &deps,
            );
            side.states
                .insert(file, object! {"state"=>"no result","key"=>key});
        }
        runner.close();
    }
    side.results(call, None)?;
    if at {
        checkout::guard_stored(call, &mut side);
    }
    Ok(side)
}
pub(super) fn compare(call: &Call) -> Result<Comparison, String> {
    let end = deadline(600);
    let mut sides = match active::now(call, crate::code_gate::deadline(5)) {
        Ok(q) => Comparison::new(q.side, object! {"kind"=>"daemon","revision"=>q.revision}),
        Err(_) => Comparison::new(
            read(call, &call.root, false, end, None).map_err(Stop::message)?,
            object! {"kind"=>"stored"},
        ),
    };
    if !call.paths.is_empty()
        && !call
            .blobs
            .keys()
            .any(|p| call.paths.iter().any(|d| selects(d, p)))
    {
        return Ok(sides);
    }
    let start = Instant::now();
    let mut checkout = || -> Result<(), String> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let tree = dir.path().join("tree");
        git(
            &call.root,
            &[
                "clone",
                "--quiet",
                "--shared",
                "--no-checkout",
                "--",
                call.root.to_str().ok_or("invalid worktree")?,
                tree.to_str().ok_or("invalid checkout")?,
            ],
        )?;
        git(
            &tree,
            &[
                "-c",
                "core.hooksPath=/dev/null",
                "checkout",
                "--quiet",
                "--detach",
                &call.commit,
            ],
        )?;
        let (change, checked) = prepare(call, &tree, end)?;
        sides.changed = change;
        sides.checked = Some(checked);
        sides.at = read(call, &tree, true, end, None).map_err(Stop::message)?;
        Ok(())
    };
    sides.failure = checkout().err();
    sides.checkout = Some(start.elapsed().as_millis() as i64);
    // A deleted source has no readers here, but the commit may name a
    // still-listed reader. Key only missing references, not the whole suite.
    let late: HashSet<_> = sides
        .at
        .selected
        .iter()
        .filter(|f| !sides.now.states.contains_key(*f) && call.root.join(&f.path).exists())
        .cloned()
        .collect();
    if !late.is_empty() {
        let current = read(call, &call.root, false, end, Some(&late)).map_err(Stop::message)?;
        sides.now.states.extend(current.states);
        if sides.source["kind"] == "daemon" {
            set(&mut sides.source, "late", late.len() as i64);
        }
    }
    Ok(sides)
}
