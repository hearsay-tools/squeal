//! 032-680: a worktree with a registered session is in use. Injected clocks
//! through `tick(now)` and `expire_consumers(at)`.
use super::*;
use crate::common::git;
use squeal_hooks::Process;

const UNUSED: Duration = Duration::from_secs(600);
const EMPTY: Duration = Duration::from_secs(60);
const SECOND: Duration = Duration::from_secs(1);

fn live() -> Fixture {
    let mut f = Fixture::new();
    runnable(&mut f.settings);
    f
}

/// A tree whose engine can come to rest.
fn runnable(s: &mut Settings) {
    s.node = std::env::var_os("SQUEAL_NODE").unwrap().into();
    s.bundle = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    )
    .into();
    let path = squeal_worktree::path_first(&s.node, None).unwrap();
    s.env.insert("PATH".into(), path);
    let node = s.node.to_str().unwrap();
    let config = format!(
        r#"{{"nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],"coverage":{{"enabled":false}}}}"#
    );
    fs::write(s.root.join("squeal.config.json"), config).unwrap();
    let test = "import test from 'node:test';test('works',()=>{});";
    fs::write(s.root.join("x.test.mjs"), test).unwrap();
}

fn begin(s: &Service, settings: &Settings, process: Option<Process>) {
    begin_as("s", s, settings, process);
}

fn begin_as(session: &str, s: &Service, settings: &Settings, process: Option<Process>) {
    let hook = Hook {
        harness: Harness::ClaudeCode,
        session: session.into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process,
            origin: Origin::Start {
                source: Some("resume".into()),
            },
        },
    };
    s.dispatch(checked_request(s, settings, hook), end())
        .unwrap();
}

/// The supervisor's look at the sessions, now.
fn look(s: &Service) {
    s.expire_consumers(hooks::now().unwrap(), end()).unwrap();
}

fn phase(s: &Service, settings: &Settings) -> Option<String> {
    let id = squeal_store::layout::worktree_id_of_real_path(settings.root.to_str().unwrap());
    let stats = s.stats();
    let roots = stats["roots"].as_array().unwrap();
    let root = roots.iter().find(|r| r["worktree"] == id.as_str())?;
    Some(root["phase"].as_str().unwrap().into())
}

/// Registered, with nothing left to do.
fn settled(s: &Service, settings: &Settings) {
    s.register(settings.clone(), None, end()).unwrap();
    let engine = engine(s, settings);
    wait(|| {
        engine
            .handle
            .last()
            .is_ok_and(|o| o.ready && o.quiet && !o.pending && !o.running && !o.problem)
    });
}

fn engine(s: &Service, settings: &Settings) -> std::sync::Arc<hooks::Engine> {
    let mut r = s.registry.lock().unwrap();
    r.engine(&settings.root, end()).unwrap().unwrap()
}

