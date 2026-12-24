//! 032-551: each kind of tier that the planner counts as remote, sent away
//! and lost. Its files are queued again, and the rules for this machine alone
//! say what starts here and when.
use squeal_scheduler::*;

const AWAY: Placement = Placement::Remote(None);

fn work(n: u32, lane: u32) -> Work {
    let id = FileId {
        project: 0,
        path: n,
    };
    Work {
        placement: AWAY,
        promoted_placement: AWAY,
        ..Work::new(id, n.to_string(), 1, Lane(lane))
    }
}
fn slot(n: u32) -> Work {
    Work {
        slot: Some(1),
        ..work(n, 1)
    }
}
/// Each group has a lane of its own, as in the engine.
fn grouped(n: u32, group: u32) -> Work {
    Work {
        group: Some(group),
        ..work(n, 10 + group)
    }
}
fn here(w: Work) -> Work {
    Work {
        placement: Placement::Local,
        promoted_placement: Placement::Local,
        ..w
    }
}
fn asked(s: &mut Scheduler, w: Work) {
    let (id, key) = (w.id, w.key.clone());
    s.enqueue(0, w, Origin::Backlog);
    assert!(s.request(id, &key));
}
/// The machine is always there again: only the return keeps a file here.
fn step(s: &mut Scheduler) -> Step {
    s.refresh_routes(|w| match w.id.path {
        ..50 => (AWAY, AWAY),
        _ => (Placement::Local, Placement::Local),
    });
    s.step(0, |ask| Some(Grant::local(ask.want)))
}
fn start(s: &mut Scheduler) -> Tier {
    match step(s) {
        Step::Start(tier) => tier,
        other => panic!("{other:?}"),
    }
}
fn done(s: &mut Scheduler, t: &Tier) {
    let all: Vec<_> = t.files.iter().map(|&f| (f, Report::Accepted)).collect();
    assert!(s.finish(t.id, End::Completed, all));
}

