//! 032-1104: attended sessions with a waiter, but nothing pending at Stop.
use super::*;
use crate::daemon::{call, saturation::CLONE};

fn empty_stop(repo: &Repo, key: &Key) {
    let idle = turn(repo, key).1.idle.expect("idle at Stop");
    assert!(idle.files.is_empty() && !idle.new_files);
}

fn sibling_at(repo: &Fixture, n: usize) -> (PathBuf, Waiter) {
    let name = format!("tree-{n}");
    let dir = repo.runtime.join(&name);
    git(
        repo,
        &["worktree", "add", "--detach", "-q", dir.to_str().unwrap()],
    );
    fs::create_dir(dir.join("node_modules")).unwrap();
    repo.roots.borrow_mut().push(dir.clone());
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
    assert!(text(&out).contains("registered at revision"), "{out:?}");
    if n == 33 {
        println!("{name} first SessionStart {took:?}: {out:?}");
    }
    let id = worktree_id_of_real_path(dir.to_str().unwrap());
    until("peer snapshot", repo, || {
        db(repo)
            .query_row(
                "SELECT hash FROM file_hashes WHERE worktree_id=? AND path='x.test.mjs'",
                [&id],
                |r| r.get::<_, String>(0),
            )
            .is_ok()
    });
    quiet(hook("stop", "Stop").output());
    empty_stop(repo, &Key::new(&id, &name, "main").unwrap());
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
    empty_stop(&repo, &key);
    let mut first = Waiter::parked_for(&repo, "Stop", "3540000");
    let initial = engine(&repo, &repo.root).unwrap();
    let mut peers: Vec<_> = (2..=32).map(|n| sibling_at(&repo, n)).collect();
    {
    let path=repo.runtime.join("counts");
    let prior=fs::read(&path).unwrap().len();
    let started=Instant::now();
    thread::sleep(Duration::from_secs(10));
    let now=fs::read(&path).unwrap();
    let n=|b:u8| now[prior..].iter().filter(|&&c|c==b).count();
    println!("sample {:?}: {} poll, {} locate, {} other request, {} socket opens",started.elapsed(),n(b'p'),n(b'l'),n(b'x'),n(b'o'));
    }
    assert!(alive(&mut first));
    assert_eq!(waiter_lock::state(&layout, &key).unwrap(), State::Held);
    assert!(peers.iter_mut().all(|(_, waiter)| alive(waiter)));
    let roots = || {
        call(&layout, &pong(&repo), Request::Stats)["roots"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(roots(), 32);
    println!("32 waiters parked over 32 registrations");
    // Keep the peers within their discovery grace so the victim is known,
    // even if the oldest waiter is inside a Poll at the first attempt.
    let owner = pong(&repo);
    for (root, _) in &peers {
        call(&layout, &owner, Request::Locate(root.clone()));
    }
    peers.push(sibling_at(&repo, 33));
    assert!(engine(&repo, &peers.last().unwrap().0).is_some());
    assert!(engine(&repo, &repo.root).is_none());
    {
    let path=repo.runtime.join("counts");
    let prior=fs::read(&path).unwrap().len();
    let started=Instant::now();
    thread::sleep(Duration::from_secs(10));
    let now=fs::read(&path).unwrap();
    let n=|b:u8| now[prior..].iter().filter(|&&c|c==b).count();
    println!("sample {:?}: {} poll, {} locate, {} other request, {} socket opens",started.elapsed(),n(b'p'),n(b'l'),n(b'x'),n(b'o'));
    }
    assert!(alive(&mut first));
    assert_eq!(waiter_lock::state(&layout, &key).unwrap(), State::Held);
    assert!(engine(&repo, &repo.root).is_none());

    // The old Stop owed nothing. A prompt brings the watch back; ordinary
    // hooks tell the edit made in the gap once its validation finishes.
    fs::write(repo.root.join("x.test.mjs"), FAILING).unwrap();
    let out = claude(&repo, "user-prompt-submit", "UserPromptSubmit", object! {});
    println!("returning prompt: {out:?}");
    assert_ne!(engine(&repo, &repo.root).unwrap(), initial);
    quiet(finish(&mut first));
    if text(&out).contains("intentional") {
        for _ in 0..3 {
            assert!(!text(&batch(&repo)).contains("intentional"));
        }
    } else {
        let reports = told(&repo, Duration::from_secs(30));
        println!("reports: {reports:?}");
        assert_eq!(reports.len(), 1, "{}", evidence(&repo, &reports));
    }

    // The 32 other waiters still own their locks. A restart of this one
    // root must not cause any of them to register theirs.
    assert!(peers.iter_mut().all(|(_, waiter)| alive(waiter)));
    kill(&repo);
    start(&repo);
    thread::sleep(Duration::from_secs(2));
    assert_ne!(pong(&repo).incarnation, owner.incarnation);
    assert!(peers.iter_mut().all(|(_, waiter)| alive(waiter)));
    println!("after SIGKILL and start: {} registrations", roots());
    assert_eq!(roots(), 1);
    assert!(registered(&repo));
}
