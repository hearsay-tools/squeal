//! 032-752: one writer per permit holder, even across a cancelled comparison.
use super::*;
use crate::assembly::host::facts::{At, Place, tests::bed::Bed};
use squeal_policy::Kind;

fn bed(kind: Kind) -> Bed {
    let place = if kind == Kind::Pytest {
        Place::PytestRouted
    } else {
        Place::JsRouted
    };
    let mut bed = Bed::new(
        At {
            place,
            runner: Some(kind),
        },
        "",
    );
    bed.wake();
    bed
}

#[test]
fn a_pass_cannot_clear_the_scan_permit() {
    let mut bed = bed(Kind::Vitest);
    let Some(Host::Routed(scan)) = bed.host_of_its_place() else {
        panic!()
    };
    let Host::Routed(pass) = scan.instance(&bed.e.remote, "beside:vitest").unwrap() else {
        panic!()
    };
    let permit = bed.e.remote().unwrap().listing_retry().unwrap();
    // Each holder owns one weak reference. Clearing another lane must
    // leave the scan’s reference in place.
    scan.retry.set(Some(&permit));
    pass.retry.set(None);
    assert_eq!(Arc::weak_count(&permit), 1);
}

#[test]
fn the_probe_template_and_each_quiet_comparison_have_their_own_holder() {
    let mut bed = bed(Kind::Pytest);
    let Some(Host::Routed(scan)) = bed.host_of_its_place() else {
        panic!()
    };
    let native = scan.native.as_ref().unwrap();
    let proof = native.peer_install(Weak::new(), Weak::new(), Value::Null);
    let Admission::PeerPython(peer) = proof.as_ref() else {
        panic!()
    };
    let permit = bed.e.remote().unwrap().listing_retry().unwrap();
    scan.retry.set(Some(&permit));
    peer.probe.retry.set(None);
    assert_eq!(Arc::weak_count(&permit), 1);
    let first = peer.probe_for(Some(&permit));
    let _next = peer.probe_for(None);
    assert_eq!(Arc::weak_count(&permit), 2);
    drop(first);
    assert_eq!(Arc::weak_count(&permit), 1);
}

#[test]
fn the_scan_consumes_the_timed_mark_at_admission() {
    let mut bed = bed(Kind::NodeTest);
    bed.e.remote.retry_discovery = true;
    bed.until(false, |b| b.e.state == State::Discover);
    assert!(bed.e.scan.retry.is_some());
    assert!(!bed.e.remote.retry_discovery);
    bed.end();
}