type Setup = fn(&mut Scheduler);
/// What to queue, the kind that leaves, what opens here meanwhile, and then
/// the kind and the permits of the run here.
struct Row(&'static str, Setup, Kind, Option<Setup>, Kind, Allocation);

fn rows() -> Vec<Row> {
    use Allocation::{Local, Unleased};
    // Files from 50 on run on this machine only.
    let slot_here: Setup = |s| s.enqueue(0, here(slot(50)), Origin::Backlog);
    let fast_here: Setup = |s| s.enqueue(0, here(work(51, 0)), Origin::Backlog);
    let asked_here: Setup = |s| asked(s, here(grouped(52, 2)));
    let group_here: Setup = |s| s.enqueue(0, here(grouped(53, 3)), Origin::Backlog);
    let slots: Setup = |s| s.enqueue(0, slot(1), Origin::Backlog);
    let cancellable: Setup = |s| {
        s.enqueue(0, work(1, 0), Origin::Backlog);
        s.enqueue(0, work(2, 0), Origin::Backlog);
    };
    let batch: Setup = |s| {
        s.enqueue(0, work(1, 0), Origin::Backlog);
        s.promote(0, &[work(1, 0).id], 100);
    };
    let turn: Setup = |s| {
        s.enqueue(0, here(work(60, 0)), Origin::Backlog);
        s.promote(0, &[work(60, 0).id], 100);
        s.enqueue(0, work(1, 0), Origin::Backlog);
        let first = start(s);
        assert_eq!(first.kind, Kind::Batch);
        done(s, &first);
    };
    let slow: Setup = |s| s.enqueue(0, grouped(1, 1), Origin::Backlog);
    let asked_slow: Setup = |s| asked(s, grouped(1, 1));
    vec![
        Row("slot", slots, Kind::Backlog, None, Kind::Backlog, Local(1)),
        Row(
            "slot beside a local one",
            slots,
            Kind::Backlog,
            Some(slot_here),
            Kind::Backlog,
            Local(1),
        ),
        Row(
            "backlog",
            cancellable,
            Kind::Backlog,
            None,
            Kind::Backlog,
            Local(2),
        ),
        Row(
            "named batch",
            batch,
            Kind::Batch,
            None,
            Kind::Batch,
            Local(1),
        ),
        Row("turn", turn, Kind::Turn, None, Kind::Backlog, Local(1)),
        Row("slow", slow, Kind::Slow, None, Kind::Slow, Local(1)),
        Row(
            "slow beside an asked group",
            slow,
            Kind::Slow,
            Some(asked_here),
            Kind::Slow,
            Local(1),
        ),
        Row(
            "asked slow",
            asked_slow,
            Kind::Slow,
            None,
            Kind::Slow,
            Unleased,
        ),
        Row(
            "asked slow beside a fast run",
            asked_slow,
            Kind::Slow,
            Some(fast_here),
            Kind::Slow,
            Unleased,
        ),
        Row(
            "asked slow beside an asked group",
            asked_slow,
            Kind::Slow,
            Some(asked_here),
            Kind::Slow,
            Unleased,
        ),
        Row(
            "asked slow beside a group",
            asked_slow,
            Kind::Slow,
            Some(group_here),
            Kind::Slow,
            Unleased,
        ),
    ]
}

#[test]
fn a_lost_remote_tier_starts_here_only_by_the_local_rules() {
    local_rules(true);
    // As a group whose configuration does not name `tests` in `after`.
    local_rules(false);
}
fn local_rules(after_fast: bool) {
    for Row(name, queue, left, meanwhile, kind, allocation) in rows() {
        let mut s = Scheduler::new(Policy::new(4, 4, None));
        for group in 1..4 {
            let policy = Group::slow(Moment::Edit { quiet_ms: 0 }, 4);
            s.configure_group(
                group,
                Group {
                    after_fast,
                    ..policy
                },
            );
        }
        queue(&mut s);
        let away = start(&mut s);
        assert_eq!(
            (away.kind, away.allocation),
            (left, Allocation::Remote(None)),
            "{name}"
        );
        let blocker = meanwhile.map(|open| {
            open(&mut s);
            let tier = start(&mut s);
            assert!(!matches!(tier.allocation, Allocation::Remote(_)), "{name}");
            tier
        });
        assert!(s.finish(away.id, End::Returned, []));
        if let Some(open) = blocker {
            let mut waits = step(&mut s);
            if open.kind == Kind::Backlog && kind == Kind::Slow {
                // Background work gives way to an asked group (032-574).
                assert_eq!(waits, Step::Cancel(open.id, Cancel::Backlog), "{name}");
                waits = step(&mut s);
            }
            assert!(matches!(waits, Step::Idle(_)), "{name}: {waits:?}");
            done(&mut s, &open);
        }
        let again = start(&mut s);
        assert_eq!(again.files, away.files, "{name}");
        assert_eq!((again.kind, again.allocation), (kind, allocation), "{name}");
        assert!(matches!(step(&mut s), Step::Idle(_)), "{name}: never twice");
        done(&mut s, &again);
        assert_eq!(s.queued().count(), 0, "{name}");
    }
}

/// Two asked groups, both away: they come back one after the other.
#[test]
fn asked_groups_that_come_back_take_turns() {
    let mut s = Scheduler::new(Policy::new(4, 4, None));
    for group in 1..4 {
        s.configure_group(group, Group::slow(Moment::Manual, 4));
        asked(&mut s, grouped(group, group));
    }
    let away = [0; 3].map(|_| start(&mut s));
    assert!(
        away.iter()
            .all(|t| t.allocation == Allocation::Remote(None))
    );
    for tier in &away {
        assert!(s.finish(tier.id, End::Returned, []));
    }
    for _ in 0..3 {
        let tier = start(&mut s);
        assert_eq!(tier.allocation, Allocation::Unleased, "still asked");
        assert!(matches!(step(&mut s), Step::Idle(_)));
        done(&mut s, &tier);
    }
    assert_eq!(s.queued().count(), 0);
}

/// Results that the remote machine proved stay, and an edit's tier is never
/// counted as remote, so it has nothing to come back from.
#[test]
fn proven_files_stay_and_an_edit_is_never_away() {
    let mut s = Scheduler::new(Policy::new(4, 4, None));
    for n in 0..3 {
        s.enqueue(0, work(n, 0), Origin::Backlog);
    }
    let away = start(&mut s);
    let proven = away.files[1];
    s.finish(away.id, End::Returned, [(proven, Report::Accepted)]);
    let again = start(&mut s);
    assert_eq!(again.files, [away.files[0], away.files[2]]);
    done(&mut s, &again);
    let mut edited = work(7, 0);
    edited.key = "edited".into();
    s.enqueue(0, edited, Origin::Edit);
    assert_eq!(start(&mut s).allocation, Allocation::Unleased);
}

/// A new key is new work, so it may go to the remote machine again.
#[test]
fn an_edit_ends_the_stay_here() {
    let mut s = Scheduler::new(Policy::new(4, 4, None));
    s.enqueue(0, slot(1), Origin::Backlog);
    let away = start(&mut s);
    s.finish(away.id, End::Returned, []);
    assert!(s.queued().all(|w| w.here));
    let mut next = slot(1);
    (next.key, next.revision) = ("new".into(), 2);
    s.enqueue(0, next, Origin::Backlog);
    assert_eq!(start(&mut s).allocation, Allocation::Remote(None));
}
