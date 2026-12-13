use super::*;
use crate::service::{HistoryAccess, HistoryRequest};

// The writer drops the job's captures after COMMIT. Pause there, outside
// SQL, so the change queued next cannot be seen by the pre-submit recheck.
struct Pause(mpsc::Receiver<()>);
impl Drop for Pause {
    fn drop(&mut self) {
        self.0.recv_timeout(Duration::from_secs(4)).unwrap();
    }
}

fn race(ctx: &mut Live<'_>, effect: impl FnOnce(&mut Live<'_>) -> Result<()>) -> Result<()> {
    let (c, p) = ctx.pins.clone().unwrap();
    let book = ctx.book;
    let id = ctx.key.identity().worktree_id.clone();
    let (release, rx) = mpsc::sync_channel(1);
    let pause = Pause(rx);
    let _pause = book
        .synchronize(&p, end(), move |_| {
            let _keep = &pause;
            Ok(())
        })
        .unwrap();
    let mut changed = book.synchronize(&p, end(), move |tx| {
        tx.execute("INSERT INTO meta VALUES('daemon-stopped:'||?,'{\"at\":5,\"tree\":null,\"untilStart\":true}')", [&id])
    }).unwrap();
    let result = thread::scope(|scope| {
        scope.spawn(|| {
            wait(|| book.quiescent(&p) == Err(receipts::Error::Busy));
            release.send(()).unwrap();
        });
        effect(ctx)
    });
    let change = changed.poll();
    assert!(
        matches!(change, Some(writer::Completion::Committed(1))),
        "{change:?}"
    );
    let holds = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| Ok(c.turn(tx)?.holds)).unwrap();
    assert_eq!(holds, 0);
    assert_eq!(result, Err(Refusal::Conflict));
    assert_eq!(book.quiescent(&p), Ok(()));
    result
}

#[test]
fn peer_rejects_a_stop_change_inside_the_immediate_job() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", Some(open(s, &f.settings)));
    let result = HistoryAccess(s).admit(
        &f.settings,
        &hook,
        HistoryRequest::Prepare(None),
        end(),
        |h| {
            race(h.call()?, |ctx| {
                assert_eq!(
                    immediate(ctx, Write::CountHold { holds: 0 }, |_| Ok(true))?,
                    Applied::Done
                );
                Ok(())
            })?;
            Ok(object! {})
        },
    );
    assert_eq!(result, Err(Refusal::Conflict));
}
