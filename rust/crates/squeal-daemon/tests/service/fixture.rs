use squeal_daemon::{
    launch::ServerGuard,
    scratch::Scratch,
    socket::{self, Lifecycle},
};
use squeal_json::Value;
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

#[path = "repo.rs"]
mod repo;
pub use repo::*;
#[path = "../common/dev.rs"]
mod dev;
pub(super) fn run(cmd: &mut Command, input: &str) -> (i32, String) {
    let mut c = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = c.wait_with_output().unwrap();
    assert!(out.stderr.is_empty());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!text.contains("sensitive"));
    (out.status.code().expect("command signaled"), text)
}
#[track_caller]
pub fn client(root: &Path, op: &str, args: &[&str], input: &str) -> Value {
    dev::client(root, op, args, input, run).1
}
pub struct Daemon {
    pub root: PathBuf,
    pub server: String,
    child: Child,
    pub scratch: Scratch,
}
impl Daemon {
    pub fn init(root: &Path) -> Self {
        assert!(client(root, "init", &[], "").get("clone").is_some());
        Self::start(root)
    }
    pub fn start(root: &Path) -> Self {
        Self::serve(root, dev::command(root, "serve"))
    }
    pub fn init_short_idle(root: &Path) -> Self {
        assert!(client(root, "init", &[], "").get("clone").is_some());
        let mut cmd = dev::command(root, "serve");
        cmd.args(["--quiet-ms", "3000"]);
        Self::serve(root, cmd)
    }
    /// Its thread of the shared pool panics at each start.
    pub fn init_broken_host(root: &Path, pause: &str) -> Self {
        assert!(client(root, "init", &[], "").get("clone").is_some());
        let mut cmd = dev::command(root, "serve");
        cmd.args(["--broken-host", pause]);
        cmd.stderr(Stdio::null());
        Self::serve(root, cmd)
    }
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
    /// As a crash does: nothing of it is written or released by its code.
    pub fn kill(mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }
    pub fn init_with_path(root: &Path, path: &Path) -> Self {
        assert!(client(root, "init", &[], "").get("clone").is_some());
        let mut cmd = dev::command(root, "serve");
        cmd.env("PATH", path);
        Self::serve(root, cmd)
    }
    fn serve(root: &Path, mut cmd: Command) -> Self {
        let scratch = Scratch::open(root).unwrap();
        let child = cmd.stdout(Stdio::null()).spawn().unwrap();
        let mut d = Self {
            root: root.to_owned(),
            server: String::new(),
            child,
            scratch,
        };
        wait(|| {
            assert!(d.child.try_wait().unwrap().is_none());
            socket::ping(&d.scratch, Instant::now() + Duration::from_secs(1))
                .is_ok_and(|p| p.lifecycle == Lifecycle::Ready)
        });
        let ping = client(root, "ping", &[], "");
        assert_eq!(ping["lifecycle"], "ready");
        d.server = ping["server"].as_str().unwrap().into();
        assert_eq!(d.call("stats", &[])["pid"], i64::from(d.child.id()));
        d
    }
    pub fn call(&self, op: &str, args: &[&str]) -> Value {
        let mut all = vec![self.server.as_str()];
        all.extend_from_slice(args);
        client(&self.root, op, &all, "")
    }
    pub fn register(&self, root: &str, old: Option<&str>, other: bool) -> Value {
        let node = std::env::var("SQUEAL_NODE").unwrap_or("/usr/bin/true".into());
        let mut args = vec![
            &*self.server,
            root,
            "/tmp",
            "/usr/bin/git",
            &*node,
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../plugins/claude-code/dist/cli/squeal.mjs"
            ),
        ];
        args.extend(old);
        let path = Path::new(&node).parent().unwrap().display();
        let input =
            format!("PATH={path}:/usr/bin:/bin\0GIT_NO_REPLACE_OBJECTS=1\0FLAG=sensitive{other}\0");
        client(&self.root, "register", &args, &input)
    }
    pub fn shutdown(self) {
        assert!(self.call("shutdown", &[]).get("error").is_none());
        self.wait_shutdown();
    }
    pub fn wait_shutdown(mut self) {
        wait(|| self.child.try_wait().unwrap().is_some());
        assert!(self.child.wait().unwrap().success());
        assert!(!self.scratch.socket().unwrap().exists());
        ServerGuard::acquire(&self.scratch).unwrap();
    }
}
impl Drop for Daemon {
    fn drop(&mut self) {
        if self.child.try_wait().unwrap().is_none() {
            self.child.kill().unwrap();
            self.child.wait().unwrap();
        }
    }
}
