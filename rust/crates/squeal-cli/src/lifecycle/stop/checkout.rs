//! 023 D7.7. A matching commit alone is not authority to delete a tree.
use super::{Duration, Instant, Io, Repo, Result, retire, store};
use crate::lifecycle::{git, stat};
use squeal_presence::host;
use squeal_ps::model::{
    checkouts::{
        CheckoutReads, cache_checkouts_root,
        identity::{CommitIdentity, commit_identity},
        list_checkouts,
        marker::{LeaseHost, ProcStat, lease_process_alive, owner_of},
    },
    containers::SignalRefusal,
};
use std::{collections::BTreeSet, fs, path::Path, thread};

pub(crate) fn checkout_reads<'a>(xdg: Option<&'a str>, ns: Option<&'a str>) -> CheckoutReads<'a> {
    CheckoutReads {
        xdg_cache_home: xdg,
        home_dir: &host::home_dir,
        compare: &str::cmp,
        host: LeaseHost {
            namespace: ns,
            stat: &|pid| {
                Ok(host::read_proc_stat(&squeal_json::number(pid))
                    .map_err(|_| ())?
                    .map(|p| ProcStat {
                        start_time: p.start_time,
                        state: p.state.into(),
                    }))
            },
            signal: &|pid| {
                if host::pid_runs(pid.into()) {
                    Ok(())
                } else {
                    Err(SignalRefusal::NoProcess)
                }
            },
        },
    }
}

