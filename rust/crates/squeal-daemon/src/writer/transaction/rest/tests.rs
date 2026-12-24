use super::super::store;
use super::*;
use crate::writer::{Priority, Writer};
use std::{cell::Cell, path::Path, process::Command};

/// The gaps of a rest in which another one can write.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Sample,
    CleanUp,
    End,
}
type Hook = Box<dyn Fn(Step)>;
thread_local!(static AT: Cell<Option<Hook>> = const { Cell::new(None) });
pub fn at(step: Step) {
    if let Some(hook) = AT.take() {
        hook(step);
        AT.set(Some(hook));
    }
}

/// Whether the writer still trusts the rows in an edit that comes while it
/// cleans up, when `meanwhile` happens in the gaps of that rest.
fn trusted(meanwhile: impl Fn(Step, &Path) + 'static) -> bool {
    let (_tmp, scratch, store) = store();
    let path = scratch.database(StoreKind::Main).unwrap();
    let queue = Arc::new(Queue::default());
    let worker = Worker {
        db: Some(store.writer(true).unwrap()),
        fence: Fence::register(&scratch, &store).unwrap(),
        store,
        queue: &queue,
        rested: None,
    };
    let writer = Writer(queue.clone(), None);
    let ask = || {
        let job = Job::journal("w", Priority::Ledger, |tx, trusted| {
            // The clean-up has a log to move into the store's file.
            tx.execute("INSERT OR REPLACE INTO meta VALUES ('own','1')", [])?;
            Ok((trusted, Effect::Verified { alone: true }))
        });
        writer.submit(job).unwrap()
    };
    let first = ask();
    let edit = Arc::new(Mutex::new(None));
    let slot = edit.clone();
    let ends = writer.clone();
    AT.set(Some(Box::new(move |step| {
        if step == Step::CleanUp {
            let job = Job::journal("w", Priority::Ledger, |_, trusted| {
                Ok((trusted, Effect::Unchanged))
            });
            *slot.lock().unwrap() = Some(ends.submit(job).unwrap());
            ends.0.close();
        }
        meanwhile(step, &path);
    })));
    queue.run(worker).unwrap();
    AT.take();
    let said = |ticket: crate::writer::Ticket<bool>| {
        let end = Instant::now() + Duration::from_secs(5);
        match ticket.wait_until(end) {
            Completion::Committed(trusted) => trusted,
            other => panic!("{other:?}"),
        }
    };
    assert!(!said(first));
    assert_eq!(queue.stats().shrinks, 1);
    said(edit.lock().unwrap().take().unwrap())
}

#[test]
fn an_edit_that_ends_the_rest_during_the_clean_up_trusts_the_rows() {
    assert!(trusted(|_, _| ()));
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_write_of_another_process_in_any_gap_of_a_rest_ends_the_trust() {
    for gap in [Step::Sample, Step::CleanUp, Step::End] {
        let trusted = trusted(move |step, path| {
            if step == gap {
                let sql = "INSERT INTO meta VALUES ('foreign','1')";
                let run = "new (require('node:sqlite').DatabaseSync)(process.argv[1]).exec(process.argv[2])";
                let node = std::env::var("SQUEAL_NODE").unwrap();
                let mut node = Command::new(node);
                let done = node.args(["-e", run]).arg(path).arg(sql).output().unwrap();
                assert!(done.status.success(), "{done:?}");
            }
        });
        assert!(!trusted, "{gap:?}");
    }
}
