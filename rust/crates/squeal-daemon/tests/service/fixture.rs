use squeal_daemon::{
    launch::ServerGuard,
    scratch::Scratch,
    socket::{self, Lifecycle},
};
use squeal_json::Value;
use std::{
    fs,
    io::Write,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

pub fn git(root: &Path, args: &[&str]) {
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git \"$@\"", "git"])
            .args(args)
            .current_dir(root)
            .env_clear()
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .env("PATH", "/usr/bin:/bin")
            .status()
            .unwrap()
            .success()
    );
}

pub fn repo() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("repo");
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    git(&root, &["init", "-q"]);
    fs::write(root.join("tracked"), "ok").unwrap();
    git(&root, &["add", "."]);
    git(
        &root,
        &[
            "-c",
            "user.email=t@example.org",
            "-c",
            "user.name=T",
            "commit",
            "-qm",
            "init",
        ],
    );
    tmp
}

#[track_caller]
pub fn wait(mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(20));
    }
}
fn cmd(root: &Path, op: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_squeal-dev"));
    cmd.env_clear().arg(op).arg(root);
    cmd
}
#[track_caller]
pub fn client(root: &Path, op: &str, args: &[&str], input: &[u8]) -> Value {
    let mut c = cmd(root, op)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(input).unwrap();
    let out = c.wait_with_output().unwrap();
    assert!(out.stderr.is_empty());
    let text = std::str::from_utf8(&out.stdout).unwrap();
    assert!(!text.contains("sensitive"));
    let value = squeal_json::parse(text).unwrap();
    assert_eq!(out.status.success(), value.get("error").is_none());
    value
}
pub struct Daemon {
    pub root: PathBuf,
    pub server: String,
    child: Child,
    pub scratch: Scratch,
}
impl Daemon {
    pub fn init(root: &Path) -> Self {
        assert!(client(root, "init", &[], &[]).get("clone").is_some());
        Self::start(root)
    }
    pub fn start(root: &Path) -> Self {
        let scratch = Scratch::open(root).unwrap();
        let child = cmd(root, "serve").stdout(Stdio::null()).spawn().unwrap();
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
        let ping = client(root, "ping", &[], &[]);
        assert_eq!(ping["lifecycle"], "ready");
        d.server = ping["server"].as_str().unwrap().into();
        assert_eq!(d.call("stats", &[])["pid"], i64::from(d.child.id()));
        d
    }
    pub fn call(&self, op: &str, args: &[&str]) -> Value {
        let mut all = vec![self.server.as_str()];
        all.extend_from_slice(args);
        client(&self.root, op, &all, &[])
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
        client(&self.root, "register", &args, input.as_bytes())
    }
    pub fn shutdown(mut self) {
        assert!(self.call("shutdown", &[]).get("error").is_none());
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
