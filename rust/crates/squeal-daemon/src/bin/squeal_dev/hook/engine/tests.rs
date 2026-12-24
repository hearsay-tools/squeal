use super::*;
use squeal_daemon::{
    launch::ServerGuard,
    scratch::Scratch,
    socket::{Handler, Refusal, Server, Settings},
};
use squeal_json::{array, object};
use std::{
    collections::VecDeque,
    fs,
    os::unix::{fs::PermissionsExt, net::UnixListener},
    process::Command,
    sync::{Arc, Mutex},
};

fn fixture() -> (tempfile::TempDir, Root) {
    let tmp = tempfile::tempdir().unwrap();
    let anchor = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&anchor, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("/bin/sh")
            .env_clear()
            .current_dir(&anchor)
            .args(["-c", "umask 077; exec /usr/bin/git init -q"])
            .status()
            .unwrap()
            .success()
    );
    let scratch = Scratch::initialize(&anchor).unwrap();
    let settings = Settings {
        root: anchor.clone(),
        home: anchor.clone(),
        git: "/usr/bin/git".into(),
        node: "/bin/false".into(),
        bundle: "/no/bundle".into(),
        env: Default::default(),
    };
    (
        tmp,
        Root {
            anchor,
            scratch,
            settings,
        },
    )
}

fn select(root: &Root) -> Selection<'_> {
    Selection::new(
        root,
        Path::new("/bin/false"),
        Instant::now() + Duration::from_secs(3),
    )
}

#[test]
fn absent_socket_does_not_prove_absent_owner() {
    // A process that another test starts holds a copy of the dropped launch
    // claim until its exec: discover then answers Launching, not a refusal.
    if crate::hook::isolation::run_exact(Duration::from_secs(12), |_| {}) {
        return;
    }
    let (_tmp, root) = fixture();
    let mut selection = select(&root);
    let (client, id) = selection.lookup().ok().unwrap();
    assert!(matches!(client.target, Target::Absent) && id.is_none());
    let claim = File::options()
        .read(true)
        .write(true)
        .open(root.scratch.launch_lock().unwrap())
        .unwrap();
    claim.try_lock().unwrap();
    assert!(select(&root).lookup().is_err());
    drop(claim);
    let _guard = ServerGuard::acquire(&root.scratch).unwrap();
    assert!(selection.lookup().is_err());
    assert!(discover(&root, true, selection.deadline, || false).is_err());
}

const A: &str = "abcdabcdabcdabcdabcdabcdabcdabcd";
const B: &str = "bcdabcdabcdabcdabcdabcdabcdabcda";

#[derive(Default)]
struct Stats(Mutex<VecDeque<socket::Reply>>);

impl Handler for Stats {
    fn handle(&self, req: Request, _: Instant) -> socket::Reply {
        assert!(matches!(req, Request::Stats));
        self.0
            .lock()
            .unwrap()
            .pop_front()
            .expect("unexpected Stats")
    }
}

impl Stats {
    fn push(&self, server: &Server, roots: Vec<Value>) {
        self.0
            .lock()
            .unwrap()
            .push_back(Ok(object! {"server"=>server.incarnation(), "roots"=>roots}));
    }
}

fn serve<'a>(root: &'a Root, guard: &'a ServerGuard) -> (Server<'a>, Arc<Stats>) {
    let stats = Arc::new(Stats::default());
    let server = Server::bind(&root.scratch, guard.lifetime_file(), stats.clone()).unwrap();
    (server, stats)
}

fn worktree(root: &Root) -> String {
    worktree_id_of_real_path(root.settings.root.to_str().unwrap())
}

fn active(root: &Root, registration: &str) -> Value {
    object! {"worktree"=>worktree(root), "phase"=>"active", "registration"=>registration}
}

