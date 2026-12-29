//! 032-1114: clean restart with a predecessor's unsettled file, not a new edit.
use super::*;

pub(super) fn mark(repo: &Repo, phase: &'static str) {
    let mut ticket = repo
        .writer
        .submit(Job::new(id(repo), Priority::Edit, move |tx| {
            tx.execute(
                "UPDATE test_file_keys SET pending=? WHERE path='x.test.mjs'",
                [phase],
            )
        }))
        .unwrap();
    wait(|| match ticket.poll() {
        None => false,
        Some(Completion::Committed(1)) => true,
        other => panic!("{other:?}"),
    });
}

fn automatic(phase: &'static str, enabled: bool) {
    let repo = Repo::live(OK, false);
    fs::write(repo.root.join("y.test.mjs"), OK).unwrap();
    save(&repo);
    let owners = owners(&repo);
    let first = owners.start(settings(&repo.root)).unwrap();
    wait(|| first.last().is_ok_and(|o| o.ready));
    assert!(!first.retire(end()).unwrap().failed);
    assert_eq!(count(&repo), 0);
    mark(&repo, phase);
    let s = listing(&repo, enabled, false);
    let home = s.home.clone();
    fs::write(home.join("exec"), "").unwrap();
    fs::write(home.join("release"), "").unwrap();
    let h = owners.start(s).unwrap();
    wait(|| home.join("entered").exists());
    wait(|| count(&repo) > 0);
    wait(|| h.last().is_ok_and(|o| o.ready && !o.running));
    let v = h.status(true, end()).unwrap().detail.unwrap();
    assert_eq!(v.files.len(), 2);
    for f in &v.files {
        assert_eq!(f.current, f.file.path == "x.test.mjs", "{v:?}");
    }
    assert!(!h.retire(end()).unwrap().failed);
    assert_eq!(count(&repo), 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn queued_automatic_wakes_without_listing() {
    automatic("queued", false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn abandoned_claim_wakes_after_listing() {
    automatic("running", true);
}

pub(super) fn save(repo: &Repo) {
    crate::common::git(&repo.root, &["add", "."]);
    crate::common::git(&repo.root, &["commit", "-qm", "before restart"]);
}

#[test]
#[ignore = "requires paired Node executables"]
fn manual_only_does_not_wake() {
    for enabled in [false, true] {
        let repo = Repo::live(OK, enabled);
        let config = repo.root.join("squeal.config.json");
        let text = fs::read_to_string(&config).unwrap().replacen('{',
            r#"{"checks":[{"name":"browser","runner":"nodeTest","tests":["x.test.mjs"],"at":"manual"}],"#, 1);
        fs::write(config, text).unwrap();
        save(&repo);
        let owners = owners(&repo);
        let first = owners.start(settings(&repo.root)).unwrap();
        wait(|| first.last().is_ok_and(|o| o.ready));
        assert!(!first.retire(end()).unwrap().failed);
        mark(&repo, "queued");
        let s = listing(&repo, enabled, false);
        let home = s.home.clone();
        let h = owners.start(s).unwrap();
        if enabled {
            wait(|| h.last().is_ok_and(|o| o.ready));
        } else {
            wait(|| read(&repo, &format!("remote-summary:{}", id(&repo))).is_some());
            std::thread::sleep(Duration::from_millis(450));
        }
        assert!(!home.join("entered").exists());
        assert!(!h.retire(end()).unwrap().failed);
        assert_eq!(count(&repo), 0);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn absent_file_does_not_wake() {
    let repo = Repo::live(OK, false);
    let owners = owners(&repo);
    let first = owners.start(settings(&repo.root)).unwrap();
    wait(|| first.last().is_ok_and(|o| o.ready));
    assert!(!first.retire(end()).unwrap().failed);
    mark(&repo, "queued");
    fs::remove_file(repo.root.join("x.test.mjs")).unwrap();
    save(&repo);
    let s = listing(&repo, false, false);
    let home = s.home.clone();
    let h = owners.start(s).unwrap();
    wait(|| read(&repo, &format!("remote-summary:{}", id(&repo))).is_some());
    std::thread::sleep(Duration::from_millis(450));
    assert!(!home.join("entered").exists());
    assert!(!h.retire(end()).unwrap().failed);
    assert_eq!(count(&repo), 0);
}
