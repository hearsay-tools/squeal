use super::*;

#[test]
fn charges_setup_work_and_transit_once_including_sub_ms() {
    let mut entry = Entry::capture().unwrap();
    entry.epoch_ms = 10_000;
    let proof = entry.start(9_000).unwrap().evidence;
    let mut sample = Sample::read().unwrap();
    sample.tick_ns = proof.origin_ns + 2_500_999_999;
    let before = sample.before;
    let local = proof.at(sample, proof.origin_ns).unwrap();
    assert_eq!(local.evidence.started_ms, 9_000);
    assert_eq!(local.evidence.epoch_ms, 10_000);
    assert_eq!(before - local.anchor, Duration::from_nanos(2_500_999_999));
    assert_eq!(
        local.deadline - before,
        Duration::from_nanos(3_596_499_000_001)
    );
}
