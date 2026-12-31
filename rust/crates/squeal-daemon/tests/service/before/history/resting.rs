//! 032-997: on a resting root the hook before an edit does not lose to another
//! session. Refused, it let the edit through.
use super::*;
use crate::socket::native::{Operation, Prior, Route};
use std::sync::atomic::{AtomicBool, Ordering};

/// The edit's own admission, with its turn, and what it denies.
fn denies(f: &Fixture, g: &Generation) -> (String, ReportId) {
    let mut stamp = None;
    HistoryAccess(&f.service)
        .admit(
            &f.settings,
            &edit(&f.settings),
            HistoryRequest::Prepare(None),
            end(),
            |h| {
                let c = &h.pins.as_ref().unwrap().0;
                let turn =
                    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| c.turn_stamp(tx));
                stamp = Some(turn.unwrap().stamp(None));
                Ok(object! {})
            },
        )
        .unwrap();
    let op = Operation::Admit {
        engine: None,
        prior: Prior::Expected(stamp.unwrap()),
    };
    let (route, reply) = native_hook(f, &edit(&f.settings), op).expect("the edit goes through");
    let Route::History(epoch) = route else {
        panic!("expected the peer epoch")
    };
    (epoch, denied(reply, g))
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_waits_for_other_requesters() {
    let (f, g) = regression();
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                let work = || {
                    std::thread::sleep(Duration::from_millis(3));
                    Ok(())
                };
                f.service.lifecycle.live_requester(end(), work).unwrap();
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        let edits = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for _ in 0..20 {
                let (epoch, report) = denies(&f, &g);
                vote(&f, &epoch, report, false).unwrap();
            }
        }));
        done.store(true, Ordering::Relaxed);
        edits.unwrap();
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_reads_again_when_the_store_moves() {
    let (f, g) = regression();
    let writer = f.service.writers[0].clone();
    crate::hook_read::AFTER_RECORDED.set(Some(Box::new(move || {
        let touch = Job::new("touch", Priority::Edit, |tx| {
            tx.execute("UPDATE main.known_states SET outcome=outcome", [])
        });
        let mut ticket = writer.submit(touch).unwrap();
        wait(|| match ticket.poll() {
            None => false,
            Some(writer::Completion::Committed(n)) => n > 0,
            _ => panic!("the store refused the write"),
        });
    })));
    let (epoch, report) = denies(&f, &g);
    assert!(crate::hook_read::AFTER_RECORDED.take().is_none());
    vote(&f, &epoch, report, true).unwrap();
}