/// Ten hours of ticks and looks, 5 minutes apart. The time of the last tick.
fn long(s: &Service) -> Instant {
    let from = Instant::now();
    for n in 0..=120 {
        look(s);
        s.tick(from + SECOND * 300 * n);
    }
    from + SECOND * 36_000
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_session_keeps_its_idle_worktree_and_the_unused_one_beside_it_goes() {
    let f = live();
    let s = &f.service;
    let mut other = f.settings.clone();
    other.root = f.settings.root.with_file_name("other");
    let path = other.root.to_str().unwrap();
    git(
        &f.settings.root,
        &["worktree", "add", "-q", "--detach", path],
    );
    runnable(&mut other);
    settled(s, &f.settings);
    settled(s, &other);
    begin(s, &f.settings, None);
    let last = long(s);
    assert_eq!(phase(s, &f.settings).as_deref(), Some("active"));
    assert_ne!(phase(s, &other).as_deref(), Some("active"));
    wait(|| {
        s.tick(last);
        phase(s, &other).is_none()
    });
    assert!(!s.registry.lock().unwrap().stopping);
}

/// It goes 10 minutes after its last session, and the daemon a minute later.
#[test]
#[ignore = "requires paired Node executables"]
fn a_worktree_goes_after_its_last_session_and_the_daemon_after_it() {
    let f = live();
    let s = &f.service;
    settled(s, &f.settings);
    begin(s, &f.settings, None);
    let last = long(s);
    // 12 hours without contact.
    s.expire_consumers(hooks::now().unwrap() + 43_200_001, end())
        .unwrap();
    s.tick(last + UNUSED - SECOND);
    assert_eq!(phase(s, &f.settings).as_deref(), Some("active"));
    s.tick(last + UNUSED);
    assert_ne!(phase(s, &f.settings).as_deref(), Some("active"));
    wait(|| {
        s.tick(last + UNUSED);
        phase(s, &f.settings).is_none()
    });
    s.tick(last + UNUSED);
    assert!(!s.registry.lock().unwrap().stopping);
    s.tick(last + UNUSED + EMPTY);
    assert!(s.registry.lock().unwrap().stopping);
}
/// Its process ended without a SessionEnd. Only Linux names a process so that
/// another one with its number is not taken for it.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires paired Node executables"]
fn a_session_of_a_dead_agent_does_not_keep_its_worktree() {
    let f = live();
    let s = &f.service;
    settled(s, &f.settings);
    let mut agent = std::process::Command::new("sleep")
        .arg("60")
        .spawn()
        .unwrap();
    let stat = fs::read_to_string(format!("/proc/{}/stat", agent.id())).unwrap();
    let mut fields = stat.rsplit_once(')').unwrap().1.split_ascii_whitespace();
    let process = Process::Identified {
        pid: agent.id(),
        start_time: fields.nth(19).unwrap().parse().unwrap(),
        pid_namespace: squeal_presence::host::pid_namespace().unwrap(),
    };
    begin(s, &f.settings, Some(process));
    let last = long(s);
    assert_eq!(phase(s, &f.settings).as_deref(), Some("active"));
    agent.kill().unwrap();
    agent.wait().unwrap();
    look(s);
    s.tick(last + UNUSED);
    assert_ne!(phase(s, &f.settings).as_deref(), Some("active"));
}

/// 032-686: the layout of the clone is proven once for a look, not once or
/// twice for each worktree. A clone that is not what it was is still noticed.
#[test]
#[ignore = "requires paired Node executables"]
fn one_look_proves_the_clone_once_for_all_its_worktrees() {
    let f = live();
    let s = &f.service;
    let mut all = vec![f.settings.clone()];
    for name in ["b", "c", "d"] {
        let mut other = f.settings.clone();
        other.root = f.settings.root.with_file_name(name);
        let path = other.root.to_str().unwrap();
        git(
            &f.settings.root,
            &["worktree", "add", "-q", "--detach", path],
        );
        runnable(&mut other);
        all.push(other);
    }
    for (one, session) in all.iter().zip(["a", "b", "c", "d"]) {
        settled(s, one);
        begin_as(session, s, one, None);
    }
    // Idle for more than 10 minutes: the look asks for each waiter's lock too.
    let later = hooks::now().unwrap() + 660_000;
    let proofs = || {
        let before = crate::scratch::PROOFS.get();
        let result = s.expire_consumers(later, end());
        (crate::scratch::PROOFS.get() - before, result.is_ok())
    };
    assert_eq!(proofs(), (2, true));
    // Its folder moved, and a link in its place.
    let clone = f.settings.root.join(".git");
    let moved = f.settings.root.join("moved");
    fs::rename(&clone, &moved).unwrap();
    assert!(!proofs().1);
    std::os::unix::fs::symlink(&moved, &clone).unwrap();
    assert!(!proofs().1);
    fs::remove_file(&clone).unwrap();
    fs::rename(&moved, &clone).unwrap();
    assert!(proofs().1);
}
