use squeal_daemon::{
    hook_presence::{Decision, Ensure, Git, LegacyChange},
    scratch::Scratch,
    socket::Settings,
};
use squeal_presence::{DaemonView, Down, MarkedStart, StartMark};
use squeal_worktree::WorktreeEnv;
use std::{io, time::Instant};

#[test]
fn registration_grace_is_not_a_spawn_or_an_edit_warning() {
    let pre = Decision::Open;
    let seed = pre.seed(31, Down::default()).unwrap();
    let DaemonView::Down(header) = seed.header else {
        panic!()
    };
    assert_eq!(
        header.starting,
        Some(MarkedStart {
            since: 31.,
            mark: StartMark::Spawn
        })
    );
    assert_eq!(seed.news, DaemonView::Down(Down::default()));
    assert_eq!(seed.edit_down, None);
    let after = pre
        .after(31, Ensure::Unavailable, Down::default(), None)
        .unwrap();
    assert_eq!(after.header, DaemonView::Down(Down::default()));
    assert_eq!(after.edit_down, None);
}

#[test]
fn a_stop_is_not_an_outage_and_a_spawn_is_not_a_running_start() {
    let late = Down {
        since: Some(1),
        heartbeat_late: Some(15_000.),
        ..Down::default()
    };
    for until_start in [false, true] {
        let decision = Decision::Stopped { until_start };
        let seed = decision.seed(15_001, late.clone()).unwrap();
        let shown = decision
            .after(15_001, Ensure::Skipped, late.clone(), Some(late.clone()))
            .unwrap();
        assert_eq!(
            seed.header,
            DaemonView::Down(Down {
                since: Some(1),
                stopped: true,
                until_start,
                ..Down::default()
            })
        );
        assert_eq!(shown.news, seed.header);
        assert_eq!(shown.edit_down, None);
        assert!(
            decision
                .after(15_001, Ensure::Spawned, late.clone(), None)
                .is_err()
        );
    }
    assert!(Decision::Fresh.seed(15_001, late.clone()).is_err());
    let started = Decision::Open
        .after(15_001, Ensure::Spawned, late.clone(), Some(late.clone()))
        .unwrap();
    assert_eq!(started.edit_down, None);
    assert_eq!(started.news, started.header);
    let DaemonView::Down(d) = started.header else {
        panic!()
    };
    assert_eq!(d.heartbeat_late, None);
    assert_eq!(d.starting.unwrap().mark, StartMark::Spawn);
    let running = Down {
        starting: Some(MarkedStart {
            mark: StartMark::Start,
            since: 2.,
        }),
        ..Down::default()
    };
    assert_eq!(
        Decision::Open.seed(15_001, running.clone()).unwrap().header,
        DaemonView::Down(running)
    );
}

#[path = "hook_presence/marks.rs"]
mod marks;

#[test]
fn deliberate_stop_suppresses_death_news_not_an_independently_proven_start() {
    let pre = Decision::Stopped { until_start: true };
    let dead = Down {
        died: Some(vec![]),
        ..Down::default()
    };
    let stopped = pre.seed(31, dead).unwrap();
    let DaemonView::Down(news) = stopped.news else {
        panic!()
    };
    assert!(news.stopped && news.until_start && news.died.is_none());
    let running = Down {
        starting: Some(MarkedStart {
            since: 20.,
            mark: StartMark::Start,
        }),
        ..Down::default()
    };
    let display = pre.seed(31, running.clone()).unwrap();
    assert_eq!(display.header, DaemonView::Down(running));
    assert_eq!(display.edit_down, None);
}

fn preflight(
    scratch: &Scratch,
    env: &WorktreeEnv,
    at: i64,
    deadline: Instant,
    write: impl FnOnce(LegacyChange) -> io::Result<bool>,
) -> io::Result<Decision> {
    let settings = Settings {
        root: env.root().into(),
        home: env.home().into(),
        git: env.git().into(),
        node: "/absent/node".into(),
        bundle: "/absent/bundle".into(),
        env: [("PATH".into(), "/usr/bin".into())].into(),
    };
    Git {
        scratch,
        settings: &settings,
    }
    .preflight(at, deadline, write)
}
