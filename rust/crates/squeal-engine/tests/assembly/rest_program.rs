//! 032-1264. At rest a status is told what the last listing said only where
//! `node` is the very program that the hosts were. A starter chooses anew.
//! Only Linux says which program a host runs: elsewhere nothing answers.
use super::linked_modules::Clock;
use super::project_node::{nodes, point};
use super::session_node::{Bed, wrapper};
use super::*;
use std::path::Path;

const LINUX: bool = cfg!(target_os = "linux");

/// Another file, as an upgrade in place leaves it.
fn replace(path: &Path, node: &Path) {
    let next = path.with_extension("next");
    fs::copy(node, &next).unwrap();
    fs::rename(next, path).unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE, SQUEAL_PEER_NODE and pnpm install"]
fn a_starter_or_a_program_that_moved_before_the_rest_answers_nothing() {
    let [old, new] = nodes();
    let bed = Bed::vitest();
    let clock = Clock::new();
    let file: fn(&Path, &Path) = replace;
    for (name, first, then, answers) in [
        ("a link", point as fn(&Path, &Path), None, true),
        ("a file", file, None, true),
        ("a starter", wrapper, None, false),
        // Between the start of the host and its rest. Nobody has looked.
        ("a moved link", point, Some((file, &old)), false),
        ("another link", point, Some((point, &old)), false),
        ("a replaced file", file, Some((file, &new)), false),
    ] {
        println!("{name}");
        first(&bed.node, &new);
        let mut e = bed.passed(&clock, false);
        if let Some((then, node)) = then {
            then(&bed.node, node);
        }
        assert!(e.quiet().unwrap());
        assert_eq!(e.rest_compared().is_some(), answers && LINUX);
        e.shutdown().unwrap();
    }
}

/// The host of node:test is of the session's Node, and its tests need not be.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_project_of_another_node_answers_nothing() {
    let [old, new] = nodes();
    let t = Scratch::new("rest-node");
    let session = t.reg().env.session_node().unwrap().canonicalize().unwrap();
    let clock = Clock::new();
    for node in [old, new] {
        let same = node.canonicalize().unwrap() == session;
        t.write("squeal.config.json", &format!(r#"{{"nodeTest":[{{"name":"app","node":"{}","include":["**/*.test.mjs"]}}],"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#, node.display()));
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        clock.ends(&mut e, &Outcome::Pass);
        until(|| {
            pump(&mut e, clock.now());
            e.quiet().unwrap()
        });
        assert_eq!(
            e.rest_compared().is_some(),
            same && LINUX,
            "{}",
            node.display()
        );
        e.shutdown().unwrap();
    }
}
