use squeal_remote::{dormant::*, settings::*, summary::*};
use squeal_remote::{pools::WhenFull, remote_key::MachineCore};
use squeal_sections::remote::{dormant_not_run, is_dormant as status_dormant};
#[test]
fn known_pattern_misreadings_stay_pinned() {
    let line = "box: refused (its tree stayed different at a (x); b.ts); planning local";
    assert_eq!(
        summary_facts(line).reason,
        Some("its tree stayed different at a (x")
    );
    assert_eq!(
        summary_facts("box: refused (first line\nsecond line); planning remote").state,
        None
    );
    assert!(
        summary_facts("box: unreachable (hint; planning remote; retry); planning local")
            .planning_remote
    );
    let check = summary_facts(
        "box: refused (saw; disk measured again at the first run or wait from abc; wait)",
    );
    assert_eq!(
        check.next_check,
        Some(NextCheck {
            at: "abc",
            force: false
        })
    );
    let wait = summary_facts("stack dormant: waiting for lease: a\nb");
    assert!(wait.dormant && wait.lease_wait.is_none());
    assert!(!summary_facts("cloud (linux/x64 (custom), dormant): starts").dormant);
    assert!(
        summary_facts(
            "pool lan: ssh: awake; planning local (passed other; planning remote; skipped)"
        )
        .planning_remote
    );
}
const AT: i64 = 1_795_521_600_000;
fn input<'a>(reports: &'a [LaneReport]) -> SummaryInput<'a> {
    SummaryInput {
        provider: "agent37",
        machine: Some("agent37:eu:vm:abc123"),
        lanes: &["background", "edit"],
        runners: &["vitest", "node-test"],
        planning: Planning::Remote,
        environment_mode: EnvironmentMode::MatchLocal,
        reports,
        degraded_disk: None,
        released: false,
        sleeps_on_idle: false,
    }
}

#[test]
fn newest_proof_worst_lane_and_earliest_disk_recheck() {
    use LaneState::*;
    let ready = |at| LaneReport {
        proven_at: Some(at),
        ..LaneReport::new(Ready)
    };
    let line = |reports: &[LaneReport]| remote_summary_line(&input(reports)).unwrap();
    assert_eq!(
        line(&[ready(AT), ready(AT - 1000)]),
        "agent37 agent37:eu:vm:abc123: awake; background and edit runs of vitest, node-test; planning remote; environment match-local; proven at 2026-11-24T12:00:00.000Z"
    );
    assert!(line(&[ready(AT), LaneReport::new(Connecting)]).contains(": connecting;"));
    assert!(line(&[LaneReport::new(Asleep), LaneReport::new(Asleep)]).contains(": sleeping;"));
    let mut report = LaneReport::new(Refused);
    report.reason = Some("slow disk".into());
    report.next_check_at = Some(AT + 901000);
    let reports = [
        ready(AT),
        LaneReport {
            next_check_at: Some(AT + 900000),
            ..LaneReport::new(Unreachable)
        },
        report,
    ];
    for force in [true, false] {
        let mut i = input(&reports);
        i.sleeps_on_idle = force;
        let text = remote_summary_line(&i).unwrap();
        assert!(!text.contains("proven at"));
        assert_eq!(text.contains("squeal pools sleep"), force);
        for line in [&text, &text.replace("pools sleep", "remote sleep")] {
            let facts = summary_facts(line);
            assert_eq!(facts.state, Some(RemoteState::Refused));
            assert_eq!(facts.reason, Some("slow disk"));
            assert_eq!(
                facts.next_check,
                Some(NextCheck {
                    at: "2026-11-24T12:15:00.000Z",
                    force
                })
            );
        }
        i.released = true;
        assert_eq!(remote_state(&i).state, RemoteState::Released);
    }
}

