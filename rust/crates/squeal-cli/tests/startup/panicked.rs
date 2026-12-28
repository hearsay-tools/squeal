//! 032-1093: a daemon that a panic ended left no line about it in its log.
use squeal_daemon::{
    scratch::Scratch,
    service,
    socket::{self, Lifecycle, Request},
};
use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

struct Clone {
    _temp: tempfile::TempDir,
    root: PathBuf,
    runtime: PathBuf,
}

impl Clone {
    fn new() -> Self {
        let temp = tempfile::tempdir_in("/tmp").unwrap();
        let runtime = temp.path().canonicalize().unwrap();
        fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
        let root = runtime.join("repo");
        fs::create_dir(&root).unwrap();
        let git = Command::new("git")
            .arg("init")
            .arg("-q")
            .arg(&root)
            .status();
        assert!(git.unwrap().success());
        Scratch::ensure_live(&root).unwrap();
        Self {
            _temp: temp,
            root,
            runtime,
        }
    }

    /// The daemon of this clone in a thread of its own. `bound` runs in it.
    fn serve(&self, bound: impl Fn() + Send + 'static) -> thread::JoinHandle<io::Result<()>> {
        let (root, runtime) = (self.root.clone(), self.runtime.clone());
        thread::spawn(move || service::serve_live_held(&root, Some(runtime), &bound))
    }

    fn scratch(&self) -> Scratch {
        Scratch::open_live_in(&self.root, Some(self.runtime.clone())).unwrap()
    }

    /// The lines of its log about its end.
    fn ends(&self) -> Vec<String> {
        let logs = fs::read_dir(self.root.join(".git/squeal/logs"));
        let read = |path: &Path| fs::read_to_string(path).unwrap();
        let text: String = logs
            .into_iter()
            .flatten()
            .map(|e| read(&e.unwrap().path()))
            .collect();
        let ends = |l: &&str| l.contains("ended") || l.contains("panicked");
        text.lines().filter(ends).map(String::from).collect()
    }
}

#[test]
fn a_daemon_that_a_panic_ends_names_its_message_and_place_once() {
    let clone = Clone::new();
    let line = line!() + 3;
    // As the message of a failed read of a file.
    let ended = clone.serve(|| {
        panic!("no such file:\n\"/home/some one/secret.rs\"");
    });
    assert!(ended.join().is_err());
    let ends = clone.ends();
    let [end] = &ends[..] else { panic!("{ends:?}") };
    let (_, end) = end.split_once(" squeal daemon: ").unwrap();
    let place = format!("crates/squeal-cli/tests/startup/panicked.rs:{line}");
    let text = "no such file: \"<path>\"";
    assert_eq!(
        end,
        format!("ended with an error: panicked at {place}: {text}")
    );
}

/// The thread that ends the daemon only found the lock of the other poisoned.
#[test]
fn a_panic_of_another_thread_is_the_one_that_the_line_names() {
    let clone = Clone::new();
    let ended = clone.serve(|| {
        let lock = std::sync::Arc::new(std::sync::Mutex::new(()));
        let held = lock.clone();
        let holds = move || {
            let _held = held.lock().unwrap();
            panic!("the cause");
        };
        assert!(thread::spawn(holds).join().is_err());
        drop(lock.lock().unwrap());
    });
    assert!(ended.join().is_err());
    let ends = clone.ends();
    assert_eq!(ends.len(), 1, "{ends:?}");
    assert!(ends[0].ends_with(": the cause"), "{ends:?}");
}

#[test]
fn a_daemon_that_ends_as_asked_has_no_such_line() {
    let clone = Clone::new();
    let daemon = clone.serve(|| ());
    let by = Instant::now() + Duration::from_secs(20);
    let owner = loop {
        assert!(Instant::now() < by, "never ready");
        match socket::ping(&clone.scratch(), by) {
            Ok(owner) if owner.lifecycle == Lifecycle::Ready => break owner,
            _ => thread::sleep(Duration::from_millis(5)),
        }
    };
    let stop = socket::call(&clone.scratch(), &owner, &Request::Shutdown, by);
    assert!(stop.unwrap().is_ok());
    daemon.join().unwrap().unwrap();
    assert_eq!(clone.ends(), [""; 0]);
}
