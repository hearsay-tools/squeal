//! 023 D7.4. The clone lock serializes stop, reuse and creation. Hold the
//! machine places lock through marker publication as well, so two clones
//! cannot both take the last place. Neither lock spans the retry sleep.
use super::*;
use squeal_ps::model::checkouts::{
    cache_checkouts_root, cache_repository_dirs, list_checkouts,
    marker::{OwnerState, owner_state},
};

fn ceiling(configured: Option<i64>, live: usize, free: impl FnOnce() -> f64) -> usize {
    if let Some(n) = configured.filter(|n| *n > 0) {
        return n as usize;
    }
    (live + (free() / 2147483648.) as usize).max(1)
}
fn reserve(c: &Call, dir: &Path, fp: &str, end: Instant) -> Result<Option<String>> {
    let xdg = env::var("XDG_CACHE_HOME").ok();
    let ns = host::pid_namespace();
    let reads = crate::lifecycle::checkout_reads(xdg.as_deref(), ns.as_deref());
    let cache = cache_checkouts_root(&env::var("HOME").unwrap_or_default(), &reads);
    let places = Path::new(&cache).join("commit-places");
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&places)?;
    if !private(Path::new(&cache)) || !private(&places) {
        return Err("unsafe commit places directory".into());
    }
    let _machine = lock_until(&places.with_extension("lock"), end)?;
    let mut roots = cache_repository_dirs(&cache)?;
    roots.push(dir.parent().unwrap().to_string_lossy().into_owned());
    let mut live: std::collections::BTreeMap<_, _> = list_checkouts(&roots, &reads)?
        .into_iter()
        .filter(|l| {
            l.marker.as_ref().is_some_and(|m| m.fingerprint.is_some())
                && l.owner != OwnerState::Dead
        })
        .filter_map(|l| Some((l.folder, l.marker?.commit)))
        .collect();
    for entry in fs::read_dir(&places)? {
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type()?.is_file() || path.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let Some(row) = fs::read_to_string(&path)
            .ok()
            .and_then(|s| squeal_json::parse(&s).ok())
        else {
            continue;
        };
        let Some(folder) = row["folder"].as_str() else {
            continue;
        };
        if let Some(id) = commit_identity(&format!("{folder}/tree")) {
            if owner_state(&id.marker, &reads.host) != OwnerState::Dead {
                live.insert(id.folder, id.marker.commit);
            }
        } else if !Path::new(folder).try_exists()?
            && path
                .file_stem()
                .is_some_and(|name| name == &sha256_text(folder)[..16])
        {
            fs::remove_file(path)?;
        }
    }
    let policy = Value::Object(squeal_policy::load_policy(&c.root).policy);
    let limit = ceiling(
        policy["daemon"]["maxCommitDaemons"].as_i64(),
        live.len(),
        || {
            squeal_ps::host_source()
                .and_then(|s| s.host().mem_available)
                .unwrap_or_default()
        },
    );
    if live.len() >= limit {
        let commits = live
            .values()
            .map(|sha| sha.to_string().chars().take(12).collect::<String>())
            .collect::<Vec<_>>()
            .join(", ");
        return Ok(Some(format!(
            "waiting for a place: {} of {limit} commit worktrees live ({commits})",
            live.len()
        )));
    }
    let folder = dir.to_str().ok_or("invalid checkout path")?;
    let record = places.join(format!("{}.json", &sha256_text(folder)[..16]));
    write(&record, &object! {"v"=>1,"folder"=>folder})?;
    create(c, dir, fp)?;
    Ok(None)
}

pub(in crate::status_at) fn open(c: &Call) -> Result<Option<Ticket>> {
    let fp = fingerprint(c);
    let dir = folder(c, &fp);
    let base = dir.parent().unwrap();
    if !c.args.run && !dir.try_exists()? {
        return Ok(None);
    }
    if c.args.run {
        Scratch::ensure_live(&c.root)?;
    }
    let end = c
        .args
        .wait
        .and_then(|m| c.start.checked_add(Duration::from_millis(m)))
        .unwrap_or_else(|| deadline(i64::MAX));
    // A zero wait is still an ask. Serialize publication with the creator
    // (and other askers) without extending the wait for a free place.
    let admission = if c.args.wait == Some(0) && c.args.run {
        c.start + Duration::from_secs(10)
    } else {
        end
    };
    let mut attempted = std::collections::BTreeSet::new();
    loop {
        let guard = lock_until(&c.common.join("squeal/checkouts.lock"), admission)?;
        if !base.try_exists()? && c.args.run {
            fs::DirBuilder::new().mode(0o700).create(base)?;
        }
        if !private(base) {
            return Err("unsafe checkouts directory".into());
        }
        if c.args.run && sweep::sweep(c, base, admission, &mut attempted)? {
            drop(guard);
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "the call's wait ended while a stopped commit worktree was retiring",
                )
                .into());
            }
            thread::sleep(left.min(Duration::from_millis(50)));
            continue;
        }
        if !dir.try_exists()? {
            if !c.args.run {
                return Ok(None);
            }
            if let Some(wait) = reserve(c, &dir, &fp, admission)? {
                drop(guard);
                let left = end.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        format!("the call's wait ended before a commit worktree was free ({wait})"),
                    )
                    .into());
                }
                thread::sleep(left.min(Duration::from_millis(100)));
                continue;
            }
        }
        let id = identity(c, &dir)?;
        if git(Path::new(&id.tree), &["rev-parse", "--verify", "HEAD"])? != c.commit {
            return Err("commit checkout HEAD changed".into());
        }
        return Ok(Some(mailbox::admit(c, id)?));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_plus_free_memory_or_configured() {
        assert_eq!(ceiling(None, 0, || 0.), 1);
        assert_eq!(ceiling(None, 2, || 2147483647.), 2);
        assert_eq!(ceiling(None, 2, || 2147483648.), 3);
        assert_eq!(ceiling(Some(1), 2, || panic!()), 1);
    }
}
