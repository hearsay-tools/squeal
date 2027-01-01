//! What the engine asks of a host while it lists, and of what was listed.
use super::bed::*;
use crate::assembly::{
    host::{Host, facts::*},
    *,
};
use crate::outcomes;
use squeal_policy::Kind;

#[test]
fn needs_node() {
    each(|at| {
        let mut bed = Bed::new(at, "");
        bed.publish();
        let e = &bed.e;
        let facts = at.place.facts();
        // The packages of a project here are an input. A native runner has its own.
        let roots = e.inventory.install_roots.len();
        assert_eq!(roots, usize::from(facts.needs_node), "{at:?}");
        bed.end();
    });
}

#[test]
fn confirms_refresh_and_compares_routed() {
    each(|at| {
        let mut bed = Bed::new(at, "");
        bed.publish();
        bed.hand_over();
        bed.wake();
        let facts = at.place.facts();
        assert_eq!(
            bed.e.can_confirm_refresh(),
            facts.confirms_refresh,
            "{at:?}"
        );
        let asks = facts.confirms_refresh || at.place == Place::PytestHere;
        assert_eq!(bed.e.can_ask_producers(), asks, "{at:?}");
        let routed = bed.e.can_compare_routed_status();
        assert_eq!(routed, facts.compares_routed, "{at:?}");
        bed.end();
    });
}

#[test]
fn joins_discovery() {
    each(|at| {
        let mut bed = Bed::new(at, "");
        bed.until(false, |b| {
            b.e.state == State::Discover && b.e.pending().is_none() && !b.e.hosts.is_empty()
        });
        bed.hand_over();
        bed.wake();
        let joins = bed.e.can_join_discovery();
        assert_eq!(joins, at.place.facts().joins_discovery, "{at:?}");
        bed.end();
    });
}

/// Every place has answered, and the scan ends early.
#[test]
fn keeps_walks() {
    each(|at| {
        let mut bed = Bed::new(at, "");
        bed.until(false, |b| {
            b.e.state == State::Key && b.e.pending().is_none()
        });
        assert!(!bed.e.scan.closures.is_empty(), "{at:?}");
        bed.hand_over();
        bed.e.interrupt_scan();
        let kept = bed.e.cache.contains_key(&0);
        assert_eq!(kept, at.place.facts().keeps_walks, "{at:?}");
        bed.end();
    });
}

#[test]
fn partial_listing() {
    each(|at| {
        let mut bed = Bed::new(at, "");
        bed.until(false, |b| {
            b.e.state == State::Discover && !b.e.hosts.is_empty()
        });
        bed.hand_over();
        bed.wake();
        let e = &mut bed.e;
        let edited = e.ledger.paths().lookup(b"a.test.js").unwrap();
        e.first.note_edit([edited].into_iter());
        e.changed.insert(edited);
        e.begin_scan();
        e.begin_first();
        assert!(e.scan.pick.is_some(), "{at:?}");
        // An earlier part of the same scan left tests out.
        e.scan.left_out = true;
        let budget = Duration::from_secs(5);
        let (scan, hosts) = (&mut e.scan, &mut e.hosts);
        let polled = scan.poll(
            hosts,
            &[],
            None,
            &e.config,
            (&mut e.remote, &mut e.walks),
            budget,
        );
        assert!(matches!(
            polled,
            Ok(scan::Poll::Progressed | scan::Poll::Waiting)
        ));
        // It may have answered already.
        let asked = e.scan.part() == 0 || e.scan.parts.contains_key("p");
        assert_eq!(asked, at.place.facts().partial_listing, "{at:?}");
        bed.end();
    });
}

