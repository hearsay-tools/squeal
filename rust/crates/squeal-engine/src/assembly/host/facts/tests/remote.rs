//! A machine that is configured and never answers.
use super::bed::*;
use crate::assembly::{
    host::{Host, facts::*},
    remote::Discovered,
    *,
};
use crate::keying::Identity;
use squeal_keys::environment::RunnerEnvironment;
use squeal_policy::Kind;
use squeal_wire::runner::Environment;
use std::fs;

/// `runners`: what the machine takes. It sleeps until it is woken.
pub fn bind(home: &Home, e: &mut WorktreeEngine, runners: &str, mode: &str) {
    let config = home.0.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    let runners = match runners {
        "all" => Value::from("all"),
        one => Value::from(vec![Value::from(one)]),
    };
    let lane = object! {
        "target"=>"box", "runners"=>runners, "planning"=>"remote", "whenLost"=>"local",
        "lanes"=>"all", "environmentMode"=>mode, "start"=>"on-demand", "listWhenDormant"=>true,
        "diskCheck"=>object!{"enabled"=>false},
    };
    let repo = home.0.join("repo");
    let pools = object! {"repositories"=>object!{repo.to_str().unwrap()=>lane}};
    fs::write(config.join("pools.json"), pools.to_string()).unwrap();
    e.configure_remote(|o| o.start_host = std::sync::Arc::new(|_| Err("offline".into())))
        .unwrap();
    assert!(e.remote().is_some(), "{pools}");
}

/// Routable: `configure_remote` prepares a host for the machine, or none.
#[test]
fn routable() {
    for at in everywhere() {
        for python in [false, true] {
            let home = Home::new();
            home.configure(at, "");
            let reg = home.registration(at, true);
            let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
            bind(
                &home,
                &mut e,
                if python { "all" } else { "jest" },
                "remote-key",
            );
            let goes = match at.place.facts().routable {
                Routable::Yes => true,
                Routable::WithPython => python,
                Routable::No => false,
            };
            let prepared = e.remote.prepared.get(&0);
            assert_eq!(goes, prepared.is_some(), "{at:?}, python: {python}");
            // The other way round, a host for the machine is a routed one.
            let place = prepared.and_then(|h| h.place());
            let here = configured(at);
            assert_eq!(here.with_machine(python), place.unwrap_or(here), "{at:?}");
            if let Some(place) = place {
                let there = At { place, ..at };
                assert!(routed(there), "{there:?}");
                assert_eq!(configured(there), configured(at));
            }
            e.shutdown().unwrap();
        }
    }
}

/// `include` wakes the machine for a file whose name no runner knows, also
/// that of a project in a container.
#[test]
fn wake_globs() {
    each(|at| {
        if routed(at) {
            return;
        }
        let wakes = matches!(at.runner, Some(Kind::NodeTest | Kind::Pytest));
        if let Some(kind) = at.runner {
            // Vitest has no projects that could name a pattern.
            assert_eq!(runner(kind).wake_globs, wakes, "{kind:?}");
        }
        let home = Home::new();
        let more = r#""observe":{"runtimeInputs":true},"#;
        home.configure(at, more);
        let file = home.0.join("repo/squeal.config.json");
        let text = fs::read_to_string(&file).unwrap();
        let text = text.replace("*.test.js", "*.odd").replace(
            r#""jest.config.js""#,
            r#""jest.config.js","include":["*.odd"]"#,
        );
        fs::write(&file, text).unwrap();
        home.write("repo/one.odd", "1");
        home.git(&["add", "-A"]);
        home.git(&["commit", "-qm", "one"]);
        let reg = home.registration(at, true);
        let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        bind(&home, &mut e, "all", "remote-key");
        assert!(e.remote().unwrap().dormant());
        let mut now = 0;
        let mut turns = |e: &mut WorktreeEngine| {
            for _ in 0..40 {
                now += 100;
                e.step(now, now as i64).unwrap();
                if let Some((token, _)) = e.pending() {
                    e.ack(token).unwrap();
                }
            }
        };
        turns(&mut e);
        assert!(e.remote().unwrap().dormant(), "{at:?}: nothing was edited");
        home.write("repo/one.odd", "2");
        let wait = Duration::from_secs(if wakes { 20 } else { 1 });
        let end = std::time::Instant::now() + wait;
        while e.remote().unwrap().dormant() && std::time::Instant::now() < end {
            turns(&mut e);
        }
        let woken = !e.remote().unwrap().dormant();
        assert_eq!(woken, wakes, "{at:?}");
        // A container that is not there may give an error of its own.
        let _ = e.shutdown();
    });
}

/// A lane's listing counts only under the name of the project's own runner. No
/// lane lists for a container or a command.
#[test]
fn a_lane_lists_for_its_own_runner() {
    for at in everywhere() {
        let own = match (at.runner, configured(at)) {
            (_, Place::Container) | (None, _) => None,
            (Some(Kind::Vitest), _) => Some("vitest"),
            (Some(Kind::NodeTest), _) => Some("node-test"),
            (Some(Kind::Pytest), _) => Some("pytest"),
            (Some(Kind::Jest), _) => Some("jest"),
        };
        let home = Home::new();
        home.configure(at, "");
        let config = Config::read(&home.registration(at, true)).unwrap();
        for said in ["vitest", "node-test", "pytest", "jest", "process"] {
            let accept = || {
                let runner = listed_by(said);
                let mut scan = scan::Scan::default();
                Discovered::of(runner, Identity::native()).accept(&mut scan, &config, 0)
            };
            let seen = std::panic::catch_unwind(std::panic::AssertUnwindSafe(accept));
            let seen = seen.ok().map(|accepted| accepted.is_ok());
            assert_eq!(seen, own.map(|own| own == said), "{at:?}, {said}");
        }
    }
}
fn listed_by(runner: &str) -> Environment {
    Environment {
        runner: RunnerEnvironment {
            project: "p".into(),
            runner_name: runner.into(),
            runner_version: "1".into(),
            adapter_version: "1".into(),
            resolved_config: "{}".into(),
            files: vec![],
        },
        root: None,
        observed_loads: true,
        packages: None,
        imports: None,
        roots: None,
        filters_from: None,
        optional_files: vec![],
        elsewhere: false,
        walks: None,
    }
}

/// A machine that takes one runner has a lane for that runner alone.
#[test]
fn the_lane_of_each_js_runner() {
    each(|at| {
        let own = match (at.place, at.runner) {
            (Place::JsRouted, Some(Kind::Vitest)) => "vitest",
            (Place::JsRouted, Some(Kind::NodeTest)) => "node-test",
            (Place::JsRouted, Some(Kind::Jest)) => "jest",
            _ => return,
        };
        for taken in ["vitest", "node-test", "pytest", "jest"] {
            let home = Home::new();
            home.configure(at, "");
            let reg = home.registration(at, true);
            let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
            bind(&home, &mut e, taken, "remote-key");
            let Some(Host::Routed(host)) = e.remote.prepared.get(&0) else {
                panic!("{at:?}")
            };
            let lane = host.runner.lane().is_some();
            assert_eq!(lane, taken == own, "{at:?}, {taken}");
            e.shutdown().unwrap();
        }
    });
}
