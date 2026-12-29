//! 032-1159: two siblings post results for the same file at different keys
//! after the first lookup but before its publication. No CI ref is configured.
use super::*;

fn three(repo: &Repo) -> Owners {
    let capacity =
        squeal_scheduler::capacity::Capacity::new(1.try_into().unwrap(), 3.try_into().unwrap());
    Owners::new(
        repo.scratch.clone(),
        repo.writer.clone(),
        capacity,
        temp(repo),
        Duration::from_secs(30),
    )
    .unwrap()
}

fn sibling_posts(matching_first: bool) {
    let (two, release) = Two::paused(FAIL, three, |_, _, _| {});
    let third = two.peer.with_file_name("third");
    crate::common::git(
        &two.repo.root,
        &["worktree", "add", "-q", "--detach", "../third"],
    );
    fs::create_dir(third.join("node_modules")).unwrap();
    fs::write(third.join(A), FAIL).unwrap();
    fs::write(third.join(X), PASS).unwrap();
    let other = two.pool.start(settings(&third)).unwrap();
    ready(&other);
    let mut donors = [&two.there, &other];
    if !matching_first {
        donors.reverse();
    }
    for donor in donors {
        run(donor, A);
        run(donor, X);
    }
    for name in [A, X] {
        assert_ne!(file(&two.there, name).key, file(&other, name).key);
    }
    release.send(()).unwrap();
    ready(&two.here);
    wait(|| file(&two.here, A).current);
    assert_eq!(from(&file(&two.here, A)), id(&two.repo.root));
    wait(|| {
        let x = file(&two.here, X);
        // 001-170: a sibling's failure never counts here without our own run.
        assert!(x.known.is_none() || from(&x) == id(&two.peer));
        x.current && !x.looks_again
    });
    assert!(
        file(&two.here, X)
            .known
            .unwrap()
            .states
            .iter()
            .any(|s| s.outcome == Outcome::Fail)
    );
    assert!(!other.retire(end()).unwrap().failed);
    two.end();
}

#[test]
#[ignore = "requires paired Node executables"]
fn matching_key_arrives_first() {
    sibling_posts(true);
}

#[test]
#[ignore = "requires paired Node executables"]
fn matching_key_arrives_last() {
    sibling_posts(false);
}
