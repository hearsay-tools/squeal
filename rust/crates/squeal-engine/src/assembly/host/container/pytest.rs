//! The reporter writes on the private log mount. A Docker exit alone never
//! proves a pytest file completed or assigns an error to a particular test.
use super::*;
use squeal_hosts::pytest::{
    Project,
    run::{BatchReport, RunReport, read_batch},
};
use squeal_wire::leftovers::Mark;
use std::{io::Read, sync::OnceLock, time::Instant};

pub(super) fn runtime(dir: &Path) -> io::Result<()> {
    fs::write(
        dir.join("squeal_pytest.py"),
        include_bytes!("../../../../../../../src/runners/pytest/runtime/squeal_pytest.py"),
    )?;
    fs::write(
        dir.join("sitecustomize.py"),
        include_bytes!("../../../../../../../src/runners/pytest/runtime/sitecustomize.py"),
    )
}

pub(super) fn command(tree: &WorktreeEnv, p: &Project) -> io::Result<String> {
    let Some(python) = &p.python else {
        return Ok("python".into());
    };
    // Absolute commands name a path in the image. Never stat it on the daemon.
    if Path::new(python).is_absolute() {
        return Ok(python.clone());
    }
    // Resolve parent components without following a venv interpreter symlink.
    let mut path = p.directory(tree)?;
    for component in Path::new(python).components() {
        match component {
            std::path::Component::ParentDir => {
                path.pop();
            }
            other => path.push(other),
        }
    }
    if !path.starts_with(tree.root()) {
        return Err(io::Error::other("python outside worktree"));
    }
    let path = if path.is_dir() {
        path.join("bin/python")
    } else {
        path
    };
    Ok(text(&path)?.into())
}

/// Where one container keeps the bytecode of its packages. A new container can
/// hold other packages with the same times and sizes: it starts without any.
fn kept_bytecode(dir: &Path, id: &str) -> io::Result<PathBuf> {
    let parent = dir.join("cache").join("bytecode");
    let own = parent.join(id);
    if !own.is_dir() {
        match fs::remove_dir_all(&parent) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => fs::create_dir_all(&own)?,
        }
    }
    Ok(own)
}

pub(super) fn run(
    tree: &WorktreeEnv,
    runner: &mut ContainerRunner<'_>,
    selection: &Selection,
    dir: &Path,
    logs: &Path,
    v: &Value,
    job: &Job,
) -> io::Result<Value> {
    let ready = &selection.ready;
    let p = python::project(v)?;
    let start = Instant::now();
    let mut batch = Batch::new(
        command(tree, &p)?,
        job.logs.join("out"),
        job.logs.join("err"),
        job.timeout,
    );
    batch.args = vec![
        "-I".into(),
        "-S".into(),
        "-c".into(),
        concat!(include_str!("probe.py"), include_str!("start.py")).into(),
        text(&p.cwd)?.into(),
        text(&dir.join("pytest"))?.into(),
        text(logs)?.into(),
        text(&kept_bytecode(dir, &ready.id)?)?.into(),
    ];
    let cwd = p.directory(tree)?;
    let root = Path::new(&ready.workdir);
    let config = squeal_hosts::pytest::environment::find_config(tree.root(), &cwd)?;
    let rootdir = config.as_ref().map_or(cwd.as_path(), |c| c.rootdir());
    let rootdir = root.join(
        rootdir
            .strip_prefix(tree.root())
            .map_err(io::Error::other)?,
    );
    batch.args.push(
        selection
            .pytest
            .as_ref()
            .map(|proof| proof.hash.clone())
            .ok_or_else(|| io::Error::other("missing selected Python proof"))?,
    );
    batch.args.push(
        config
            .as_ref()
            .map(|c| text(c.path.strip_prefix(tree.root()).map_err(io::Error::other)?))
            .transpose()?
            .unwrap_or_default()
            .into(),
    );
    batch.args.push("-c".into());
    if let Some(config) = config {
        batch.args.push(text(&config.path)?.into());
    } else {
        fs::File::create_new(logs.join("pytest.ini"))?;
        batch.args.extend([
            text(&logs.join("pytest.ini"))?.into(),
            format!("--rootdir={}", rootdir.display()),
            format!("--confcutdir={}", rootdir.display()),
        ]);
    }
    let slot = squeal_hosts::pytest::Slot::new(tree, 1).worktree;
    let overlay = graph::overlay(tree, &p);
    std::io::Write::write_all(
        &mut fs::File::create_new(logs.join("env"))?,
        squeal_json::to_string(&overlay).as_bytes(),
    )?;
    batch
        .slots
        .insert("SQUEAL_WORKTREE_SLOT".into(), slot.clone());
    if p.tox_parallel_env {
        batch.slots.insert("TOX_PARALLEL_ENV".into(), slot);
    }
    batch.args.extend(p.args);
    batch.args.extend([
        format!("--basetemp={}/base", logs.display()),
        "-o".into(),
        format!("cache_dir={}/cache", logs.display()),
    ]);
    batch.args.extend(["--maxfail=0".into(), "--".into()]);
    let files = job.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>();
    batch.args.extend(
        files
            .iter()
            .map(|f| squeal_hosts::pytest::batches::pytest_path(tree.root(), &cwd, f)),
    );
    batch.slots.insert("SQUEAL_SLOT".into(), "1".into());
    batch.mark = Some(Mark::of_run(tree.root(), "pytest", &job.run_id));
    let events = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(logs.join("events"))?;
    // The reporter appends. Stopping docker exec does not stop pytest: the
    // daemon may let it write more records before the container is removed.
    let cutoff = Arc::new(OnceLock::new());
    let snapshot = cutoff.clone();
    let pinned = events.try_clone()?;
    batch.before_signal = Some(Box::new(move |_| {
        snapshot.get_or_init(|| pinned.metadata().map(|m| m.len()));
    }));
    let result = match execute(runner, &batch, job)? {
        Ok(r) => r,
        Err(value) => return Ok(value),
    };
    // An interrupted Docker client's own exit code says nothing about pytest.
    let cut = result.cancelled || result.expired;
    let launched = logs.join("launched").try_exists()?;
    if !cut && !launched && result.exit.as_ref().and_then(|e| e.code) == Some(86) {
        return Ok(report::Report::rekey(
            &job.files,
            "in-image Python environment changed".into(),
        ));
    }
    let mut stream = String::new();
    let limit = if cut {
        match cutoff.get() {
            Some(Ok(len)) => *len,
            Some(Err(e)) => return Err(io::Error::other(format!("pytest cutoff: {e}"))),
            None => 0, // stopped before launch
        }
    } else {
        u64::MAX
    };
    events
        .take(limit.min((64 << 20) + 1))
        .read_to_string(&mut stream)?;
    if stream.len() > 64 << 20 {
        return Err(io::Error::other("container pytest event limit exceeded"));
    }
    let parsed = if launched {
        read_batch(
            root,
            &rootdir,
            tree.temp(),
            &logs.join("base"),
            &files,
            &Default::default(),
            &stream,
        )
    } else {
        BatchReport::default()
    };
    let mut run = RunReport::container(&p.name, parsed, files, &result, job.timeout)?;
    run.duration_ms = start.elapsed().as_millis() as u64;
    Ok(report::Report::pytest(run).finish())
}
