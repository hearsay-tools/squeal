//! The reporter writes on the private log mount. A Docker exit alone never
//! proves a pytest file completed or assigns an error to a particular test.
use super::*;
use squeal_hosts::pytest::{
    Project,
    run::{Outcome, RunEnd, read_batch},
};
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

// Keep user arguments out of the bootstrap and apply the project overlay only
// inside the admitted image. Isolate bytecode even across same-second edits.
const START: &str = r#"
import json,os,sys
root=os.getcwd()
cwd,runtime,logs=sys.argv[1:4]
with open(logs+'/env') as f: overlay=json.load(f)
expected,config=sys.argv[4:6]
if probe(overlay, config or None)[0][1] != expected:
    sys.exit(86)
os.chdir(cwd or '.')
os.environ.update(overlay)
for k in ('SQUEAL_PYTEST_FILE','SQUEAL_PYTEST_CHECKS'): os.environ.pop(k,None)
os.environ.update(SQUEAL_PYTEST_ROOT=root,SQUEAL_PYTEST_EVENTS=logs+'/events',
    PYTHONDONTWRITEBYTECODE="1",PYTHONPYCACHEPREFIX=logs+'/bytecode',PWD=os.getcwd(),
    PYTHONPATH=os.pathsep.join(filter(None,(os.getenv('PYTHONPATH'),runtime))))
os.execv(sys.executable,[sys.executable,'-m','pytest','-p','squeal_pytest',
    '--continue-on-collection-errors',*sys.argv[6:]])
"#;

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
        format!("{}\n{START}", include_str!("probe.py")),
        text(&p.cwd)?.into(),
        text(&dir.join("pytest"))?.into(),
        text(logs)?.into(),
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
    let code = result.exit.as_ref().filter(|_| !cut).and_then(|e| e.code);
    if code == Some(86) {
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
    let parsed = read_batch(
        root,
        &rootdir,
        tree.temp(),
        &logs.join("base"),
        &files,
        &Default::default(),
        &stream,
    );
    let mut report = report::Report::default();
    let invalid = || {
        format!(
            "{}: incomplete or unattributed pytest report (exit {code:?}): {:?}",
            result.remote, result.failure
        )
    };
    let missing = files
        .iter()
        .filter(|path| !parsed.completed.iter().any(|f| f.path == **path))
        .cloned()
        .collect::<Vec<_>>();
    let failed = parsed.completed.iter().any(|file| {
        file.file_error.is_some() || file.results.iter().any(|r| r.outcome == Outcome::Fail)
    });
    let whole = parsed.session_finished
        && missing.is_empty()
        && match (code, failed) {
            (Some(0), false) | (Some(1), true) => true,
            // Exit 5 also covers deselection. Require proof for every file.
            (Some(5), false) => parsed.completed.iter().all(|f| f.empty_collection),
            _ => false,
        };
    // Keep the existing whole-report checks for xdist. A partial stream
    // cannot tell which worker completed a file or finished a session.
    if parsed.unmatched_failure
        || (parsed.multiple_reporters && !whole)
        || !parsed.refused.is_empty()
        || matches!(code, Some(3 | 4))
        || (code == Some(5) && !whole)
    {
        return Ok(report::Report::interrupted(RunEnd::Crashed, invalid()).finish());
    }
    if result.expired {
        report = report::Report::interrupted(
            RunEnd::TimedOut,
            format!(
                "deadline of {} ms passed with {} of {} test files unfinished",
                job.timeout,
                missing.len(),
                files.len()
            ),
        );
    } else if let Some(code @ 1..) = code
        && !parsed.session_finished
        && !missing.is_empty()
    {
        // The wrapper confirmed a non-zero payload exit, not a lost host.
        let end = if parsed.completed.is_empty() {
            RunEnd::Crashed
        } else {
            RunEnd::Completed
        };
        report = report::Report::interrupted(
            end,
            format!(
                "pytest ended without a complete report for {} (exit code {code})",
                missing.join(", ")
            ),
        );
    } else if !result.cancelled && !whole {
        return Err(io::Error::other(invalid()));
    }
    report.files(
        &p.name,
        parsed.session,
        parsed.completed,
        start.elapsed().as_secs_f64() * 1000.,
    );
    Ok(report.finish())
}