/// #394: what a person reads while the machine is away.
#[test]
fn a_lost_machine_names_its_next_try_and_what_helps_beside_another_pool() {
    let lost = |state, reason: Option<&str>| LaneReport {
        reason: reason.map(str::to_owned),
        retry_at: Some(AT),
        ..LaneReport::new(state)
    };
    let tries = "Squeal tries again by itself from 2026-11-24T12:00:00.000Z";
    let stays = "this daemon stays with lan: squeal stop, then squeal start looks at each pool again (local, lan)";
    for state in [LaneState::Refused, LaneState::Unreachable] {
        for reason in [None, Some("ssh exited 255")] {
            let mut later = lost(state, reason);
            later.retry_at = Some(AT + 60_000);
            let reports = [later, lost(state, reason)];
            let line = remote_summary_line(&input(&reports)).unwrap();
            assert!(line.contains(&format!("; {tries}; ")), "{line}");
            let bound = StackState::Remote {
                pool: "lan",
                line: &line,
            };
            let alone = stack_summary_line(bound, "lan", &[]);
            assert_eq!(alone, format!("pool lan: {line}"));
            let bound = stack_summary_line(bound, "local, lan", &[]);
            assert_eq!(bound, format!("{alone}; {stays}"));
            let facts = summary_facts(&bound);
            assert_eq!((facts.reason, facts.next_check), (reason, None));
            assert!(facts.planning_remote);
        }
    }
    // Nothing is said of a machine that answers, or of a try that nobody makes.
    for report in [
        lost(LaneState::Ready, None),
        LaneReport::new(LaneState::Unreachable),
    ] {
        let reports = [report];
        let line = remote_summary_line(&input(&reports)).unwrap();
        assert!(!line.contains("by itself"), "{line}");
    }
}

#[test]
fn every_lane_shape_round_trips_alone_and_as_a_bound_pool() {
    use LaneState::*;
    for (lane, state) in [
        (Some(Ready), "awake"),
        (Some(Ready), "degraded-disk"),
        (Some(Asleep), "sleeping"),
        (Some(Connecting), "connecting"),
        (None, "not connected"),
        (Some(NotConnected), "not connected"),
        (Some(Refused), "refused"),
        (Some(Unreachable), "unreachable"),
        (Some(Ready), "released"),
    ] {
        for machine in [None, Some("box")] {
            for planning in Planning::ALL {
                let mut reports = Vec::new();
                let reason = match state {
                    "degraded-disk" => Some("degraded disk: 26 ms/sync, limit 10 ms"),
                    "unreachable" | "refused" if machine.is_some() => Some("ssh exited 255"),
                    _ => None,
                };
                if let Some(lane) = lane {
                    reports.push(LaneReport {
                        reason: reason.map(str::to_owned),
                        proven_at: machine.map(|_| AT),
                        machine: Some("linux/riscv64, Node v26.13.0".into()),
                        ..LaneReport::new(lane)
                    });
                }
                let i = SummaryInput {
                    machine,
                    planning: *planning,
                    released: state == "released",
                    environment_mode: EnvironmentMode::RemoteKey,
                    degraded_disk: reason,
                    ..input(&reports)
                };
                let line = remote_summary_line(&i).unwrap();
                if lane.is_some() {
                    assert!(line.contains("environment remote-key (linux/riscv64, Node v26.13.0)"));
                }
                let name = if machine.is_some() {
                    "agent37 box"
                } else {
                    "agent37"
                };
                let bound = stack_summary_line(
                    StackState::Remote {
                        pool: "cloud",
                        line: &line,
                    },
                    "cloud",
                    &["local full 2/2"],
                );
                for (line, name) in [
                    (&line, name.to_owned()),
                    (&bound, format!("pool cloud: {name}")),
                ] {
                    let facts = summary_facts(line);
                    assert_eq!(facts.remote, Some(name.as_str()));
                    assert_eq!(facts.state.unwrap().as_str(), state);
                    assert_eq!(facts.reason, reason);
                    assert!(facts.next_check.is_none() && !facts.dormant && !facts.idle_released);
                    assert_eq!(facts.planning_remote, *planning == Planning::Remote);
                }
            }
        }
    }
}

