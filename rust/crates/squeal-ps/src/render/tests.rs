use super::*;
use crate::{
    model::{
        host::{PsHost, PsPool},
        measure::Skipped,
        types::PsUnknown,
    },
    snapshot::{
        model::{PsFileFlag, PsOrphan, flag_of},
        shape::PsSqueal,
    },
};

#[test]
fn flagged_snapshot_preserves_actions_lower_bounds_and_unknowns() {
    let snapshot = PsSnapshot {
        at: 120000.,
        sample_ms: 2000.,
        platform: "linux",
        memory: "private",
        host: PsHost {
            load: None,
            cpus: 4.,
            cpu_pressure: None,
            memory_pressure: None,
            mem_total: None,
            mem_available: None,
            swap_total: None,
            swap_used: None,
            busy_cpu_pct: None,
        },
        squeal: PsSqueal {
            daemons: 0.,
            test_processes: 0.,
            cpu_pct: Some(150.),
            cpu_share: None,
            private_bytes: None,
            memory_share: None,
            swap_bytes: None,
            skipped: Skipped {
                cpu_pct: 1.,
                private_bytes: 1.,
                swap_bytes: 1.,
            },
            pool: PsPool {
                slots: 2.,
                held: None,
                ceiling: 2.5,
            },
        },
        repositories: vec![],
        held_commands: vec![],
        orphans: vec![PsOrphan {
            pid: 42.,
            comm: "runner".into(),
            started_at: Some(0.),
            flags: vec![
                flag_of("orphan", "owner left", Some("kill -TERM 42".into())),
                flag_of("orphan", "not safe to end", None),
            ],
        }],
        files: vec![PsFileFlag {
            flag: "stale",
            reason: "unused".into(),
            path: "/temp/a b".into(),
            count: 1.,
            bytes: 2.,
            command: "rm '/temp/a b'".into(),
        }],
        unflagged_files: None,
        flags: 3.,
        unknown: vec![PsUnknown::new("memory", "unavailable")],
        checkouts: vec![],
        store_processes: vec![],
        containers: None,
    };
    let short = render(&snapshot, false);
    assert_eq!(short,"squeal ps · 0 daemons, 0 test processes · 3 flags: orphan ×2, stale
Host    load unknown on 4 CPUs · background ceiling 2.5 busy CPUs · CPU pressure unknown · memory pressure unknown · memory unknown, swap unknown
Squeal  CPU at least 1.5 CPUs (share of busy unknown) · memory unknown (share of used unknown) + swap unknown · pool 2 permits, held unknown

No Squeal daemon runs.

Processes no live daemon owns
  ! orphan  pid 42 runner, up 2m (owner left)
      ends it: kill -TERM 42
  ! orphan  pid 42 runner, up 2m (not safe to end)
      ends it: none

Files no live process uses
  ! stale  /temp/a b (unused)
      ends it: rm '/temp/a b'

Unknown: 1 value; --full names each\n");
    assert_eq!(
        render(&snapshot, true),
        short.replace(
            "Unknown: 1 value; --full names each",
            "Unknown\n  memory: unavailable"
        )
    );
}
