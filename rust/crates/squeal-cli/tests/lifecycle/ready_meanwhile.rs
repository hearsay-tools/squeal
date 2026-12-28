//! 032-592: a stop saw a daemon that starts and asks it to end. By then the
//! daemon serves, another worktree of the clone too.
use super::*;
use std::{
    io::Read,
    net::Shutdown::Write as Writes,
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::Path,
    thread,
};

/// Longer than a stop lets a start last before it asks the daemon to end.
const STALLED: Duration = Duration::from_millis(1100);

/// Stands in front of the clone's real daemon.
struct Relay {
    front: PathBuf,
    real: PathBuf,
    listener: UnixListener,
}
impl Relay {
    fn before(r: &Repo) -> Self {
        let front = r.layout().unwrap().socket().unwrap();
        let real = front.with_extension("real");
        fs::rename(&front, &real).unwrap();
        let listener = UnixListener::bind(&front).unwrap();
        fs::set_permissions(&front, fs::Permissions::from_mode(0o600)).unwrap();
        Self {
            front,
            real,
            listener,
        }
    }
    /// The next client, and a connection to the daemon in its name.
    fn next(&self) -> (UnixStream, UnixStream) {
        let client = self.listener.accept().unwrap().0;
        (client, UnixStream::connect(&self.real).unwrap())
    }
    /// The next client meets the daemon as it is. The tag of its request.
    fn passes(&self) -> Option<u8> {
        let (client, daemon) = self.next();
        Self::pass(client, daemon)
    }
    fn pass(mut client: UnixStream, mut daemon: UnixStream) -> Option<u8> {
        let (mut asks, mut asked) = (client.try_clone().unwrap(), daemon.try_clone().unwrap());
        let request = thread::spawn(move || {
            let mut request = vec![];
            let mut buf = [0; 4096];
            while let Ok(n @ 1..) = asks.read(&mut buf) {
                request.extend_from_slice(&buf[..n]);
                let _ = asked.write_all(&buf[..n]);
            }
            let _ = asked.shutdown(Writes);
            request.get(4).copied()
        });
        let _ = std::io::copy(&mut daemon, &mut client);
        let _ = client.shutdown(Writes);
        request.join().unwrap()
    }
    /// The next client sees the daemon as it was before it served.
    fn starting(&self) {
        let (mut client, mut daemon) = self.next();
        let mut len = [0; 4];
        daemon.read_exact(&mut len).unwrap();
        let mut hello = vec![0; u32::from_be_bytes(len) as usize];
        daemon.read_exact(&mut hello).unwrap();
        let hello = String::from_utf8(hello).unwrap();
        thread::sleep(STALLED);
        leaving::send(&mut client, &hello.replace(r#""ready""#, r#""starting""#));
    }
    /// A client that came before the daemon is back in its place still waits
    /// here, and would be cut off with the listener.
    fn leaves(self) {
        fs::rename(&self.real, &self.front).unwrap();
        self.listener.set_nonblocking(true).unwrap();
        while let Ok((client, _)) = self.listener.accept() {
            client.set_nonblocking(false).unwrap();
            Self::pass(client, UnixStream::connect(&self.front).unwrap());
        }
    }
}

fn until(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "{what}");
        thread::sleep(Duration::from_millis(5));
    }
}
/// A test that says that it runs, and then waits for `go`.
fn held(sibling: &Path) -> String {
    let at = |name| squeal_json::to_string(&sibling.join(name).to_str().unwrap().into());
    format!(
        "import test from 'node:test'; import fs from 'node:fs';\n\
         test('held', async () => {{ fs.writeFileSync({}, '');\n\
         while (!fs.existsSync({})) await new Promise((r) => setTimeout(r, 5)); }});\n",
        at("node_modules/began"),
        at("node_modules/go")
    )
}

#[test]
fn a_late_stop_of_a_start_leaves_the_sibling_served() {
    let r = Repo::new();
    fs::write(r.root.join(".gitignore"), "node_modules/\n").unwrap();
    crate::daemon::seed(&r.root, r.temp.path());
    r.git(&["worktree", "add", "--detach", "-q", "../sibling", "HEAD"]);
    let sibling = r.root.with_file_name("sibling");
    fs::create_dir_all(sibling.join("node_modules")).unwrap();
    r.run(&["start"], 0);
    r.run(&["start", "../sibling"], 0);
    let ping = || {
        let end = Instant::now() + Duration::from_secs(5);
        socket::ping(&r.layout().unwrap(), end)
    };
    let owner = ping().unwrap();
    // The sibling's edit runs, and has no result yet.
    fs::write(sibling.join("x.test.mjs"), held(&sibling)).unwrap();
    until("the edit does not run", || {
        sibling.join("node_modules/began").exists()
    });

    let relay = Relay::before(&r);
    let mut stop = r.cli();
    let stop = stop.arg("stop").stdout(Stdio::piped());
    let stop = stop.stderr(Stdio::piped()).spawn().unwrap();
    // Who holds this worktree's lock: a look, then the inventory.
    relay.passes();
    relay.passes();
    relay.starting();
    let asked = relay.passes();
    relay.leaves();
    let out = stop.wait_with_output().unwrap();
    assert!(out.status.success(), "{out:?}");
    // The stop did ask a daemon that it took for a starting one.
    assert!(!matches!(asked, None | Some(leaving::STATS)), "{asked:?}");

    // Only this worktree is stopped. The sibling's edit gets its result.
    assert_eq!(ping().expect("the daemon is gone"), owner);
    let end = Instant::now() + Duration::from_secs(5);
    let stats = socket::call(&r.layout().unwrap(), &owner, &Request::Stats, end)
        .unwrap()
        .unwrap();
    let roots = stats["roots"].as_array().unwrap();
    let id = squeal_store::layout::worktree_id_for(&sibling).unwrap();
    assert_eq!(roots.len(), 1, "{stats:?}");
    assert_eq!(roots[0]["worktree"].as_str(), Some(&*id));
    fs::write(sibling.join("node_modules/go"), "").unwrap();
    let mut status = r.cli();
    status.current_dir(&sibling);
    let out = status
        .args(["status", "--wait", "20000", "x.test.mjs"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}