fn link(root: &mut Root) {
    for args in [
        &["commit", "-qm", "init", "--allow-empty"][..],
        &["worktree", "add", "--detach", "-q", "linked"],
    ] {
        assert!(
            Command::new("/bin/sh")
                .env_clear()
                .current_dir(&root.anchor)
                .args(["-c", "umask 077; exec /usr/bin/git \"$@\"", "git"])
                .args([
                    "-c",
                    "user.name=test",
                    "-c",
                    "user.email=test@example.invalid"
                ])
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
    root.settings.root = root.anchor.join("linked");
    root.settings.env.insert("PATH".into(), "/synthetic".into());
}

#[test]
fn first_service_then_first_engine_for_the_literal_linked_root() {
    let (_tmp, mut root) = fixture();
    let peer = active(&root, A);
    link(&mut root);
    let mut selection = select(&root);
    let (client, id) = selection.lookup().ok().unwrap();
    assert!(matches!(client.target, Target::Absent) && id.is_none());
    assert!(selection.opened(None).is_ok());
    let guard = ServerGuard::acquire(&root.scratch).unwrap();
    let (server, stats) = serve(&root, &guard);
    server.ready();
    stats.push(&server, vec![peer.clone()]);
    let (c, engine) = selection.lookup().ok().unwrap();
    assert!(engine.is_none() && c.settings == root.settings && c.anchor == root.anchor);
    assert_eq!(c.deadline, selection.deadline);
    let Target::Ready(owner) = c.target else {
        panic!("missing peer")
    };
    assert_eq!(selection.owner(), Some(&owner));
    assert!(selection.opened(Some(&owner)).is_ok());
    assert!(selection.ensured(&owner).is_ok());
    stats.push(&server, vec![peer, active(&root, B)]);
    let (c, id) = selection.lookup().ok().unwrap();
    assert_eq!(id.as_deref(), Some(B));
    assert!(matches!(c.target, Target::Ready(p) if p == owner));
    stats.push(&server, vec![active(&root, A)]);
    assert!(selection.lookup().is_err());
    assert!(stats.0.lock().unwrap().is_empty());
    server.close().unwrap();
}

#[test]
fn open_and_ensure_cannot_switch_owners_or_lose_the_joined_engine() {
    let (_tmp, root) = fixture();
    let guard = ServerGuard::acquire(&root.scratch).unwrap();
    let (server, stats) = serve(&root, &guard);
    server.ready();
    let p = socket::ping(&root.scratch, select(&root).deadline).unwrap();
    let mut pending = select(&root);
    assert!(pending.opened(Some(&p)).is_ok());
    let mut joined = select(&root);
    assert!(joined.ensured(&p).is_ok());
    let b = binding(&root, p.clone(), &active(&root, A)).ok().unwrap();
    assert!(joined.registered(&b).is_ok());
    stats.push(&server, vec![]);
    assert!(joined.lookup().is_err());
    let mut live = select(&root);
    stats.push(&server, vec![active(&root, A)]);
    assert!(live.lookup().is_ok());
    server.close().unwrap();
    assert!(pending.lookup().is_err());
    let (other, stats) = serve(&root, &guard);
    other.ready();
    stats.push(&other, vec![active(&root, A)]);
    let replacement = socket::ping(&root.scratch, select(&root).deadline).unwrap();
    assert_ne!(p, replacement);
    assert!(live.lookup().is_err());
    assert_eq!(
        stats.0.lock().unwrap().len(),
        1,
        "no Stats sent to successor"
    );
    for f in [None, Some(&replacement)] {
        let mut s = select(&root);
        assert!(s.ensured(&p).is_ok());
        assert!(s.opened(f).is_err());
    }
    let mut s = select(&root);
    assert!(s.opened(Some(&p)).is_ok());
    assert!(s.ensured(&replacement).is_err());
    other.close().unwrap();
    drop(guard);
    assert!(pending.lookup().is_err(), "pinned owner became absence");
}

#[test]
fn transition_or_ambiguous_stats_never_selects_an_inactive_route() {
    let (_tmp, root) = fixture();
    let guard = ServerGuard::acquire(&root.scratch).unwrap();
    let (server, stats) = serve(&root, &guard);
    assert!(select(&root).lookup().is_err()); // Starting
    server.ready();
    stats.0.lock().unwrap().extend([
        Err(Refusal::Busy),
        Ok(object! {"server"=>A, "roots"=>array![]}),
        Ok(object! {"server"=>server.incarnation()}),
    ]);
    for _ in 0..3 {
        assert!(select(&root).lookup().is_err());
    }
    for rows in [
        vec![object! {"phase"=>"active", "registration"=>A}],
        vec![
            object! {"worktree"=>worktree(&root), "phase"=>"starting", "registration"=>Value::Null},
        ],
        vec![object! {"worktree"=>worktree(&root), "phase"=>"retiring", "registration"=>A}],
        vec![object! {"worktree"=>worktree(&root), "phase"=>"quarantined", "registration"=>A}],
        vec![active(&root, "bogus")],
        vec![active(&root, A), active(&root, B)],
        vec![active(&root, A), Value::Null],
    ] {
        stats.push(&server, rows);
        assert!(select(&root).lookup().is_err());
    }
    assert!(stats.0.lock().unwrap().is_empty());
    server.stopping();
    assert!(select(&root).lookup().is_err());
    server.close().unwrap();
}

#[path = "../../../../../tests/common/isolation.rs"]
mod isolation;

#[test]
fn unsafe_socket_silent_listener_and_invalid_root_are_not_absence() {
    // A concurrent git fork can keep the listener alive until exec. Test
    // immediate ConnectionRefused in a private descriptor table, not by retry.
    if isolation::run_exact(Duration::from_secs(12), |_| {}) {
        return;
    }
    let (_tmp, mut root) = fixture();
    let path = root.scratch.socket().unwrap();
    let listener = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o660)).unwrap();
    assert!(select(&root).lookup().is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let mut timed = Selection::new(
        &root,
        Path::new("/bin/false"),
        Instant::now() + Duration::from_millis(50),
    );
    assert!(timed.lookup().is_err());
    drop(listener);
    let (client, id) = select(&root).lookup().ok().unwrap();
    assert!(matches!(client.target, Target::Absent) && id.is_none());
    let guard = ServerGuard::acquire(&root.scratch).unwrap();
    serve(&root, &guard).0.close().unwrap();
    drop(guard);
    root.settings.root.push(".");
    assert!(select(&root).lookup().is_err());
}

mod entry;

#[test]
fn only_the_contended_launch_can_finish_starting() {
    let (_tmp, root) = fixture();
    let s = &root.scratch;
    let guard = ServerGuard::acquire(s).unwrap();
    let (server, stats) = serve(&root, &guard);
    let end = select(&root).deadline;
    // Starting alone isn't a launch claim.
    assert!(discover(&root, true, end, || false).is_err());
    let claim = File::open(s.launch_lock().unwrap()).unwrap();
    claim.try_lock().unwrap();
    let Ok(Discovery::Launching(Some(id))) = discover(&root, true, end, || false) else {
        panic!("missing Starting pin")
    };
    assert_eq!(id, server.incarnation());
    server.ready();
    assert!(ready(&root, Some(id.clone()), end, || true).is_err());
    let pong = ready(&root, Some(id.clone()), end, || false).ok().unwrap();
    assert_eq!(pong.incarnation, id);
    assert!(stats.0.lock().unwrap().is_empty());
    server.close().unwrap();
    let (replacement, _) = serve(&root, &guard);
    replacement.ready();
    assert!(ready(&root, Some(id), end, || false).is_err());
    replacement.close().unwrap();
    drop(claim);
    assert!(ready(&root, None, end, || false).is_err());
}
