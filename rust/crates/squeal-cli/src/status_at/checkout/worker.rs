//! The detached owner is the only process that installs or reaps this checkout.
use super::*;
use squeal_remote::tree_install::install_command;

fn stopping(dir: &Path) -> bool {
    dir.join(format!("run/native-{}/stop", process::id()))
        .exists()
}
// Drop of GroupProcess kills and joins the entire installer group on
// timeout or stop. The caller's wait never owns that group.
fn install(tree: &Path, dir: &Path) -> Result<()> {
    if stopping(dir) {
        return Err("commit daemon stopped".into());
    }
    let manifest = fs::read_to_string(tree.join("package.json"))
        .ok()
        .and_then(|s| squeal_json::parse(&s).ok())
        .unwrap_or(Value::Null);
    let line = install_command(tree, &manifest)?;
    let mut args = line.split_ascii_whitespace();
    let mut cmd = Command::new(args.next().ok_or("missing install command")?);
    cmd.current_dir(tree)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = squeal_hosts::process::group::spawn_stdio(&mut cmd)?;
    let end = deadline(300);
    loop {
        if stopping(dir) {
            return Err("commit daemon stopped".into());
        }
        if let Some(status) = child.try_wait() {
            return match status.code {
                Some(0) => Ok(()),
                Some(n) => Err(format!("install: {line}: exit {n}").into()),
                None => Err(format!("install: {line}: terminated").into()),
            };
        }
        if Instant::now() >= end {
            return Err(format!("install: {line}: timed out after 300 s").into());
        }
        thread::sleep(Duration::from_millis(25));
    }
}
fn setup(c: &Call, id: &CommitIdentity) -> Result<(Queue, Value)> {
    let tree = Path::new(&id.tree);
    let dir = Path::new(&id.folder);
    let before = keyed::changed(c, tree)?;
    install(tree, dir)?;
    let after = keyed::changed(c, tree)?;
    let change = before
        .map(|s| (s, "git"))
        .or_else(|| after.map(|s| (s, "install")));
    if let Some((path, by)) = change {
        return Ok((Queue::default(), object! {"changed"=>path,"by"=>by}));
    }
    // Serialize the transition from setup to a registration with stop's
    // lease request. It must see either the installer or a live root.
    let guard = lock(c)?;
    if stopping(dir) || identity(c, dir)? != *id {
        return Err("checkout stopped or changed".into());
    }
    let marker = dir.join("marker.json");
    let mut m = squeal_json::parse(&fs::read_to_string(&marker)?)?;
    set(&mut m, "installed", true);
    write(&marker, &m)?;
    let live = Live::connect(tree, deadline(10), true)?;
    drop(guard);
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
pub(super) fn owner(c: &Call) -> Result<()> {
    Scratch::open_live(&c.root)?;
    let dir = folder(c, &fingerprint(c));
    let id = {
        // The parent still holds this lock while publishing our private directory.
        let _guard = lock(c)?;
        if !private(dir.parent().unwrap())
            || !private(&dir.join(format!("run/native-{}", process::id())))
        {
            return Err("no matching lease".into());
        }
        identity(c, &dir)?
    };
    if id.marker.daemon.as_ref().map(|p| p.pid) != Some(f64::from(process::id())) {
        return Err("not checkout owner".into());
    }
    let (queue, receipt) =
        setup(c, &id).unwrap_or_else(|e| (Queue::default(), object! {"problem"=>e.to_string()}));
    let run = dir.join("run");
    let recorded = {
        let _guard = lock(c)?;
        if stopping(&dir) || identity(c, &dir)?.marker.daemon != id.marker.daemon {
            return Ok(());
        }
        write(&run.join("initial"), &receipt)
    };
    if recorded.is_ok()
        && let Some(mut live) = queue.live
    {
        let mut idle = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(250));
            if stopping(&dir) {
                return Ok(());
            }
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
    if stopping(&dir) {
        return Ok(());
    }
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
    Ok(recorded?)
}
