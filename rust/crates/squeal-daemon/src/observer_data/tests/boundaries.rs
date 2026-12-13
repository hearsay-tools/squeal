use super::*;
use crate::observer_data::progress::{MAX_PROGRESS, Resumed};
use squeal_hooks::stop::{Daemon, Edits, MAX_ASKED_NAMES};

impl Case {
    fn resume(&self, bytes: &[u8], required: &Required<'_>) -> Option<Resumed> {
        self.authenticate(bytes)?.restore(
            &self.original()?,
            Some(self.second),
            WAIT,
            &current(),
            required,
        )
    }
    fn asked(&self, names: &[&str]) -> Option<Vec<u8>> {
        let mut machine = self.machine();
        let required = Required {
            tests: names,
            open_tests: names,
            ..Default::default()
        };
        let view = View {
            daemon: Daemon::Down,
            ..current()
        };
        assert!(matches!(
            machine.poll(10000, &view, &required),
            SlowAction::Pending(_)
        ));
        self.original()?
            .freeze(machine, Some(self.second), None, self.local())
    }
}

#[test]
fn limits_before_copying_or_retaining_names() {
    let c = Case::new();
    let overhead = c.asked(&["a"]).unwrap().len() - 1;
    let name = "a".repeat(MAX_PROGRESS - overhead);
    let exact = c.asked(&[&name]).unwrap();
    assert_eq!(exact.len(), MAX_PROGRESS);
    assert!(
        c.resume(
            &exact,
            &Required {
                tests: &[&name],
                ..groups()
            }
        )
        .is_some()
    );
    assert!(c.asked(&[&format!("{name}b")]).is_none());
    let mut too_big = exact;
    too_big.push(0);
    assert!(c.authenticate(&too_big).is_none());
    let names = (0..=MAX_ASKED_NAMES)
        .map(|i| format!("{i}"))
        .collect::<Vec<_>>();
    let all = names.iter().map(String::as_str).collect::<Vec<_>>();
    let exact = c.asked(&all[..MAX_ASKED_NAMES]).unwrap();
    assert!(
        c.resume(
            &exact,
            &Required {
                tests: &all,
                ..groups()
            }
        )
        .is_some()
    );
    assert!(c.asked(&all).is_none());
}

#[test]
fn authenticated_bytes_are_not_yet_admissible() {
    let mut c = Case::new();
    let bytes = c.asked(&["b", "a"]).unwrap();
    let n = bytes.len();
    // Two one-byte names sorted canonically. Offsets refer to v1 fixed fields.
    assert_eq!(bytes[n - 6], b'a');
    assert_eq!(bytes[n - 1], b'b');
    for at in [
        0,
        1,
        2,
        10,
        18,
        26,
        34,
        35,
        36,
        44,
        77,
        109,
        117,
        125,
        n - 10,
        n - 5,
        n - 1,
    ] {
        assert!(c.resume(&bytes[..at], &groups()).is_none());
    }
    for (offset, byte) in [
        (0, 2),
        (1, 3),
        (34, 2),
        (35, 9),
        (44, 0),
        (77, 0),
        (n - 14, 255),
        (n - 10, 255),
        (n - 1, 0),
        (n - 1, 255),
        (n - 1, b'a'),
    ] {
        let mut bad = bytes.clone();
        bad[offset] = byte;
        assert!(c.resume(&bad, &groups()).is_none(), "offset {offset}");
    }
    for (offset, value) in [
        (2, u64::MAX),
        (2, c.clock.origin_ns - 1),
        (10, 10000),
        (18, 1000000000),
        (26, f64::NAN.to_bits()),
        (26, WAIT.to_bits() + 1),
        (36, 9998),
        (109, 9999),
        (117, 10001),
    ] {
        let mut bad = bytes.clone();
        bad[offset..offset + 8].copy_from_slice(&value.to_be_bytes());
        assert!(c.resume(&bad, &groups()).is_none(), "offset {offset}");
    }
    let mut bad = bytes.clone();
    bad.swap(n - 1, n - 6);
    assert!(c.resume(&bad, &groups()).is_none());
    bad.push(0);
    assert!(c.authenticate(&bad).is_none());
    let auth = c.authenticate(&bytes).unwrap();
    c.policy.problems.push("different".into());
    assert!(
        auth.restore(
            &c.original().unwrap(),
            Some(c.second),
            WAIT,
            &current(),
            &groups()
        )
        .is_none()
    );
}

#[test]
fn waiting_has_no_stamp_and_git_must_complete_if_requested() {
    let c = Case::new();
    let original = c.original().unwrap();
    let freeze = |s, stamp, git| original.freeze(s, stamp, git, c.local());
    let waiting = freeze(c.machine(), None, None).unwrap();
    let resumed = c.resume(&waiting, &groups()).unwrap();
    assert!(resumed.handoff.is_none() && resumed.clean_head.is_none());
    assert!(freeze(c.machine(), Some(c.second), None).is_none());
    assert!(freeze(c.machine(), None, Some(None)).is_none());
    let mut s = c.machine();
    let view = View {
        edits: Edits {
            since: Some(0),
            registered_head: Some("HEAD"),
            ..Default::default()
        },
        ..current()
    };
    assert!(matches!(
        s.poll(10000, &view, &groups()),
        SlowAction::ReadTree { .. }
    ));
    assert!(freeze(s.clone(), Some(c.second), None).is_none());
    for head in [None, Some("a".repeat(40)), Some("B".repeat(64))] {
        let bytes = freeze(s.clone(), Some(c.second), Some(head.clone())).unwrap();
        let resumed = c.resume(&bytes, &groups()).unwrap();
        assert!(resumed.clean_head == Some(head));
        assert!(resumed.handoff == Some(c.second));
    }
    for bad in ["f".repeat(39), "g".repeat(40), "f".repeat(65)] {
        assert!(freeze(s.clone(), Some(c.second), Some(Some(bad))).is_none());
    }
}

#[test]
fn changed_in_transit_burns_once_and_intact_preserves_down_time() {
    let c = Case::new();
    let bytes = c.asked(&["a"]).unwrap();
    let mut other = bytes.clone();
    *other.last_mut().unwrap() = b'b';
    assert!(c.exchange(&bytes, &other).is_none());
    // New challenge for an independent intact transfer.
    let mut resumed = c.resume(&bytes, &groups()).unwrap();
    let down = View {
        daemon: Daemon::Down,
        ..current()
    };
    assert!(
        matches!(resumed.machine.poll(20000, &down, &groups()), SlowAction::TakeTurn(hold) if hold.waited_ms == Some(10000.0))
    );
    assert!(resumed.machine.into_progress().is_none());
}
