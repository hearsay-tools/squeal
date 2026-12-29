//! What the engine asks of a project as it is configured.
use super::bed::*;
use crate::assembly::{
    host::{HostRunner, Spec, facts::*},
    *,
};
use squeal_policy::Kind;
use std::{fs, os::unix::fs::symlink};

fn read(home: &Home, at: At, more: &str, node: bool) -> (Registration, Config) {
    home.configure(at, more);
    let reg = home.registration(at, node);
    let config = Config::read(&reg).unwrap();
    (reg, config)
}

/// `Config::read` makes the part, and that is the one the tables answer for.
#[test]
fn native_and_the_two_names_of_a_part() {
    for at in everywhere() {
        let home = Home::new();
        let (_, config) = read(&home, at, "", true);
        let [spec] = &config.hosts[..] else {
            panic!("{at:?}")
        };
        let place = configured(at);
        assert_eq!(spec.at(), At { place, ..at });
        // What a person reads when this part fails.
        let name = match at.runner {
            Some(Kind::Vitest) => "vitest",
            Some(Kind::NodeTest) => "node-test",
            Some(Kind::Jest) => "jest",
            Some(Kind::Pytest) => "pytest",
            None => "process",
        };
        assert_eq!(spec.runner(), name, "{at:?}");
        let Some(kind) = at.runner else { continue };
        assert_eq!(config.facts.runner_kind("p"), kind);
        assert_eq!(runner(kind).native, kind == Kind::Pytest, "{at:?}");
    }
}
/// The wire's four runners are the policy's four, each by its own name.
#[test]
fn conversion() {
    for name in ["vitest", "node-test", "pytest", "jest"] {
        let wire = HostRunner::try_from(name).unwrap();
        assert_eq!(kind(wire).id(), name);
    }
}

#[test]
fn needs_node() {
    for at in everywhere() {
        let home = Home::new();
        let lint = r#""lint":{"enabled":false},"#;
        let (_, config) = read(&home, at, lint, true);
        let needs = at.place.facts().needs_node;
        let node = config.effective.session_node();
        assert_eq!(node.is_some(), needs, "{at:?}");

        // The same question, when `node_modules` leads nowhere.
        symlink("/no/packages", home.0.join("repo/node_modules")).unwrap();
        let mut e = WorktreeEngine::start(home.registration(at, true), Seed::default(), 0).unwrap();
        e.record_gap(0, "its own reason");
        let said = e.failed_runners().remove(0).reason;
        assert_eq!(said != "its own reason", needs, "{at:?}: {said}");
        e.shutdown().unwrap();
    }
}

#[test]
fn own_node() {
    for at in everywhere() {
        let home = Home::new();
        let (mut reg, _) = read(&home, at, "", true);
        reg.processes.push(command("q"));
        // The worktree has a Node, but the project's own name for it is not on PATH.
        let node = home.0.join("session/node");
        fs::rename(home.0.join("bin/node"), &node).unwrap();
        let env = &reg.env;
        reg.env = WorktreeEnv::new(
            env.root().into(),
            env.temp().into(),
            env.home().into(),
            env.git().into(),
            Some(node),
            env.vars().clone(),
        )
        .unwrap();
        let config = Config::read(&reg).unwrap();
        let error = config
            .attempt(&reg, 0, &remote::Remote::default(), false)
            .err()
            .map(|e| e.to_string());
        let bad = error
            .as_ref()
            .is_some_and(|e| e.contains("verify its Node"));
        let node_test = at.runner == Some(Kind::NodeTest);
        let own = node_test && at.place != Place::Container;
        // A container that is not there may give an error of its own.
        assert_eq!(bad, own, "{at:?}: {error:?}");
        if let Some(kind) = at.runner {
            // Pytest's place says no as well, and would hide a wrong answer.
            assert_eq!(runner(kind).own_node, node_test, "{at:?}");
        }

        let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        let recorded = e.record_bad_nodes(vec![("p".into(), io::Error::other("bad"))]);
        assert_eq!(recorded.is_ok(), own, "{at:?}");
        assert_eq!(e.barred.contains(&0), own, "{at:?}");
        e.shutdown().unwrap();
    }
}

#[test]
fn slot() {
    for at in everywhere() {
        let options = object! {
            "batchSize"=>4, "process"=>object!{"project"=>object!{"batchSize"=>3}},
        };
        let (_, files) = Spec::lane(&[spec(at, options)], 0);
        let (slot, expected) = match at.runner {
            Some(Kind::Vitest) => (Slot::None, None),
            Some(Kind::NodeTest) | None => (Slot::One, Some(1)),
            // A project in a Node host is part of the host's options.
            Some(Kind::Jest | Kind::Pytest) => {
                let js = configured(at) == Place::JsHere;
                (Slot::Batch, Some(if js { 3 } else { 4 }))
            }
        };
        assert_eq!(files, expected, "{at:?}");
        // The line asks the project, which is never on a machine.
        assert_eq!(at.slot(), slot, "{at:?}");
    }
}

