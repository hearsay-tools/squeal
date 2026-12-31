//! 032-1274. The Node that a Vitest or a Jest host starts with is in every key
//! of its tests. It can move while the host rests or stays open, and then what
//! the other Node said is no result.
use super::linked_modules::{Clock, outcome};
use super::project_node::{nodes, point};
use super::*;
use std::{fs::Permissions, os::unix::fs::PermissionsExt, path::Path};

/// A worktree whose one test passes on Node 26 only, and `bin/node` for it.
pub(super) struct Bed {
    t: Scratch,
    pub(super) node: PathBuf,
    _kit: Option<Scratch>,
}
impl Bed {
    pub(super) fn vitest() -> Self {
        let t = linked_modules::vitest("session-vitest");
        let real = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest");
        cancel::link(&t, "vitest", real.into());
        let test = "import {it} from 'vitest';import n from './n.mjs';it('v',()=>{ON});";
        Self::new(t, "a.spec.mjs", test, None)
    }
    fn jest() -> Self {
        let (home, kit) = jest_looks::kit();
        let t = Scratch::new("session-jest");
        cancel::link(&t, "jest", kit);
        t.write(".gitignore", "node_modules\n");
        t.write("package.json", r#"{"name":"kit","private":true}"#);
        t.write("squeal.config.json", r#"{"jest":[{"name":"kit","config":"jest.config.js"}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
        t.write(
            "jest.config.js",
            "module.exports={testEnvironment:'node',testMatch:['<rootDir>/a.test.js']};",
        );
        t.write("n.js", "module.exports=1;");
        let test = "const n=require('./n.js');test('v',()=>{ON});";
        Self::new(t, "a.test.js", test, Some(home))
    }
    fn new(t: Scratch, file: &str, test: &str, kit: Option<Scratch>) -> Self {
        let on = "if(!process.version.startsWith('v26'))throw Error(process.version+n)";
        t.write(file, &test.replace("ON", on));
        fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
        fs::create_dir(t.0.join("bin")).unwrap();
        let node = t.0.join("bin/node");
        Self { t, node, _kit: kit }
    }
    /// The engine once its test has passed, with a comparison that agrees.
    pub(super) fn passed(&self, clock: &Clock, rests: bool) -> WorktreeEngine {
        let mut reg = self.t.reg();
        let env = &reg.env;
        let mut vars = env.vars().clone();
        let path = squeal_worktree::path_first(&self.node, None).unwrap();
        vars.insert("PATH".into(), path);
        reg.env = WorktreeEnv::new(
            env.root().into(),
            env.temp().into(),
            self.t.0.clone(),
            env.git().into(),
            Some(self.node.clone()),
            vars,
        )
        .unwrap();
        let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        clock.ends(&mut e, &Outcome::Pass);
        if rests {
            until(|| {
                pump(&mut e, clock.now());
                e.quiet().unwrap()
            });
            assert!(e.can_compare_asleep());
        }
        assert!(e.confirm_inputs(1_000 + clock.now() as i64).unwrap());
        assert_eq!(e.control().quiet, rests);
        e
    }
    /// The Node has moved: no comparison agrees, and the next listing has
    /// another key and the other result.
    fn moved(&self, clock: &Clock, mut e: WorktreeEngine) {
        let key = e.status().files[0].key.clone();
        assert!(!e.confirm_inputs(1_000 + clock.now() as i64).unwrap());
        assert_eq!(outcome(&e), None, "{:?}", e.status());
        clock.ends(&mut e, &Outcome::Fail);
        assert_ne!(e.status().files[0].key, key);
        e.shutdown().unwrap();
    }
}

pub(super) fn wrapper(path: &Path, node: &Path) {
    let next = path.with_extension("next");
    fs::write(
        &next,
        format!("#!/bin/sh\nexec '{}' \"$@\"\n", node.display()),
    )
    .unwrap();
    fs::set_permissions(&next, Permissions::from_mode(0o755)).unwrap();
    fs::rename(next, path).unwrap();
}

/// A look sees it, whether the host rests or is open.
fn seen_by_a_look(bed: &Bed) {
    let [old, new] = nodes();
    let clock = Clock::new();
    for rests in [true, false] {
        println!("rests {rests}");
        point(&bed.node, &new);
        let e = bed.passed(&clock, rests);
        point(&bed.node, &old);
        bed.moved(&clock, e);
    }
}

/// The host is open and nobody looks: the run of an edit is on the new Node.
fn seen_by_an_edit(bed: &Bed, file: &str, text: &str) {
    let [old, new] = nodes();
    let clock = Clock::new();
    point(&bed.node, &new);
    let mut e = bed.passed(&clock, false);
    point(&bed.node, &old);
    bed.t.write(file, text);
    clock.ends(&mut e, &Outcome::Fail);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE, SQUEAL_PEER_NODE and pnpm install"]
fn a_look_sees_that_the_node_of_vitest_moved() {
    seen_by_a_look(&Bed::vitest());
}

#[test]
#[ignore = "requires SQUEAL_NODE, SQUEAL_PEER_NODE and pnpm install"]
fn a_look_sees_that_the_node_of_jest_moved() {
    seen_by_a_look(&Bed::jest());
}

#[test]
#[ignore = "requires SQUEAL_NODE, SQUEAL_PEER_NODE and pnpm install"]
fn an_edit_of_vitest_runs_on_the_node_that_is_there_now() {
    seen_by_an_edit(&Bed::vitest(), "n.mjs", "export default 2;");
}

#[test]
#[ignore = "requires SQUEAL_NODE, SQUEAL_PEER_NODE and pnpm install"]
fn an_edit_of_jest_runs_on_the_node_that_is_there_now() {
    seen_by_an_edit(&Bed::jest(), "n.js", "module.exports=2;");
}

/// As the check of node:test's own Node follows them.
#[test]
#[ignore = "requires SQUEAL_NODE, SQUEAL_PEER_NODE and pnpm install"]
fn a_moved_node_is_seen_behind_links_and_in_a_wrapper() {
    let [old, new] = nodes();
    let bed = Bed::vitest();
    let clock = Clock::new();
    let target = bed.t.0.join("outside");
    let turn: [fn(&Path, &Path); 2] = [point, wrapper];
    for to in turn {
        to(&target, &new);
        point(&bed.node, &target);
        let e = bed.passed(&clock, true);
        to(&target, &old);
        bed.moved(&clock, e);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE, SQUEAL_PEER_NODE and pnpm install"]
fn a_node_that_is_gone_takes_the_results_along_until_it_is_back() {
    let [_, new] = nodes();
    let bed = Bed::vitest();
    let clock = Clock::new();
    point(&bed.node, &new);
    let mut e = bed.passed(&clock, true);
    fs::remove_file(&bed.node).unwrap();
    assert!(!e.confirm_inputs(1_000 + clock.now() as i64).unwrap());
    until(|| {
        pump(&mut e, clock.now());
        e.status().problem.is_some()
    });
    assert_eq!(outcome(&e), None);
    point(&bed.node, &new);
    clock.ends(&mut e, &Outcome::Pass);
    e.shutdown().unwrap();
}

/// Nobody asks here. The regular look takes the results along at once, since
/// a command that names no test reads only what is stored, and the listing on
/// the other Node can need minutes.
#[test]
#[ignore = "requires SQUEAL_NODE, SQUEAL_PEER_NODE and pnpm install"]
fn the_regular_look_withdraws_before_it_lists_on_another_node() {
    let [old, new] = nodes();
    let bed = Bed::vitest();
    let mut clock = Clock::new();
    for rests in [true, false] {
        println!("rests {rests}");
        point(&bed.node, &new);
        let mut e = bed.passed(&clock, rests);
        point(&bed.node, &old);
        clock.pass();
        // The first write that changes what is stored.
        let mut withdraws = None;
        until(|| {
            let now = clock.now();
            e.step(now, 1_000 + now as i64).unwrap();
            if let Some((token, write)) = e.pending() {
                withdraws = match write {
                    Write::Revision(_) => e.pending_pass_changed().then_some(true),
                    _ => Some(false),
                };
                e.ack(token).unwrap();
            }
            withdraws.is_some()
        });
        assert_eq!(withdraws, Some(true), "listed first");
        clock.ends(&mut e, &Outcome::Fail);
        e.shutdown().unwrap();
    }
}
