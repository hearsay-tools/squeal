//! 032-1104: attended sessions with a waiter, but nothing pending at Stop.
use super::*;
use crate::daemon::saturation::CLONE;

fn sibling_at(repo: &Repo, n: usize) -> (PathBuf, Waiter) {
    let name = format!("tree-{n}");
    let dir = repo.runtime.join(&name);
    git(
        repo,
        &["worktree", "add", "--detach", "-q", dir.to_str().unwrap()],
    );
    fs::create_dir(dir.join("node_modules")).unwrap();
    let hook = |command: &str, event: &str| {
        let mut child = repo
            .cli()
            .current_dir(&dir)
            .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
            .args(["hook", "claude-code", command])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let payload = claude_payload(
            event,
            object! {"session_id" => name.as_str(), "stop_hook_active" => false},
        );
        child
            .stdin
            .take()
            .unwrap()
            .write_all(payload.as_bytes())
            .unwrap();
        Waiter(Some(child))
    };
    let began = Instant::now();
    let out = hook("session-start", "SessionStart").output();
    let took = began.elapsed();
    println!("{name} SessionStart {took:?}: {out:?}");
    assert!(text(&out).contains("registered at revision"), "{out:?}");
    if n == 33 {
        assert!(took < Duration::from_millis(1500));
    }
    quiet(hook("stop", "Stop").output());
    let waiter = hook("waiter", "Stop").settled(repo, "Stop");
    (dir, waiter)
}

#[test]
fn parked_waiters_leave_room_for_another_attended_session() {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return;
    }
    let _turn = CLONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (repo, layout, key) = session();
    end_turn(&repo);
    let mut first = Waiter::parked_for(&repo, "Stop", LONG);
    let initial = engine(&repo, &repo.root).unwrap();
    let mut peers: Vec<_> = (2..=32).map(|n| sibling_at(&repo, n)).collect();
    thread::sleep(Duration::from_secs(1));
    assert!(alive(&mut first));
    assert_eq!(waiter_lock::state(&layout, &key).unwrap(), State::Held);
    assert!(peers.iter_mut().all(|(_, waiter)| alive(waiter)));
    assert_eq!(
        super::super::super::super::call(&layout, &pong(&repo), Request::Stats)["roots"]
            .as_array()
            .unwrap()
            .len(),
        32
    );
    println!("32 waiters parked over 32 registrations");
    let (last, _waiter) = sibling_at(&repo, 33);
    assert!(engine(&repo, &last).is_some());
    assert!(engine(&repo, &repo.root).is_none());
    assert!(alive(&mut first));
    // The original Stop owed nothing. A new turn brings the engine back.
    prompt(&repo);
    assert_ne!(engine(&repo, &repo.root).unwrap(), initial);
    quiet(finish(&mut first));
    let (_second, gate, running) = gated(&repo, &key);
    save(&repo, &key, running);
    let mut waiter = Waiter::parked_for(&repo, "Stop", LONG);
    drop(gate);
    woke(finish(&mut waiter));
    assert!(!text(&batch(&repo)).contains("intentional"));
}
