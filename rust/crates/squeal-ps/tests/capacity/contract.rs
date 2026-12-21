//! The windows by hand-checked numbers, independent of the TypeScript recording.

use squeal_ps::capacity::CpuWindow;

use super::replay::{Seen, replay, scenario};

fn read(tree: Option<f64>, host: Option<f64>, processes: usize) -> Seen {
    Seen::Read(CpuWindow {
        tree,
        host,
        processes,
    })
}

fn open(tree: bool, host: bool) -> Seen {
    Seen::Open { tree, host }
}

/// Values with ticks of 10 ms are exact up to the last bit of a division.
fn close(seen: &[Seen], want: &[Seen]) {
    assert_eq!(seen.len(), want.len());
    let near = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() < 1e-12,
        (a, b) => a == b,
    };
    for (i, (s, w)) in seen.iter().zip(want).enumerate() {
        let same = match (s, w) {
            (Seen::Read(s), Seen::Read(w)) => {
                near(s.tree, w.tree) && near(s.host, w.host) && s.processes == w.processes
            }
            (s, w) => s == w,
        };
        assert!(same, "step {i}: {s:?}, want {w:?}");
    }
}

#[test]
fn a_tree_and_the_host_over_one_window() {
    // Own 10 ticks and the child's 40 over 1 s; host busy 150 ticks, `%nice` included and
    // iowait not.
    let seen = replay(&scenario("steady tree and host"));
    close(
        &seen,
        &[
            open(true, true),
            read(None, None, 2),
            read(Some(0.5), Some(1.5), 2),
        ],
    );
}

#[test]
fn a_reaped_child_counts_through_its_parent() {
    // The child had 30 ticks at the first read and 50 when the daemon reaped it: 20 more,
    // plus the daemon's own 2, over 500 ms.
    let seen = replay(&scenario("child reaped between reads"));
    assert_eq!(seen[2], read(Some(0.44), Some(3.0), 1));
}

#[test]
fn a_child_gone_without_a_reap_counts_nothing_more() {
    let seen = replay(&scenario("child left unreaped"));
    assert_eq!(seen[2], read(Some(0.04), Some(3.0), 1));
}

#[test]
fn a_reset_starts_the_tree_window_and_keeps_the_host_window() {
    let seen = replay(&scenario("reset keeps the host window"));
    close(
        &seen,
        &[
            open(true, true),
            read(None, None, 1),
            read(Some(0.5), Some(1.5), 1),
            Seen::Reset,
            read(None, Some(3.0), 1),
            read(Some(0.5), Some(1.7), 1),
        ],
    );
}

#[test]
fn an_unreadable_daemon_reads_nothing_until_two_reads_see_it() {
    let seen = replay(&scenario("daemon unreadable then back"));
    close(
        &seen,
        &[
            open(true, true),
            read(None, None, 1),
            read(None, Some(1.5), 1),
            read(None, Some(3.0), 1),
            read(Some(0.4), Some(1.7), 1),
        ],
    );
}

#[test]
fn an_unreadable_host_recovers_after_two_good_reads() {
    let seen = replay(&scenario("host unreadable then back"));
    close(
        &seen,
        &[
            open(true, true),
            read(None, None, 1),
            read(Some(0.1), None, 1),
            read(Some(0.1), None, 1),
            read(Some(0.1), Some(3.0), 1),
        ],
    );
}

#[test]
fn without_a_tree_there_is_no_reader_and_no_host() {
    assert_eq!(replay(&scenario("no tree")), [open(false, false)]);
    assert_eq!(replay(&scenario("no proc at all")), [open(false, false)]);
}

#[test]
fn a_tree_without_a_host_reads_only_the_tree() {
    let seen = replay(&scenario("tree without host"));
    close(
        &seen,
        &[
            open(true, false),
            read(None, None, 1),
            read(Some(0.2), None, 1),
        ],
    );
    assert_eq!(
        replay(&scenario("stat without a cpu line")),
        [open(true, false)]
    );
}

#[test]
fn a_window_that_does_not_advance_reads_nothing() {
    let seen = replay(&scenario("clock does not advance"));
    // Same instant, then a clock that went back: no tree and no host window. Each read still
    // becomes the next one's start.
    assert_eq!(seen[2], read(None, None, 1));
    assert_eq!(seen[3], read(None, None, 1));
    assert_eq!(seen[4], read(Some(0.1), Some(1.7), 1));
}

#[test]
fn the_tree_lists_every_thread_once_and_skips_what_it_cannot_read() {
    // Threads 100 and 105 name 101, 102 and a vanished 999; 101 names the daemon back.
    let seen = replay(&scenario("threads cycles and vanished pids"));
    assert_eq!(seen[2], read(Some(0.61), Some(1.5), 4));
}

/// TypeScript lists `/proc` only for a full table or a `since` table; the windows use
/// neither. An unlistable `/proc` (execute only) reads the same windows, so no read lists it,
/// including when processes left or were born.
#[cfg(unix)]
#[test]
fn no_read_lists_proc() {
    use std::os::unix::fs::PermissionsExt;

    if super::live::is_root() {
        eprintln!("skipped: permissions do not bind root");
        return;
    }
    for name in [
        "child reaped between reads",
        "children born in window",
        "grandchild reparented out",
        "pid reused by a new child",
    ] {
        let s = scenario(name);
        let plain = replay(&s);
        let locked = super::replay::replay_with(&s, |proc| {
            std::fs::set_permissions(proc, std::fs::Permissions::from_mode(0o111)).unwrap();
        });
        assert_eq!(plain, locked, "{name}");
    }
}
