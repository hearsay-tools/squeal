//! 032-1376: the hook that asked first has gone before the engine looked. Each
//! session hears of the commit all the same, and only once.
use super::*;

const SESSIONS: [&str; 2] = ["s", "other"];

fn batch(f: &Fixture, t: &Tree, session: &str) -> String {
    let tool = Event::PostToolBatch { edited: true };
    let mut hook = super::super::event(Harness::ClaudeCode, "main", None, tool);
    hook.session = session.into();
    // One wait in vain ends the asking for a while (032-716).
    t.handle(f).unpause(&format!("{session}\nmain\ncommit"));
    let Ok(Reply::Answer { answer, report, .. }) = t.hook(f, &hook) else {
        return String::new();
    };
    if let Some(report) = report {
        t.accept(f, &hook, report);
    }
    match answer {
        Answer::Context(text) => text.as_str().unwrap().into(),
        _ => String::new(),
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_commit_whose_hook_has_gone_is_told_once_to_each_session() {
    let (f, t) = grouped();
    // The other session registers, and has nothing more to hear.
    wait(|| batch(&f, &t, SESSIONS[1]).is_empty());
    let commit = ["commit", "-q", "--allow-empty", "-m", "the agent's"];
    repo::git(&t.root, &commit);
    let head = squeal_presence::read_git_head(&t.root).unwrap().unwrap();
    let gone = Instant::now() + Duration::from_millis(1);
    t.handle(&f).sync_on_head_move(gone);
    let stored = || {
        let sql = "SELECT EXISTS(SELECT 1 FROM meta WHERE key LIKE 'commit-reports:%'
            AND json_extract(value,'$.seen')=?)";
        writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
            tx.query_row(sql, [&head], |r| r.get::<_, bool>(0))
        })
        .unwrap()
    };
    wait(stored);
    let line = format!("Commit {}", &head[..7]);
    let mut told = [String::new(), String::new()];
    wait(|| {
        for (told, session) in told.iter_mut().zip(SESSIONS) {
            *told += &batch(&f, &t, session);
        }
        told.iter().all(|t| t.contains(&line))
    });
    for _ in 0..5 {
        for (told, session) in told.iter_mut().zip(SESSIONS) {
            *told += &batch(&f, &t, session);
        }
    }
    for told in told {
        assert_eq!(told.matches(&line).count(), 1, "{told}");
    }
}

/// Nobody waits for the look any more. The next hook is not refused for it.
#[test]
#[ignore = "requires paired Node executables"]
fn the_look_for_a_commit_gives_way_to_a_hook() {
    let (f, t) = grouped();
    let handle = t.handle(&f);
    wait(|| handle.fresh(end()).is_ok_and(|e| e.fresh));
    let before = t.held("testFiles");
    t.hold("testFiles");
    let commit = ["commit", "-q", "--allow-empty", "-m", "the agent's"];
    repo::git(&t.root, &commit);
    handle.sync_on_head_move(Instant::now() + Duration::from_millis(1));
    wait(|| t.held("testFiles") > before);
    let soon = Instant::now() + Duration::from_millis(100);
    let refused = handle.fresh(soon).err().map(|e| e.kind());
    assert_eq!(refused, Some(std::io::ErrorKind::TimedOut));
    t.release("testFiles");
    wait(|| handle.fresh(end()).is_ok_and(|e| e.fresh));
}
