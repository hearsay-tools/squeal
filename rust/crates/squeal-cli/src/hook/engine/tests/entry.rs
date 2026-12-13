use super::*;
use std::{sync::mpsc, thread};

// The private writer owns both entry and lifetime until the reader releases
// the barrier. A failed assertion drops the sender rather than hanging it.
fn behind_writer(root: &Root, finish: impl FnOnce() + Send, read: impl FnOnce(mpsc::Sender<()>)) {
    thread::scope(|scope| {
        let (entered, ready) = mpsc::channel();
        let (release, barrier) = mpsc::channel();
        scope.spawn(move || {
            launch::with_private_entry(
                &root.scratch,
                select(root).deadline,
                || false,
                |_| {
                    let _owner = ServerGuard::acquire(&root.scratch).unwrap();
                    entered.send(()).unwrap();
                    match barrier.recv_timeout(Duration::from_secs(1)) {
                        Ok(()) => finish(),
                        Err(mpsc::RecvTimeoutError::Disconnected) => (),
                        Err(mpsc::RecvTimeoutError::Timeout) => panic!("reader stalled"),
                    }
                },
            )
            .unwrap();
        });
        ready.recv().unwrap();
        read(release);
    });
}

// Before lookup, before the first entry attempt, then after contention.
// Don't let the writer go until the probes queue. No sleeps in the reader.
fn release_on_contention(release: mpsc::Sender<()>) -> impl FnMut() -> bool {
    let mut checks = 0;
    move || {
        checks += 1;
        if checks == 3 {
            release.send(()).unwrap();
        }
        false
    }
}

#[test]
fn private_contention_spends_only_the_callers_remaining_budget() {
    let (_tmp, root) = fixture();
    behind_writer(
        &root,
        || {},
        |_release| {
            let by = Instant::now() + Duration::from_millis(50);
            let mut selection = Selection::new(&root, Path::new("/bin/false"), by);
            assert!(selection.lookup().is_err());
            assert!(
                Instant::now() >= by,
                "refused the private writer as teardown"
            );
        },
    );
}

#[test]
fn private_issue_yields_to_selection_before_deadline() {
    let (_tmp, root) = fixture();
    behind_writer(
        &root,
        || {
            // The waiting reader must not hold even the launch probe.
            let claim = File::open(root.scratch.launch_lock().unwrap()).unwrap();
            claim.try_lock().unwrap();
        },
        |release| {
            let mut selection = select(&root);
            let (client, id) = selection
                .lookup_checked(release_on_contention(release))
                .ok()
                .expect("private issue should not be mistaken for teardown");
            assert!(matches!(client.target, Target::Absent) && id.is_none());
            assert_eq!(client.deadline, selection.deadline);
            assert!(selection.owner().is_none());
        },
    );
}

#[test]
fn cancellation_stops_entry_while_private_writer_is_still_active() {
    let (_tmp, root) = fixture();
    behind_writer(
        &root,
        || {},
        |_release| {
            let mut checks = 0;
            let selected = select(&root).lookup_checked(|| {
                checks += 1;
                checks == 3
            });
            assert!(selected.is_err());
            assert_eq!(checks, 3);
        },
    );
}

#[test]
fn a_linked_root_that_moved_while_queued_is_not_absent() {
    let (_tmp, mut root) = fixture();
    link(&mut root);
    let moved = root.anchor.join("moved");
    behind_writer(
        &root,
        || fs::rename(&root.settings.root, &moved).unwrap(),
        |release| {
            assert!(
                select(&root)
                    .lookup_checked(release_on_contention(release))
                    .is_err()
            );
            assert!(moved.exists());
        },
    );
}

#[test]
fn absence_does_not_invalidate_a_suspended_private_receipt() {
    let (_tmp, root) = fixture();
    let path = root.scratch.socket().unwrap().with_extension("suspended");
    let file = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
    let signature = format!("squeal-dev:suspended:1:{}\n", root.scratch.clone_id());
    fs::write(file.path(), &signature).unwrap();
    file.into_temp_path().persist_noclobber(&path).unwrap();
    let witness = tempfile::TempPath::try_from_path(path).unwrap();
    let (client, _) = select(&root).lookup().ok().unwrap();
    assert!(matches!(client.target, Target::Absent));
    assert_eq!(fs::read_to_string(&witness).unwrap(), signature);
}
