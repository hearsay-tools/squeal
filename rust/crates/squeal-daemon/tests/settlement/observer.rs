//! 032-192. One RecordWait synchronization, not a credential per poll.
use super::*;
use sha2::{Digest, Sha256};
use squeal_daemon::settlement::observer::Binding;

fn binding() -> Binding {
    Binding {
        digest: [1; 32],
        clock: [2; 32],
        boot: [4; 16],
        now_ns: 1,
        expires_ns: 60_000_000_001,
        sampled: Instant::now(),
    }
}

#[test]
fn lost_reply_cannot_reopen_a_committed_burn() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let (p, issued) = r
        .book
        .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(true))
        .unwrap();
    assert!(issued.a != issued.b);
    let burn = |secret, binding| {
        r.book
            .consume_observer(&p, &turn, binding, secret, end(), |_| Ok(true))
    };
    assert!(burn(issued.b, binding()).is_err());
    assert!(burn([0; 32], binding()).is_err());
    assert!(
        burn(
            issued.a,
            Binding {
                digest: [3; 32],
                ..binding()
            }
        )
        .is_err()
    );
    let (_, commitment) = burn(issued.a, binding()).unwrap();
    assert!(commitment == <[u8; 32]>::from(Sha256::digest(issued.b)));
    assert!(burn(issued.a, binding()).is_err());
    assert!(
        r.read(|tx| c.read(tx, Slot::StopWait))
            .waits(Harness::ClaudeCode)
    );
}
