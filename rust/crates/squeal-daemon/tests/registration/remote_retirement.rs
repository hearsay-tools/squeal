//! Keep the real remote result and both writers. Only the owner and Code
//! queue are gated, so the two cuts do not depend on SQLite or poll speed.
use super::*;
use crate::writer;
use squeal_store::StoreKind;
use std::sync::Once;

fn held_main(repo: &Repo, settings: Settings) -> (Handle, String, mpsc::Sender<()>) {
    let (mut pool, _) = single_slot(repo);
    let (pause, release) = gate();
    let (signal, rx) = mpsc::channel();
    let first = Once::new();
    install(&mut pool, move |cut, j| {
        if first.is_completed() || j.engine().pending_run().is_none() {
            return;
        }
        match cut {
            Cut::BeforePoll => {
                let records = j.engine().pending_coverage();
                assert_eq!(records.len(), 1);
                signal.send(records[0].0.clone()).unwrap();
            }
            // The first poll only submits Main. Stop is checked after Pending,
            // not between BeforePoll and the poll that would collect Main.
            Cut::Pending => first.call_once(&pause),
            _ => (),
        }
    });
    let h = pool.start(settings).unwrap();
    let key = rx.recv_timeout(Duration::from_secs(10)).unwrap();
    wait(|| {
        repo.read(|tx| {
            tx.query_row(
                "SELECT count(*)=2 FROM known_states JOIN checks ON check_id=checks.id
                 WHERE kind='file'",
                [],
                |r| r.get(0),
            )
        })
    });
    assert!(repo.read(|tx| tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM results WHERE key=?)",
        [&key],
        |r| r.get::<_, bool>(0)
    )));
    (h, key, release)
}

fn coverage(repo: &Repo) -> Vec<String> {
    writer::snapshot(&repo.scratch, StoreKind::Code, |tx| {
        tx.prepare("SELECT result_key FROM coverage")?
            .query_map([], |r| r.get(0))?
            .collect()
    })
    .unwrap()
}

#[test]
#[ignore = "requires paired Node executables"]
fn retirement_before_code_submission_leaves_only_main() {
    let (repo, settings) = remote_fixture::fixture("not-run", false, "remote");
    let (h, _, release) = held_main(&repo, settings);
    h.stop();
    release.send(()).unwrap();
    assert!(!h.retire(end()).unwrap().failed);
    assert!(coverage(&repo).is_empty());
}

#[test]
#[ignore = "requires paired Node executables"]
fn retirement_after_code_submission_fences_the_record() {
    let (repo, settings) = remote_fixture::fixture("not-run", false, "remote");
    let (h, key, release) = held_main(&repo, settings);
    let code = repo.writer.code().unwrap();
    let (block, unblock) = gate();
    drop(
        code.submit(Job::new("gate", Priority::Edit, move |_| {
            block();
            Ok(())
        }))
        .unwrap(),
    );
    wait(|| {
        let stats = code.stats();
        stats.active && stats.depth == 0
    });
    release.send(()).unwrap();
    wait(|| code.stats().depth == 1); // The sidecar is queued but cannot commit.
    h.stop();
    wait(|| code.stats().depth == 2); // Retirement queued its fence behind it.
    assert!(!h.finished());
    assert!(coverage(&repo).is_empty());
    unblock.send(()).unwrap();
    assert!(!h.retire(end()).unwrap().failed);
    assert_eq!(code.stats().fences, 1);
    assert_eq!(coverage(&repo), [key]);
}