/// The walk names an ignored file. The first look at it is no news.
#[test]
fn first_look() {
    // A file that is older than the runners' start by more than its margin.
    let homes: Vec<_> = everywhere()
        .into_iter()
        .map(|at| (at, Home::new()))
        .collect();
    for (_, home) in &homes {
        home.write("repo/.gitignore", "made.js\n");
        home.write("repo/made.js", "1");
        let import = |p| format!(r#"{{"path":"{p}","sha1":"{ONE}","static":[],"dynamic":[]}}"#);
        let walk = format!(
            r#"["a.test.js","made.js"],"imports":[{}]}}"#,
            import("made.js")
        );
        home.write("walk", &walk);
    }
    std::thread::sleep(Duration::from_millis(2_500));
    std::thread::scope(|all| {
        for (at, home) in homes {
            all.spawn(move || {
                let _turn = Turn::take();
                let mut bed = Bed::at_home(at, "", false, home);
                bed.until(false, |b| {
                    b.e.state == State::Key && b.e.pending().is_none()
                });
                let e = &mut bed.e;
                // The keys wait for a look at what only the walk names.
                assert!(e.refresh().unwrap().is_none(), "{at:?}");
                let batch = squeal_watch::Batch {
                    reconcile: true,
                    paths: vec![],
                    lost: None,
                };
                let (ledger, watch) = (&mut e.ledger, &mut e.watch);
                let pass = e.listing.stage_attached(ledger, watch, &batch, e.now, 1);
                let look = e.first_look(&pass.unwrap()).unwrap();
                assert_eq!(look, at.place.facts().first_look, "{at:?}");
                bed.end();
            });
        }
    });
}

/// Another worktree has a result at the same key. Whether this one takes it,
/// if `form` holds the session at that moment, or else its own host.
fn takes(at: At, imports: bool, form: Option<Host>) -> bool {
    let mut bed = Bed::new(at, "");
    if !imports {
        bed.home.write("walk", r#"["a.test.js"]}"#);
    }
    let read = |asked: &[_]| Ok(asked.iter().map(stored).collect());
    bed.e.dormant_results(read);
    bed.until(false, |b| {
        b.e.state == State::Key && b.e.pending().is_none()
    });
    match form {
        Some(form) => drop(std::mem::replace(&mut bed.e.hosts[0], form)),
        None => bed.hand_over(),
    }
    bed.until(false, |b| b.e.publishing.is_some());
    let took = !bed.e.pending_inherited().is_empty();
    bed.end();
    took
}
/// The key has the Node here, as all of this bed, and no machine is asked.
#[test]
fn takes_stored_results() {
    each(|at| {
        for imports in [true, false] {
            let node_test = at.runner == Some(Kind::NodeTest);
            assert_eq!(at.missing_imports_block_reuse(), node_test, "{at:?}");
            let barred = !imports && node_test;
            let expected = at.place.facts().takes_stored_results && !barred;
            assert_eq!(takes(at, imports, None), expected, "{at:?}, {imports}");
        }
        // The branch asks only the form of the host. So Jest, which takes one
        // here, shows the answer of the place alone.
        let jest = At {
            runner: Some(Kind::Jest),
            place: Place::JsHere,
        };
        let mut other = Bed::new(at, "");
        let form = other.host_of_its_place();
        let expected = at.place.facts().takes_stored_results;
        assert_eq!(takes(jest, true, form), expected, "{at:?}");
        other.end();
        // The answers since 032-736, and for JS on a machine since 032-1340.
        let no = matches!(at.place, Place::PytestRouted | Place::Process);
        assert_eq!(expected, !no, "{at:?}");
    });
}
/// A key with the Node of a machine has the install here all the same. So a
/// result at it waits until the machine has shown that install (032-663).
#[test]
fn a_key_with_a_machines_node_waits_for_that_machine() {
    each(|at| {
        let mut bed = Bed::new(at, "");
        bed.publish();
        bed.hand_over();
        bed.wake();
        let index = bed.e.inventory.index.as_ref().unwrap();
        let here = index.projects["p"].environment.descriptor.clone();
        let takes = |key: &_| bed.host().takes_stored_results(key);
        let facts = at.place.facts();
        assert_eq!(takes(&here), facts.takes_stored_results, "{at:?}");
        for field in ["node", "platform", "arch"] {
            let mut there = here.clone();
            match field {
                "node" => there.node_version = "v1.0.0".into(),
                "platform" => there.platform = "elsewhere".into(),
                _ => there.arch = "other".into(),
            }
            let waits = at.place == Place::JsRouted;
            let expected = facts.takes_stored_results && !waits;
            assert_eq!(takes(&there), expected, "{at:?}, {field}");
        }
        bed.end();
    });
}
pub(super) fn stored((file, key): &(TestFileRef, String)) -> (TestFileRef, Known) {
    let run = outcomes::Provenance {
        worktree: "another".into(),
        run_id: "its-1".into(),
        revision: 1,
        commit: None,
        dirty: false,
    };
    let state = outcomes::State {
        check: outcomes::Check::File,
        outcome: Outcome::Pass,
        duration_ms: None,
        location: None,
        summary: None,
        fingerprint: None,
    };
    let known = Known {
        key: Some(key.clone()),
        run,
        recorded_at: 1,
        seen_at: None,
        remote: None,
        states: vec![state],
    };
    (file.clone(), known)
}

/// A listing for a machine that sleeps, made here. One part that has none
/// leaves all of them without.
#[test]
fn dormant_listing() {
    each(|at| {
        let own = matches!(at.runner, Some(Kind::Vitest | Kind::NodeTest))
            && at.place != Place::Container;
        assert_eq!(at.dormant_listing(), own, "{at:?}");
        if let Some(kind) = at.runner {
            let js = matches!(kind, Kind::Vitest | Kind::NodeTest);
            assert_eq!(runner(kind).dormant_listing, js, "{at:?}");
        }
        for beside in [false, true] {
            let home = Home::new();
            // Its own runner says no, so no list of its files may be asked for.
            let jest = r#""jest":[{"name":"q","config":"jest.config.js"}],"#;
            let more = beside && at.runner != Some(Kind::Jest);
            if more {
                home.write("project-jest", "q");
            }
            home.configure(at, if more { jest } else { "" });
            home.git(&["add", "-A"]);
            home.git(&["commit", "-qm", "one"]);
            let reg = home.registration(at, true);
            let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
            super::remote::bind(&home, &mut e, "all", "match-local");
            let start = std::time::Instant::now();
            let lists = own && !beside;
            // Whether it is tried shows at once. What it finds takes a runner.
            let limit = Duration::from_secs(if lists { 30 } else { 1 });
            while !e.tentative_inventory() && start.elapsed() < limit {
                e.step(start.elapsed().as_millis() as u64, 1).unwrap();
                if let Some((token, _)) = e.pending() {
                    e.ack(token).unwrap();
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            assert!(e.remote().unwrap().dormant(), "{at:?}");
            assert_eq!(e.tentative_inventory(), lists, "{at:?}, {beside}");
            let _ = e.shutdown();
        }
    });
}