/// Of a part that failed while a machine is configured.
#[test]
fn starts_with_machine() {
    each(|at| {
        let mut bed = Bed::beside(at, "", true);
        bed.e.record_gap(0, "failed");
        assert!(bed.e.starts_failed(0), "no machine: {at:?}");
        bed.wake();
        bed.e.remote.python = at.place == Place::PytestRouted;
        let failed = bed.e.starts_failed(0);
        let expected = matches!(
            at.place,
            Place::JsHere | Place::JsRouted | Place::PytestRouted
        );
        assert_eq!(!failed, expected, "{at:?}");
        bed.end();
    });
}

/// The loss of one part beside another: the engine contains it, or leaves it
/// to the lane.
#[test]
fn loss_owner() {
    each(|at| {
        let owner = at.place.facts().loss_owner;
        let mut bed = Bed::beside(at, "", true);
        bed.publish();
        bed.hand_over();
        let engine = bed.e.fail_part(0, "failed");
        // A routed pytest can retry a listing separately. Its lane still
        // owns a lost run, just as for routed JS.
        assert_eq!(engine, at.place != Place::JsRouted, "{at:?}");
        assert_eq!(bed.host().place().is_none(), engine, "{at:?}");
        bed.end();

        // A run of each part is under way.
        let mut bed = Bed::beside(at, "", true);
        // Neither is sent before its claim, so neither can end meanwhile.
        bed.e.require_claims();
        bed.run();
        bed.until(true, |b| b.e.flights.len() == 2);
        let engine = bed.e.lose_part(0, "lost");
        assert_eq!(engine, owner == LossOwner::Engine, "{at:?}");
        bed.end();
    });
}

/// A place answers for its runners only where it differs from one of them, and
/// always for a command. Another entry would change nothing now, and hide the
/// runner's answer later.
#[test]
fn a_place_overrides_only_what_differs() {
    fn check<T: PartialEq>(at: At, answer: Option<T>, own: impl Fn(RunnerFacts) -> T) {
        let here = everywhere().into_iter().filter(|a| a.place == at.place);
        let runners: Vec<_> = here.filter_map(|a| a.runner).collect();
        let right = match answer {
            _ if runners.is_empty() => answer.is_some(),
            None => true,
            Some(answer) => runners.iter().any(|kind| own(runner(*kind)) != answer),
        };
        assert!(right, "{at:?}");
    }
    for at in everywhere() {
        let facts = at.place.facts();
        check(at, facts.slot, |r| r.slot);
        check(at, facts.startup_reads, |r| r.startup_reads);
    }
}

#[test]
fn prepared_node_projects_never_get_a_background_host() {
    for at in everywhere()
        .into_iter()
        .filter(|at| at.runner == Some(Kind::NodeTest))
    {
        let home = Home::new();
        home.configure(at, "");
        let path = home.0.join("repo/squeal.config.json");
        let text = fs::read_to_string(&path).unwrap().replace(
            r#""name":"p""#,
            r#""name":"p","prepare":{"command":["node","prepare.mjs"]}"#,
        );
        fs::write(path, text).unwrap();
        let config = Config::read(&home.registration(at, true)).unwrap();
        assert_eq!(config.facts.runner_kind("p"), Kind::NodeTest);
        assert!(config.hosts.is_empty(), "{at:?}");
    }
}

#[test]
fn invalid_settings_preserve_key_inputs_and_broken_json_keeps_the_whole_policy() {
    let at = At { runner: Some(Kind::NodeTest), place: Place::JsHere };
    for (key, valid, invalid) in [
        ("inputs", r#"["data"]"#, "false"),
        ("runtimeFiles", r#"[{"project":"p","tests":["*.js"],"paths":["data"]}]"#, "[{}]"),
        ("env", r#"{"allowlist":["CI"]}"#, r#"{"allowlist":123}"#),
        ("remote", r#"{"allowed":false}"#, r#"{"allowed":1}"#),
    ] {
        let home = Home::new();
        let good = format!(r#""{key}":{valid},"checks":[{{"name":"suite","runner":"nodeTest","at":"manual"}}],"#);
        let (reg, config) = read(&home, at, &good, true);
        let mut engine = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        let before = config.loaded;
        for (text, unparsed) in [("{", true), ("[]", true), (invalid, false)] {
            if unparsed { home.write("repo/squeal.config.json", text); } else {
                home.configure(at, &format!(r#""{key}":{text},"runner":{{"tierSize":2}},"#));
            }
            assert!(Config::read(&engine.reg).is_err());
            engine.reconcile();
            let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while engine.status_view().policy().problems.is_empty() || engine.status_view().policy().unparsed != unparsed {
                engine.step(0, 1000).unwrap();
                assert!(engine.control().problem.is_none(), "{key}: {:?}",engine.control());
                assert!(std::time::Instant::now() < end);
            }
            let after = engine.status_view().policy();
            assert_eq!(after.policy.get(key), before.policy.get(key), "{key}");
            if unparsed { assert_eq!(after.policy, before.policy); } else {
                assert_eq!(after.policy.get("runner").unwrap()["tierSize"], 2);
            }
        }
        engine.shutdown().unwrap();
    }
}
