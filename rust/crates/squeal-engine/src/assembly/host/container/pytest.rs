//! The reporter writes on the private log mount. A Docker exit alone never
//! proves a pytest file completed or assigns an error to a particular test.
use super::*;
use squeal_hosts::{
    process::pool::Permit,
    pytest::{
        Project, Slot,
        batches::split,
        run::{BatchReport, InContainer, ProjectSlots, RunReport, read_batch},
    },
};
use std::{
    io::Read,
    sync::{Mutex, OnceLock, atomic::AtomicUsize},
    time::Instant,
};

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
/// What earlier packages left goes too, while no run is open there (`idle`).
fn kept_bytecode(dir: &Path, id: &str, idle: bool) -> io::Result<PathBuf> {
    let parent = dir.join("cache").join("bytecode");
    let own = parent.join(id);
    if !own.is_dir() {
        match fs::remove_dir_all(&parent) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => fs::create_dir_all(&own)?,
        }
    } else if idle {
        let known = fs::read_to_string(own.join("known.json")).unwrap_or_default();
        let known = squeal_json::parse(&known).unwrap_or(Value::Null);
        for entry in fs::read_dir(&own)? {
            let entry = entry?;
            let used = known[2].as_str().is_some_and(|k| entry.file_name() == k);
            if !used && entry.file_type()?.is_dir() {
                fs::remove_dir_all(entry.path())?;
            }
        }
    }
    Ok(own)
}

/// A run of pytest in the selected container, on threads of its own. Its
/// batches run beside each other, as those of a project outside do.
pub(super) struct Run<'a> {
    tree: &'a WorktreeEnv,
    beside: Beside<'a>,
    project: Project,
    size: usize,
    digest: String,
    bytecode: PathBuf,
    runtime: PathBuf,
    logs: PathBuf,
    output: Option<PathBuf>,
    job: Arc<Job>,
    start: Instant,
    /// Its commands that did not end by themselves.
    cut: Mutex<Vec<Cut>>,
    /// One of them can go on in the container, and nobody can end it alone.
    lost: AtomicBool,
}

