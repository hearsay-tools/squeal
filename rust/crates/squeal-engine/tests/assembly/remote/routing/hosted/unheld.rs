//! 032-556 with 032-551: what the shared pool hears of runs that start here
//! while it cannot be used, after the remote machine was lost.
use super::*;

fn lost(name: &str) -> (Scratch, Owner, Value) {
    let t = Scratch::new(name);
    fs::write(t.0.join("local-peer"), "").unwrap();
    let mut o = Owner::new(Cap::Two, true);
    o.agent.broken = true;
    let peer = peer(&t, object! {"holdHere"=>true});
    (t, o, peer)
}
fn engine(t: &Scratch, o: &Owner, peer: Value) -> WorktreeEngine {
    let e = with_capacity(t, entry("local", "local"), peer, Some(&o.seat));
    e.wake_remote(true).unwrap();
    e
}

/// The returned dispatch states nothing. Its files start here as any other
/// queued files: they ask the pool, and are stated once until their ack.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_returned_run_is_stated_once_when_it_starts_here() {
    let (t, mut o, peer) = lost("hosted-unheld-return");
    fs::write(t.0.join("lose-admit"), "").unwrap();
    let mut e = engine(&t, &o, peer);
    o.returned(&t, &mut e);
    let sent = o.agent.stated.clone();
    o.until(&t, &mut e, |_| calls(&t).contains(" held"));
    let asked = o.agent.demands.clone();
    // The pool works again, and the run still goes on.
    o.agent.broken = false;
    o.idle(&t, &mut e, 100);
    // Compared after the end: a panic beside a held run does not return.
    let held = (o.usage(), o.agent.held());
    let running = o.agent.stated.clone();
    e.cancel().unwrap();
    let b = o.next(&t, &mut e);
    assert_eq!(b.end, End::Cancelled, "{b:?}");
    // The next run holds permits, so the statement ends and stays so.
    let batches = o.all(&t, &mut e);
    whole(&t, &batches);
    assert_eq!(o.at_result, Some((local(2), 2)));
    o.until(&t, &mut e, |o| o.usage() == local(0) && o.agent.held() == 0);
    e.shutdown().unwrap();
    assert!(sent.is_empty(), "nothing ran here yet: {sent:?}");
    let planned = [(Purpose::Planner, 2, 2, host::Kind::Backlog)];
    assert_eq!(asked, planned, "it asked as any other run");
    assert_eq!(held, (local(2), 0));
    assert_eq!((running, o.agent.stated), (vec![2], vec![2, 0]));
}