#[test]
fn all_stack_lines_match_the_status_reader() {
    let idle = "remote machine released after 5 minutes";
    for passed in [
        &[][..],
        &["local full 2/2", "lan unreachable (no route)"][..],
    ] {
        let line = |state| stack_summary_line(state, "local, lan", passed);
        let bare = line(StackState::Remote {
            pool: "lan",
            line: idle,
        });
        assert_eq!(bare, idle);
        assert!(summary_facts(&bare).idle_released);
        let none = line(StackState::None {
            when_full: WhenFull::NotRun,
        });
        assert_eq!(
            summary_facts(&none).no_pool_free,
            Some(passed.join("; ").as_str())
        );
        let waiting = line(StackState::Waiting {
            pools: &["local 2/2", "lan unreachable", "cloud lacks jest"],
        });
        assert_eq!(
            summary_facts(&waiting).lease_wait,
            Some("local 2/2, lan unreachable, cloud lacks jest")
        );
        for text in [
            waiting,
            none,
            line(StackState::Dormant),
            dormant_line("cloud", None),
            format!("{} (local, lan)", dormant_line("stack", Some(&machine()))),
        ] {
            assert!(summary_facts(&text).dormant && status_dormant(&text));
            assert!(dormant_not_run(Some(&text)).is_some());
        }
        for state in [
            StackState::Walking,
            StackState::Preparing { pool: "lan" },
            StackState::Here { forbidden: true },
            StackState::Here { forbidden: false },
            StackState::Local {
                pool: "local",
                lease: None,
            },
            StackState::Local {
                pool: "local",
                lease: Some("1 of 2"),
            },
            StackState::Remote {
                pool: "lan",
                line: "cloud dormant: starts",
            },
        ] {
            let text = line(state);
            assert!(!summary_facts(&text).dormant && !status_dormant(&text));
            assert_eq!(dormant_not_run(Some(&text)), None);
        }
    }
}

fn machine() -> MachineCore {
    MachineCore {
        node_version: "v26.13.0".into(),
        platform: "linux".into(),
        arch: "x64".into(),
    }
}

#[test]
fn dormant_records_are_queried_only_for_eligible_stacks_in_order() {
    let s = parse_settings(
        r#"{"pools":{"a":{"target":"a"},"b":{"target":"b"},"here":{"provider":"local"}},"repositories":{"one":{"stack":["here","b"]},"two":{"stack":["a","b"]}}}"#,
    );
    let calls = std::cell::RefCell::new(Vec::new());
    let read = |_: &str, p: &squeal_remote::pools::LanePool| {
        calls.borrow_mut().push(p.name.clone().unwrap());
        (p.name.as_deref() == Some("b")).then(machine)
    };
    assert!(stack_dormant_machine(Some(&read), "one", &s.stacks["one"]).is_none());
    assert!(stack_dormant_machine(None, "two", &s.stacks["two"]).is_none());
    let m = stack_dormant_machine(Some(&read), "two", &s.stacks["two"]).unwrap();
    assert_eq!(*calls.borrow(), ["a", "b"]);
    assert_eq!(
        dormant_line("stack", Some(&m)),
        "stack (linux/x64, Node v26.13.0, dormant): starts on first code edit or squeal run"
    );
}

#[test]
fn policy_can_keep_a_lane_eager_and_wake_happens_once() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut p = squeal_policy::LoadedPolicy::defaults();
    assert_eq!(runners_used(root, &p), [RemoteRunner::Vitest]);
    p.policy
        .insert("nodeTest", vec![squeal_json::object! {"name"=>"nt"}]);
    let used = || runners_used(root, &p);
    assert_eq!(used(), [RemoteRunner::NodeTest]);
    let s = parse_settings(
        r#"{"repositories":{"lazy":{"provider":"agent37"},"all":{"provider":"agent37","runners":"all"},"ssh":{"target":"box"}}}"#,
    );
    let lazy = remote_dormancy(&s.repositories["lazy"], used, || {});
    assert!(!lazy.dormant());
    assert_eq!(lazy.kept_eager_by(), Some(RemoteRunner::NodeTest));
    let ssh = remote_dormancy(&s.repositories["ssh"], used, || {});
    assert!(!ssh.dormant());
    assert_eq!(ssh.kept_eager_by(), None);
    let count = std::cell::Cell::new(0);
    let mut all = remote_dormancy(&s.repositories["all"], used, || count.set(count.get() + 1));
    assert!(all.dormant());
    all.wake();
    all.wake();
    assert!(!all.dormant());
    assert_eq!(count.get(), 1);
}
