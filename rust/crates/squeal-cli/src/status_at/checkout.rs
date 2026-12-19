//! The clone process serves both registrations. A detached lease owns just
//! the checkout: `stop --at` can retire it without killing the shared pid.
use super::*;
use crate::{code_gate::deadline, lifecycle::store, run::live::Live};
use queue::Queue;
use squeal_daemon::scratch::Scratch;
use squeal_keys::digest::sha256_text;
use squeal_presence::host;
use squeal_ps::model::checkouts::identity::{CommitIdentity, commit_identity};
use std::{
    env, fs,
    io::{self, Write},
    os::unix::{
        fs::{DirBuilderExt, MetadataExt},
        process::CommandExt,
    },
    process::{self, Command, Stdio},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn fingerprint(c: &Call) -> String {
    let config = git(
        &c.root,
        &["show", &format!("{}:squeal.config.json", c.commit)],
    )
    .ok()
    .and_then(|s| squeal_json::parse(&s).ok())
    .unwrap_or(Value::Null);
    let vars: Vec<_> = sorted_unique(strings(&config["env"]["allowlist"]))
        .into_iter()
        .filter_map(|k| env::var(&k).ok().map(|v| vec![k, v]))
        .collect();
    let id = squeal_hosts::identity::NativeIdentity::current();
    let node = Command::new("node")
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_else(|| id.node_version.into());
    let env = object! {"node"=>node,"platform"=>id.platform,"arch"=>id.arch,"env"=>vars};
    sha256_text(&squeal_json::to_string(&env))[..16].into()
}
fn lease(pid: u32) -> Value {
    let start = host::read_proc_stat(&pid.to_string())
        .ok()
        .flatten()
        .map(|s| s.start_time);
    object! {"pid"=>i64::from(pid),"startTime"=>start,"pidNamespace"=>host::pid_namespace()}
}
fn lock(c: &Call) -> Result<rusqlite::Connection> {
    store::lock(
        &c.common.join("squeal/checkouts.lock"),
        true,
        Duration::from_secs(5),
    )
}
fn write(path: &Path, v: &Value) -> io::Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(squeal_json::to_string(v).as_bytes())?;
    tmp.persist(path)?;
    Ok(())
}
fn private(p: &Path) -> bool {
    p.symlink_metadata()
        .is_ok_and(|m| m.is_dir() && m.mode() & 0o022 == 0 && m.uid() == host::uid())
}
fn folder(c: &Call, fp: &str) -> PathBuf {
    c.common
        .join("squeal/checkouts")
        .join(format!("commit-{}-{fp}", c.commit))
}
fn identity(c: &Call, dir: &Path) -> Result<CommitIdentity> {
    let tree = dir.join("tree");
    if private(dir)
        && private(&dir.join("run"))
        && let Some(id) = commit_identity(tree.to_str().ok_or("invalid tree")?)
        && Path::new(&id.tree) == tree
        && id.marker.common_dir == c.common.to_string_lossy().as_ref()
        && id.marker.commit == c.commit.as_str()
        && id.marker.daemon.is_some()
    {
        return Ok(id);
    }
    Err("cannot verify the commit checkout's identity".into())
}
fn create(c: &Call, dir: &Path, fp: &str) -> Result<()> {
    fs::DirBuilder::new().mode(0o700).create(dir)?;
    let tree = dir.join("tree");
    let path = tree.to_str().ok_or("invalid tree")?;
    let mut added = false;
    let mut start = || -> Result<()> {
        fs::DirBuilder::new().mode(0o700).create(dir.join("run"))?;
        git(
            &c.root,
            &[
                "-c",
                "core.hooksPath=/dev/null",
                "worktree",
                "add",
                "--quiet",
                "--detach",
                "--lock",
                "--reason",
                "squeal",
                "--",
                path,
                &c.commit,
            ],
        )?;
        added = true;
        let mut cmd = Command::new(env::current_exe()?);
        cmd.env_clear()
            .envs(keyed::vars())
            .current_dir(&c.root)
            .args(["status", "--commit-lease", "--at", &c.commit, "--run"])
            .args(&c.paths)
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if c.args.all {
            cmd.arg("--all-missing");
        }
        let child = cmd.spawn()?;
        let marker = object! {"v"=>1,"owner"=>lease(process::id()),"daemon"=>lease(child.id()),"commit"=>&c.commit,"commonDir"=>c.common.to_string_lossy().as_ref(),"createdAt"=>SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as i64,"fingerprint"=>fp};
        write(&dir.join("marker.json"), &marker)?;
        identity(c, dir)?;
        Ok(())
    };
    if let Err(e) = start() {
        if added {
            remove_tree(c, path)?;
        }
        if dir.join("marker.json").exists() {
            fs::remove_file(dir.join("marker.json"))?;
        }
        fs::remove_dir(dir.join("run"))?;
        fs::remove_dir(dir)?;
        return Err(e);
    }
    Ok(())
}
fn remove_tree(c: &Call, path: &str) -> Result<()> {
    git(
        &c.root,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "worktree",
            "remove",
            "--force",
            "--force",
            "--",
            path,
        ],
    )?;
    Ok(())
}
pub(super) fn open(c: &Call) -> Result<Option<(CommitIdentity, bool)>> {
    let fp = fingerprint(c);
    let dir = folder(c, &fp);
    let base = dir.parent().unwrap();
    if !c.args.run && !dir.try_exists()? {
        return Ok(None);
    }
    let _guard = if c.args.run {
        Scratch::ensure_live(&c.root)?;
        let guard = lock(c)?;
        if !base.try_exists()? {
            fs::DirBuilder::new().mode(0o700).create(base)?;
        }
        Some(guard)
    } else {
        None
    };
    if !private(base) {
        return Err("unsafe checkouts directory".into());
    }
    let fresh = !dir.try_exists()?;
    if fresh && c.args.run {
        create(c, &dir, &fp)?;
    }
    let id = identity(c, &dir)?;
    if git(Path::new(&id.tree), &["rev-parse", "--verify", "HEAD"])? != c.commit {
        return Err("commit checkout HEAD changed".into());
    }
    Ok(Some((id, fresh)))
}
fn setup(c: &Call, id: &CommitIdentity) -> Result<(Queue, Value)> {
    let tree = Path::new(&id.tree);
    let end = deadline(600);
    let (change, _) = keyed::prepare(c, tree, end)?;
    if let Some((path, by)) = change {
        return Ok((Queue::default(), object! {"changed"=>path,"by"=>by}));
    }
    let marker = tree.parent().unwrap().join("marker.json");
    let mut m = squeal_json::parse(&fs::read_to_string(&marker)?)?;
    set(&mut m, "installed", true);
    write(&marker, &m)?;
    let live = Live::connect(tree, end, true)?;
    live.wake()?;
    let mut q = Queue {
        tree: Some(id.tree.clone()),
        live: Some(live),
        ..Queue::default()
    };
    q.read(c, true)?;
    q.enqueue(c, None)?;
    let receipt = q.receipt();
    Ok((q, receipt))
}
fn owner(c: &Call) -> Result<()> {
    let dir = folder(c, &fingerprint(c));
    let id = {
        let _guard = lock(c)?;
        identity(c, &dir)?
    };
    if id.marker.daemon.as_ref().map(|p| p.pid) != Some(f64::from(process::id())) {
        return Err("not checkout owner".into());
    }
    let (queue, receipt) =
        setup(c, &id).unwrap_or_else(|e| (Queue::default(), object! {"problem"=>e.to_string()}));
    let run = dir.join("run");
    write(&run.join("initial"), &receipt)?;
    if let Some(mut live) = queue.live {
        let mut idle = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(250));
            live.end = deadline(5);
            let Ok(snapshot) = live.snapshot(false, false) else {
                break;
            };
            let o = &snapshot["observation"];
            if o["pending"].as_bool() == Some(true) || o["running"].as_bool() == Some(true) {
                idle = Instant::now();
            }
            if idle.elapsed() > Duration::from_secs(30) {
                break;
            }
        }
    } else {
        thread::sleep(Duration::from_secs(2));
    }
    let _guard = lock(c)?;
    let current = identity(c, &dir)?;
    if current.marker.daemon != id.marker.daemon {
        return Err("checkout changed owner".into());
    }
    // Stop only this registration. Never shut down the clone's other roots.
    let stop = Command::new(env::current_exe()?)
        .current_dir(&id.tree)
        .arg("stop")
        .status()?;
    if !stop.success() {
        return Err("checkout retirement failed".into());
    }
    if identity(c, &dir)? != current {
        return Err("checkout changed during retirement".into());
    }
    remove_tree(c, &id.tree)?;
    fs::remove_dir_all(run)?;
    fs::remove_file(dir.join("marker.json"))?;
    fs::remove_dir(dir)?;
    Ok(())
}
pub(super) fn serve(c: &Call) -> std::result::Result<(), String> {
    owner(c).map_err(|e| e.to_string())
}
pub(super) fn record(id: &CommitIdentity, q: &Queue) -> io::Result<()> {
    let mut kept = Queue::default();
    if let Some(old) = receipt(id, false) {
        kept.files
            .extend(list(&old["files"]).iter().filter_map(File::from_json));
        kept.asked
            .extend(list(&old["asked"]).iter().filter_map(File::from_json));
    }
    kept.files.extend(q.files.iter().cloned());
    kept.asked.extend(q.asked.iter().cloned());
    write(&Path::new(&id.folder).join("run/latest"), &kept.receipt())
}
pub(super) fn receipt(id: &CommitIdentity, first: bool) -> Option<Value> {
    let run = Path::new(&id.folder).join("run");
    let p = if !first && run.join("latest").exists() {
        run.join("latest")
    } else {
        run.join("initial")
    };
    squeal_json::parse(&fs::read_to_string(p).ok()?).ok()
}
