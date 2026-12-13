use super::*;
use std::process::Command;

fn proof() -> Evidence {
    Evidence {
        domain: Domain {
            boot: [5; 16],
            dev: 4,
            ino: 42,
        },
        origin_ns: 7_000_000_000,
        epoch_ms: 10_000,
        started_ms: 9_000,
    }
}

fn sample(tick_ns: u64) -> Sample {
    let before = Instant::now();
    Sample {
        domain: proof().domain,
        tick_ns,
        before,
        after: before,
    }
}

#[test]
fn charges_setup_work_and_transit_once_including_sub_ms() {
    let proof = proof();
    // 1 s of pre-entry setup, then 2 s reading input, Git and sleep,
    // a frozen handoff and 500.999999 ms before the service joins.
    let freeze_ns = proof.origin_ns + 2_000_000_000;
    let sample = sample(freeze_ns + 500_999_999);
    let before = sample.before;
    let local = proof.at(sample, freeze_ns).unwrap();
    assert_eq!(local.evidence.started_ms, 9_000);
    assert_eq!(local.evidence.epoch_ms, 10_000);
    assert_eq!(before - local.anchor, Duration::from_nanos(2_500_999_999));
    assert_eq!(
        local.deadline - before,
        Duration::from_nanos(3_596_499_000_001)
    );
}

#[test]
fn no_credit_for_future_start_or_invalid_date() {
    let entry = Entry::capture().unwrap();
    let epoch = entry.epoch_ms;
    let local = entry.start((epoch + 9_000) as i64).unwrap();
    assert_eq!(local.evidence.started_ms, epoch);
    assert_eq!(local.deadline - local.anchor, Duration::from_secs(3_600));
    for value in [-1, 0, squeal_json::MAX_SAFE_INTEGER + 1] {
        assert!(Entry::capture().unwrap().start(value).is_err());
    }
}

#[test]
fn rejects_other_boot_namespace_or_reversed_ticks() {
    let proof = proof();
    let freeze = proof.origin_ns + 200;
    for domain in [
        Domain {
            boot: [9; 16],
            ..proof.domain
        },
        Domain {
            dev: 0,
            ..proof.domain
        },
        Domain {
            ino: 43,
            ..proof.domain
        },
    ] {
        let wrong = Sample {
            domain,
            ..sample(freeze)
        };
        assert!(proof.at(wrong, freeze).is_err());
    }
    assert!(
        proof
            .at(sample(proof.origin_ns - 1), proof.origin_ns)
            .is_err()
    );
    assert!(proof.at(sample(freeze), proof.origin_ns - 1).is_err());
    assert!(proof.at(sample(freeze - 1), freeze).is_err());
    assert!(proof.at(sample(freeze), freeze).is_ok());
}

#[test]
fn refuses_missing_or_overflowing_origin_and_noncanonical_start() {
    for bad in [
        Evidence {
            origin_ns: 0,
            ..proof()
        },
        Evidence {
            origin_ns: u64::MAX,
            ..proof()
        },
        Evidence {
            epoch_ms: 0,
            started_ms: 0,
            ..proof()
        },
        Evidence {
            started_ms: 10_001,
            ..proof()
        },
        Evidence {
            started_ms: u64::MAX,
            epoch_ms: u64::MAX,
            ..proof()
        },
        Evidence {
            started_ms: 0,
            epoch_ms: LIMIT_MS + 1,
            ..proof()
        },
        Evidence {
            started_ms: 0,
            epoch_ms: LIMIT_MS,
            ..proof()
        },
    ] {
        assert!(bad.expiry_ns().is_err());
    }
}

#[test]
fn refuses_late_uncertain_or_reversed_instant_bracket() {
    let proof = proof();
    let end = proof.expiry_ns().unwrap();
    for tick in [end, end + 1] {
        assert!(
            matches!(proof.at(sample(tick), end - 1), Err(e) if e.kind() == ErrorKind::TimedOut)
        );
    }
    let last = sample(end - 1);
    let late = Sample {
        after: last.before + Duration::from_nanos(1),
        ..last
    };
    assert!(proof.at(late, end - 1).is_err());
    assert!(proof.at(last, end - 1).is_ok());
    let mut reversed = sample(proof.origin_ns);
    reversed.before += Duration::from_nanos(1);
    assert!(proof.at(reversed, proof.origin_ns).is_err());
    let mut wide = sample(proof.origin_ns);
    wide.after += Duration::from_millis(1);
    assert!(proof.at(wide, proof.origin_ns).is_err());
}

#[test]
fn crosses_exec() {
    const INPUT: &str = "SQUEAL_CLOCK_TEST_INPUT";
    const MARKER: &str = "accepted local clock";
    if let Ok(input) = std::env::var(INPUT) {
        let mut words = input.split(' ');
        let boot = words.next().unwrap().parse::<u128>().unwrap().to_be_bytes();
        let mut next = || words.next().unwrap().parse::<u64>().unwrap();
        let proof = Evidence {
            domain: Domain {
                boot,
                dev: next(),
                ino: next(),
            },
            origin_ns: next(),
            epoch_ms: next(),
            started_ms: next(),
        };
        let freeze = next();
        let received = Sample::read().unwrap();
        std::thread::sleep(Duration::from_millis(5));
        let local = proof.resume(freeze).unwrap();
        assert!(local.anchor + Duration::from_nanos(freeze - proof.origin_ns) <= received.before);
        assert_eq!(local.evidence.epoch_ms, 10_000); // Not the child's wall clock.
        assert_eq!(local.deadline - local.anchor, Duration::from_secs(3_599));
        assert!(local.freeze_ns().unwrap() > freeze);
        // Both platforms must actually use the Instant timebase. Bound the
        // tick delta by the two brackets, not a scheduler timing tolerance.
        let end = Sample::read().unwrap();
        let elapsed = Duration::from_nanos(end.tick_ns - received.tick_ns);
        assert!(end.before - received.after <= elapsed);
        assert!(elapsed <= end.after - received.before);
        println!("{MARKER}");
        return;
    }
    let mut entry = Entry::capture().unwrap();
    entry.epoch_ms = 10_000;
    let local = entry.start(9_000).unwrap();
    let p = local.evidence;
    let freeze = local.freeze_ns().unwrap();
    let child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            std::thread::current().name().unwrap(),
            "--nocapture",
        ])
        .env_clear()
        .env(
            INPUT,
            format!(
                "{} {} {} {} {} {} {}",
                u128::from_be_bytes(p.domain.boot),
                p.domain.dev,
                p.domain.ino,
                p.origin_ns,
                p.epoch_ms,
                p.started_ms,
                freeze
            ),
        )
        .output()
        .unwrap();
    assert!(child.status.success());
    assert!(String::from_utf8_lossy(&child.stdout).contains(MARKER));
}