enum Part {
    Ended(Box<InContainer>),
    /// Cancelled before it started.
    Left,
    /// What is said of the whole run then.
    Report(Value),
}
impl<'a> Run<'a> {
    /// `idle` says that nothing else runs in the container.
    pub fn new(
        (tree, dir): (&'a WorktreeEnv, &Path),
        beside: Beside<'a>,
        selection: &Selection,
        (v, idle): (&Value, bool),
        logs: &Path,
        job: Arc<Job>,
    ) -> io::Result<Self> {
        let digest = (selection.pytest.as_ref())
            .map(|proof| proof.hash.clone())
            .ok_or_else(|| io::Error::other("missing selected Python proof"))?;
        let project = python::project(v)?;
        let output = python::logs::directory(&job, &project.name);
        Ok(Self {
            tree,
            project,
            output,
            size: batch_size(v),
            digest,
            bytecode: kept_bytecode(dir, &beside.ready.id, idle)?,
            runtime: dir.join("pytest"),
            logs: logs.to_owned(),
            beside,
            job,
            start: Instant::now(),
            cut: Mutex::default(),
            lost: AtomicBool::new(false),
        })
    }

    pub fn finish(self) -> Ended {
        let report = self.report();
        Ended {
            report,
            cut: self.cut.into_inner().unwrap(),
            lost: self.lost.into_inner(),
            ready: self.beside.ready,
        }
    }

    fn left_ms(&self) -> u64 {
        let gone = self.start.elapsed().as_millis() as u64;
        self.job.timeout.saturating_sub(gone)
    }
    fn stopped(&self) -> bool {
        self.job.cancel.load(Ordering::Acquire)
    }

    fn report(&self) -> io::Result<Value> {
        let cwd = self.project.directory(self.tree)?;
        let names: Vec<_> = self.job.files.iter().map(|f| f.path.clone()).collect();
        let batches: Vec<Vec<String>> = split(self.tree.root(), &cwd, &names, self.size, |_| false)
            .into_iter()
            .map(|batch| batch.into_iter().map(|f| f.path).collect())
            .collect();
        let mut slots = ProjectSlots::of(self.tree, &self.project);
        if graph::first_slot_only(self.tree, &self.project) {
            slots = slots.at_most(1);
        }
        let (next, over) = (AtomicUsize::new(0), AtomicBool::new(false));
        let work = || {
            let mut parts = vec![];
            while !over.load(Ordering::Acquire) {
                let Some(slot) = self.slot(&slots) else { break };
                let n = next.fetch_add(1, Ordering::Relaxed);
                let Some(files) = batches.get(n) else { break };
                let part = self.batch(&cwd, n, files, slot.1);
                if !matches!(&part, Ok(Part::Ended(_))) {
                    over.store(true, Ordering::Release);
                }
                parts.push((n, part));
            }
            parts
        };
        let width = self.job.workers.min(batches.len());
        let mut parts = std::thread::scope(|threads| {
            let rest: Vec<_> = (1..width).map(|_| threads.spawn(work)).collect();
            let mut parts = work();
            for thread in rest {
                parts.extend(thread.join().unwrap());
            }
            parts
        });
        parts.sort_unstable_by_key(|(n, _)| *n);
        let mut left: Vec<_> = batches.iter().collect();
        let mut ended = vec![];
        for (n, part) in parts.into_iter().rev() {
            match part? {
                Part::Ended(part) => {
                    left.remove(n);
                    ended.push(*part);
                }
                Part::Left => (),
                Part::Report(value) => return Ok(value),
            }
        }
        ended.reverse();
        if ended.is_empty() && self.stopped() {
            return Ok(report::Report::default().finish());
        }
        let any = |f: fn(&ContainerReport) -> bool| ended.iter().any(|p| f(&p.result));
        let cancelled = any(|r| r.cancelled) || !left.is_empty() && self.stopped();
        let expired = !cancelled && (any(|r| r.expired) || !left.is_empty());
        let end = (cancelled, expired);
        let mut run =
            RunReport::container(&self.project.name, ended, &left, end, self.job.timeout)?;
        run.duration_ms = self.start.elapsed().as_millis() as u64;
        Ok(python::logs::finish(self.output.as_deref(), run))
    }

    /// Waits for a place among the runs of this project.
    fn slot<'s>(&self, slots: &'s ProjectSlots) -> Option<Permit<'s>> {
        while !self.stopped() && self.left_ms() > 0 {
            if let Some(slot) = Permit::take(slots) {
                return Some(slot);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }

    fn batch(&self, cwd: &Path, n: usize, files: &[String], slot: usize) -> io::Result<Part> {
        let (tree, p, job) = (self.tree, &self.project, &*self.job);
        let logs = &self.logs.join(n.to_string());
        fs::create_dir(logs)?;
        let output = self.output.as_ref().unwrap_or(&job.logs);
        let mut batch = Batch::new(
            command(tree, p)?,
            output.join(format!("stdout-{n}.log")),
            output.join(format!("stderr-{n}.log")),
            self.left_ms(),
        );
        batch.args = vec![
            "-I".into(),
            "-S".into(),
            "-c".into(),
            concat!(include_str!("probe.py"), include_str!("start.py")).into(),
            text(&p.cwd)?.into(),
            text(&self.runtime)?.into(),
            text(logs)?.into(),
            text(&self.bytecode)?.into(),
            self.digest.clone(),
        ];
        let root = Path::new(&self.beside.ready.workdir);
        let config = squeal_hosts::pytest::environment::find_config(tree.root(), cwd)?;
        let rootdir = config.as_ref().map_or(cwd, |c| c.rootdir());
        let rootdir = root.join(
            rootdir
                .strip_prefix(tree.root())
                .map_err(io::Error::other)?,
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
        let own = Slot::new(tree, slot);
        std::io::Write::write_all(
            &mut fs::File::create_new(logs.join("env"))?,
            squeal_json::to_string(&graph::overlay(p, &own)).as_bytes(),
        )?;
        if p.tox_parallel_env {
            let own = own.worktree.clone();
            batch.slots.insert("TOX_PARALLEL_ENV".into(), own);
        }
        batch
            .slots
            .insert("SQUEAL_WORKTREE_SLOT".into(), own.worktree);
        batch.slots.insert("SQUEAL_SLOT".into(), slot.to_string());
        batch.args.extend(p.args.iter().cloned());
        batch.args.extend([
            format!("--basetemp={}/base", logs.display()),
            "-o".into(),
            format!("cache_dir={}/cache", logs.display()),
        ]);
        batch.args.extend(["--maxfail=0".into(), "--".into()]);
        batch.args.extend(
            files
                .iter()
                .map(|f| squeal_hosts::pytest::batches::pytest_path(tree.root(), cwd, f)),
        );
        // What one batch leaves ends with it, and not what another one needs.
        let name = format!("{}.{n}", job.run_id);
        batch.mark = Some(mark(tree.root(), "pytest", &name));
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
        let (result, part) = match self.beside.run_open(&batch, Some(&job.cancel)) {
            Err(e) if e.state == State::Cancelled => return Ok(Part::Left),
            Err(e) => {
                self.lost.store(true, Ordering::Release);
                return not_run(e, job).map(Part::Report);
            }
            Ok(result) => result,
        };
        if matches!(result.outcome, HostOutcome::Error(_)) && part.is_none() {
            self.lost.store(true, Ordering::Release);
        }
        self.cut.lock().unwrap().extend(part);
        // An interrupted Docker client's own exit code says nothing about pytest.
        let cut = result.cancelled || result.expired;
        if !cut && matches!(result.outcome, HostOutcome::Error(_)) {
            return Ok(Part::Report(failed(job, result)));
        }
        let launched = logs.join("launched").try_exists()?;
        if !cut && !launched && result.exit.as_ref().and_then(|e| e.code) == Some(86) {
            return Ok(Part::Report(report::Report::rekey(
                &job.files,
                "in-image Python environment changed".into(),
            )));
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
                files,
                &Default::default(),
                &stream,
            )
        } else {
            BatchReport::default()
        };
        Ok(Part::Ended(Box::new(InContainer {
            parsed,
            files: files.to_vec(),
            result,
        })))
    }
}
