//! A dedicated, short-lived, list-only host. No project lane, no closure calls.
use super::*;
use crate::keying::{Identity, Producer};
use squeal_wire::{
    HostRunner, Launch,
    runner::{Closure, Pending, Shared},
};
use std::{
    fs::{self, File, TryLockError},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    thread,
    time::Instant,
};

fn permit(env: &WorktreeEnv, stop: &AtomicBool) -> io::Result<File> {
    let uid = env.temp().metadata()?.uid();
    let dir = env
        .vars()
        .get(std::ffi::OsStr::new("XDG_RUNTIME_DIR"))
        .map(Path::new)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("squeal"))
        .unwrap_or_else(|| PathBuf::from(format!("/tmp/squeal-{uid}")));
    if let Err(e) = fs::DirBuilder::new().mode(0o700).create(&dir)
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(e);
    }
    let m = dir.symlink_metadata()?;
    if !m.is_dir() || m.uid() != uid || m.mode() & 0o077 != 0 {
        return Err(io::Error::other("not a private slot directory"));
    }
    let file = File::options()
        .create(true)
        .truncate(false)
        .mode(0o600)
        .write(true)
        .open(dir.join("dormant-listing.lock"))?;
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        left(end, stop)?;
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) => {
                thread::park_timeout(left(end, stop)?.min(Duration::from_millis(200)))
            }
            Err(e) => return Err(e.into()),
        }
    }
}
fn left(end: Instant, stop: &AtomicBool) -> io::Result<Duration> {
    if stop.load(Ordering::Acquire) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    end.checked_duration_since(Instant::now())
        .ok_or_else(|| io::ErrorKind::TimedOut.into())
}
fn wait<T>(mut call: Pending<T>, end: Instant, stop: &AtomicBool) -> io::Result<T> {
    loop {
        left(end, stop)?;
        if let Some(answer) = call.try_take() {
            return answer.map_err(io::Error::other);
        }
        thread::park_timeout(Duration::from_millis(5));
    }
}

pub(super) struct Job {
    pub env: Arc<WorktreeEnv>,
    pub cli: PathBuf,
    pub nice: u8,
    pub specs: Vec<Spec>,
    pub policy: Value,
    pub machine: Option<MachineCore>,
    pub walks: Option<Walks>,
    pub stop: Arc<AtomicBool>,
}
impl Job {
    pub fn run(self) -> io::Result<Listed> {
        let env = &self.env;
        let before = install(env)?;
        let permit_file = permit(env, &self.stop)?;
        let end = Instant::now() + Duration::from_secs(10);
        let mut hosts = Vec::new();
        let mut scan = Scan::default();
        let mut files = vec![];
        let answer = (|| -> io::Result<Option<usize>> {
            let mut omitted = Some(0);
            for (id, spec) in self.specs.iter().enumerate() {
                let Spec::Js(kind, options) = spec else {
                    unreachable!()
                };
                if *kind == HostRunner::NodeTest
                    && options["process"]["project"].get("prepare").is_some()
                {
                    continue;
                }
                hosts.push(
                    squeal_wire::Client::start_interruptible(
                        Launch {
                            program: env.session_node().unwrap().into(),
                            cli: self.cli.clone(),
                            env: env.vars().clone(),
                            cwd: env.root().into(),
                            temp: env.temp().into(),
                            nice: self.nice,
                            sweeps: false,
                        },
                        *kind,
                        options.clone(),
                        self.policy.clone(),
                        left(end, &self.stop)?,
                        &self.stop,
                    )
                    .map(Session::from)
                    .map_err(io::Error::other)?,
                );
                let host = hosts.last_mut().unwrap();
                let local = Identity::host(host.started())?;
                let identity = match &self.machine {
                    Some(m) => Identity::container(&m.node_version, &m.platform, &m.arch)?,
                    None => local,
                };
                let projects = wait(
                    host.environment(left(end, &self.stop)?)
                        .map_err(io::Error::other)?,
                    end,
                    &self.stop,
                )?;
                let listed = wait(
                    host.test_files(left(end, &self.stop)?)
                        .map_err(io::Error::other)?,
                    end,
                    &self.stop,
                )?;
                while host.try_event().is_some() {}
                omitted = omitted.zip(host.values().left_out()).map(|(n, m)| n + m);
                let part = slot(id)?;
                if projects.is_empty() {
                    return Err(io::Error::other("no dormant environment"));
                }
                for mut e in projects {
                    e.elsewhere = true; // as the lane says after its wake
                    let r = &e.runner;
                    if r.runner_name != kind.as_str()
                        || r.runner_version == "unavailable"
                        || spec.required_project().is_some_and(|p| p != r.project)
                        || scan.parts.insert(r.project.clone(), part).is_some()
                    {
                        return Err(io::Error::other("invalid dormant environment"));
                    }
                    scan.producers.push((
                        r.project.clone(),
                        Producer {
                            identity: identity.clone(),
                            env: env.clone(),
                        },
                    ));
                    scan.environments.push(e);
                }
                if listed
                    .iter()
                    .any(|f| scan.parts.get(&f.project) != Some(&part))
                {
                    return Err(io::Error::other("invalid dormant inventory"));
                }
                files.extend(listed);
            }
            Ok(omitted)
        })();
        let closed = close_hosts(hosts, self.stop.clone());
        drop(permit_file);
        let omitted = answer?;
        closed?;
        if self.stop.load(Ordering::Acquire) || before != install(env)? {
            return Err(io::Error::other("aborted or install changed"));
        }
        let mut saved = if let Some(read) = self.walks {
            read(&files)?
        } else {
            HashMap::new()
        };
        let shared = Shared::default();
        for test_file in files {
            let paths = saved.remove(&test_file).unwrap_or_else(|| {
                scan.incomplete.insert(
                    test_file.clone(),
                    host::Gap::Unverified("no stored closure".into()),
                );
                vec![test_file.path.clone()]
            });
            scan.closures.push(Closure {
                test_file,
                paths: shared.names(paths.iter().map(String::as_str)),
                imports: None,
                packages: None,
                globs: None,
                own_walk: true,
            });
        }
        Ok(Listed {
            scan,
            omitted,
            install: before,
        })
    }
}

// A wire close can spend its timeout twice, plus the pump drain. Keep the
// permit on this thread, never on a reaper that can outlive the close budget.
fn close_hosts(hosts: Vec<Session>, stop: Arc<AtomicBool>) -> io::Result<()> {
    if hosts.is_empty() {
        return Ok(());
    }
    let end = Instant::now() + Duration::from_secs(2);
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut closed = Ok(());
        for host in hosts {
            if !stop.load(Ordering::Acquire) && Instant::now() < end {
                closed = closed.and(
                    host.close(end.saturating_duration_since(Instant::now()) / 2)
                        .map_err(io::Error::other),
                );
            }
        }
        let _ = tx.send(closed);
    });
    rx.recv_timeout(end.saturating_duration_since(Instant::now()))
        .map_err(io::Error::other)?
}
