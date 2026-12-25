//! A machine that is configured and never answers.
use super::bed::*;
use crate::assembly::{host::facts::*, *};
use squeal_policy::Kind;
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
            if let Some(place) = place {
                let there = At { place, ..at };
                assert!(routed(there), "{there:?}");
                assert_eq!(configured(there), configured(at));
            }
            e.shutdown().unwrap();
        }
    }
}

/// `include` wakes the machine for a file whose name no runner knows.
#[test]
fn wake_globs() {
    for kind in [Kind::Vitest, Kind::NodeTest, Kind::Pytest, Kind::Jest] {
        let at = everywhere()
            .into_iter()
            .find(|a| a.runner == Some(kind))
            .unwrap();
        let home = Home::new();
        let more = r#""observe":{"runtimeInputs":true},"#;
        home.configure(at, more);
        // The same pattern for each: Vitest has no projects that could name one.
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
        assert!(
            e.remote().unwrap().dormant(),
            "{kind:?}: nothing was edited"
        );
        home.write("repo/one.odd", "2");
        let end = std::time::Instant::now() + Duration::from_secs(1);
        while e.remote().unwrap().dormant() && std::time::Instant::now() < end {
            turns(&mut e);
        }
        let woken = !e.remote().unwrap().dormant();
        assert_eq!(woken, runner(kind).wake_globs, "{kind:?}");
        e.shutdown().unwrap();
    }
}