pub(in crate::lifecycle) fn at(repo: &Repo, revision: &str, io: &mut Io<'_>) -> Result<u8> {
    let args = [
        "rev-parse",
        "--verify",
        "--end-of-options",
        &format!("{revision}^{{commit}}"),
    ];
    let out = git(repo).args(args).output()?;
    if !out.status.success() {
        writeln!(
            io.stderr,
            "squeal stop --at: {revision} names no commit here: squeal: git {} exited {} in {}: {}",
            args.join(" "),
            out.status.code().unwrap_or(1),
            repo.root.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        )?;
        return Ok(2);
    }
    let hash = std::str::from_utf8(&out.stdout)?.trim();
    let short = hash.get(..12).ok_or("invalid commit")?;
    let ns = host::pid_namespace();
    let xdg = (io.env)("XDG_CACHE_HOME");
    let reads = checkout_reads(xdg.as_deref(), ns.as_deref());
    let common = repo.common().to_string_lossy();
    let cache = Path::new(&cache_checkouts_root("", &reads))
        .join(squeal_store::layout::worktree_id_of_real_path(&common));
    let dirs = [cache, repo.dir.join("checkouts")].map(|p| p.to_string_lossy().into_owned());
    let mut found = false;
    let mut code = 0;
    for c in list_checkouts(&dirs, &reads)? {
        let Some(m) = c.marker else { continue };
        if m.fingerprint.is_none() || m.commit != hash || m.common_dir != common.as_ref() {
            continue;
        }
        found = true;
        let Some(item) = commit_identity(&c.tree).filter(|i| i.tree == c.tree && i.marker == m)
        else {
            writeln!(
                io.stdout,
                "The commit worktree at {short} is still there: {}",
                c.tree
            )?;
            code = 1;
            continue;
        };
        request_lease_stop(repo, &item)?;
        let stopped = retire(&Repo::resolve(c.tree.clone().into())?, io, false, |_, _| {})?;
        let end = Instant::now() + Duration::from_secs(30);
        if let Some(daemon) = &m.daemon {
            // Its last runs are stored now: the lease proves them and ends (032-1058).
            let run = Path::new(&item.folder).join("run");
            let _ = fs::create_dir(run.join(format!("native-{}/retired", daemon.pid)));
            while lease_process_alive(daemon, &reads.host) == Some(true) {
                if Instant::now() >= end {
                    return Err(format!(
                        "the commit daemon at {short}, pid {}, is still running after 30 s",
                        daemon.pid
                    )
                    .into());
                }
                thread::sleep(Duration::from_millis(5));
            }
        }
        if stat(Path::new(&c.tree))?.is_some() {
            remove(repo, &item, &reads.host)?;
        }
        let what = if stopped {
            "Commit daemon stopped"
        } else {
            "No commit daemon ran"
        };
        writeln!(io.stdout, "{what} at {short}; removed {}", c.tree)?;
    }
    if !found {
        writeln!(io.stdout, "No commit worktree at {short}")?;
    }
    Ok(code)
}
fn remove(repo: &Repo, item: &CommitIdentity, host: &LeaseHost<'_>) -> Result<()> {
    fs::create_dir_all(&repo.dir)?;
    let _guard = store::lock(
        &repo.dir.join("checkouts.lock"),
        true,
        Duration::from_secs(5),
    )?;
    // A concurrent place waiter can sweep this dead owner between the
    // outer existence check and this lock. Never touch a replacement.
    if stat(Path::new(&item.folder))?.is_none() {
        return Ok(());
    }
    remove_locked(repo, item, host)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DeadRetire {
    Retired,
    Retiring,
}

/// Only for native registrations under the caller's checkouts.lock. Never
/// stop the clone process or a replacement for the dead checkout.
pub(crate) fn retire_dead(
    root: &Path,
    item: &CommitIdentity,
    host: &LeaseHost<'_>,
    end: Instant,
    attempted: &mut BTreeSet<String>,
) -> Result<DeadRetire> {
    let repo = Repo::resolve(root.into())?;
    if Path::new(&item.folder).parent() != Some(&repo.dir.join("checkouts"))
        || item.marker.common_dir != repo.common().to_string_lossy().as_ref()
    {
        return Err("foreign checkout".into());
    }
    verify_dead(item, host)?;
    let tree = Repo::resolve(item.tree.clone().into())?;
    let bound = end.min(Instant::now() + Duration::from_secs(30));
    if !super::native::retire_nonblocking(&tree, bound, attempted)? {
        return Ok(DeadRetire::Retiring);
    }
    remove_locked(&repo, item, host)?;
    Ok(DeadRetire::Retired)
}
fn remove_locked(repo: &Repo, item: &CommitIdentity, host: &LeaseHost<'_>) -> Result<()> {
    verify_dead(item, host)?;
    let folder = Path::new(&item.folder);
    let out = git(repo)
        .args(["worktree", "remove", "--force", "--force", "--", &item.tree])
        .output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    if stat(&folder.join("run"))?.is_some() {
        fs::remove_dir_all(folder.join("run"))?;
    }
    fs::remove_file(folder.join("marker.json"))?;
    fs::remove_dir(folder)?;
    Ok(())
}

// A native commit lease owns setup before there is a registration to
// retire. Address that lease only, never the shared clone daemon's pid.
fn request_lease_stop(repo: &Repo, item: &CommitIdentity) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    let Some(daemon) = &item.marker.daemon else {
        return Ok(());
    };
    let folder = Path::new(&item.folder);
    if folder.parent() != Some(&repo.dir.join("checkouts")) {
        return Ok(());
    }
    let run = folder.join("run");
    let _guard = store::lock(
        &repo.dir.join("checkouts.lock"),
        true,
        Duration::from_secs(5),
    )?;
    let private = |path: &Path| {
        path.symlink_metadata()
            .is_ok_and(|m| m.is_dir() && m.uid() == host::uid() && m.mode() & 0o077 == 0)
    };
    if !private(folder) || !private(&run) || commit_identity(&item.tree).as_ref() != Some(item) {
        return Ok(());
    }
    let native = run.join(format!("native-{}", daemon.pid));
    if !private(&native) {
        return Ok(());
    }
    match fs::create_dir(native.join("stop")) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e.into()),
    }
}

fn verify_dead(item: &CommitIdentity, host: &LeaseHost<'_>) -> Result<()> {
    if commit_identity(&item.tree).as_ref() != Some(item)
        || lease_process_alive(owner_of(&item.marker), host) != Some(false)
    {
        return Err(format!("kept {}: owner is live or changed", item.tree).into());
    }
    let folder = Path::new(&item.folder);
    for entry in fs::read_dir(folder)? {
        let e = entry?;
        match e.file_name().to_str() {
            Some("tree" | "run") if e.file_type()?.is_dir() => (),
            Some("marker.json") if e.file_type()?.is_file() => (),
            _ => return Err(format!("kept {}: unknown checkout contents", item.folder).into()),
        }
    }
    Ok(())
}
