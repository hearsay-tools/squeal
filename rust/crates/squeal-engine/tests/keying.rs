use squeal_engine::keying::Identity;

#[test]
fn native_uses_node_platform_names_without_a_node_version() {
    let core = Identity::native().core("none", vec![]);
    assert_eq!(core.node_version, "native");
    assert!(matches!(core.arch.as_str(), "arm64" | "x64"));
    assert!(matches!(core.platform.as_str(), "linux" | "darwin"));
}

use squeal_json::{Value, array, object};
use squeal_wire::{BUNDLE_VERSION, HostStarted, RUNNER_HOST_PROTOCOL};

fn started() -> HostStarted {
    HostStarted::try_from(&object! {
        "protocol" => RUNNER_HOST_PROTOCOL, "version" => BUNDLE_VERSION,
        "host" => object! {"pid" => 123, "nodeVersion" => "v24.21.0", "platform" => "linux", "arch" => "x64"},
        "adapter" => object! {"name" => "vitest", "adapterVersion" => "3", "focuses" => false, "members" => array![]},
        "values" => object! {"omittedTestFiles" => 0, "widths" => Value::Null},
    }).unwrap()
}

#[test]
fn only_the_exact_handshake_can_name_a_js_environment() {
    let mut reply = started();
    reply.host.platform = "darwin".into();
    reply.host.arch = "arm64".into();
    let core = Identity::host(&reply).unwrap().core("none", vec![]);
    assert_eq!(
        (
            core.node_version.as_str(),
            core.platform.as_str(),
            core.arch.as_str()
        ),
        ("v24.21.0", "darwin", "arm64")
    );
    reply.protocol += 1;
    assert!(Identity::host(&reply).is_err());
    reply.protocol -= 1;
    reply.version = "other".into();
    assert!(Identity::host(&reply).is_err());
    reply.version = BUNDLE_VERSION.into();
    reply.host.arch = "".into();
    assert!(Identity::host(&reply).is_err());
}

#[path = "keying/fixture.rs"]
mod fixture;
use fixture::*;
use squeal_engine::revision::Content;
use squeal_wire::runner::FileImports;

#[test]
fn exact_registration_needs_ack_and_impact_is_transitive() {
    let mut t = Fixture::new();
    t.write(".gitignore", "secret\n");
    t.write("secret", "ignored input");
    t.write("helper", "one");
    t.write("setup", "config");
    t.environments[0].runner.files.push("setup".into());
    t.add("a", &["helper", "secret", "missing", "a"]);
    t.add("b", &[]);
    t.pass();
    assert!(t.refresh().unwrap().is_none());
    let p = t.stage();
    assert!(t.refresh().unwrap().is_none());
    t.accept(p);
    let first = t.index();
    let a = file("a");
    let inputs = &first.get(&t.ledger, &a).unwrap().inputs;
    for name in ["a", "helper", "missing", "secret", "setup"] {
        assert!(inputs.contains(&t.id(name)), "{name}");
    }
    assert_eq!(t.ledger.hash(t.id("missing")), Content::Absent);
    let key = t.key(&first, "a");
    t.pass();
    let second = t.index();
    assert_eq!(key, t.key(&second, "a"));
    t.write("helper", "two");
    let p = t.stage();
    let impact = second.impact(&t.ledger, &p).unwrap();
    assert_eq!(impact.affected, std::slice::from_ref(&a));
    assert_eq!(impact.invalidations[0].path, "helper");
    t.accept(p);
    assert!(second.current(&t.ledger, &a).is_none());
    let third = t.index();
    assert_ne!(key, t.key(&third, "a"));
    assert_eq!(t.key(&second, "b"), t.key(&third, "b"));
    t.write("missing", "new");
    t.pass();
    let fourth = t.index();
    assert_ne!(t.key(&fourth, "a"), t.key(&third, "a"));
    t.write("setup", "new config");
    let pass = t.stage();
    assert_eq!(fourth.impact(&t.ledger, &pass).unwrap().affected.len(), 2);
    t.accept(pass);
    let fifth = t.index();
    assert_ne!(t.key(&fourth, "b"), t.key(&fifth, "b"));
}

#[test]
fn imports_need_the_sha1_of_the_same_bytes_not_a_blob_id() {
    let mut t = Fixture::new();
    t.add("a", &["z", "m"]);
    t.closures[0].imports = Some(vec![std::sync::Arc::new(FileImports {
        path: "a".into(),
        sha1: squeal_keys::digest::sha1_hex(&[b"a"]),
        static_paths: vec!["z".into(), "m".into()],
        dynamic: vec![],
    })]);
    t.pass();
    let i = t.index();
    assert_eq!(
        i.get(&t.ledger, &file("a"))
            .unwrap()
            .imports
            .as_ref()
            .unwrap()[0]
            .static_paths,
        [t.id("z"), t.id("m")]
    );
    t.write("a", "changed before observation");
    assert!(t.refresh().is_err());
    t.pass();
    assert!(t.refresh().is_err());
}

#[path = "keying/accept.rs"]
mod accept;
#[path = "keying/contracts.rs"]
mod contracts;
#[path = "keying/env_files.rs"]
mod env_files;
#[path = "keying/globs.rs"]
mod globs;
#[path = "keying/graphs.rs"]
mod graphs;
#[path = "keying/impact.rs"]
mod impact;
#[path = "keying/installs.rs"]
mod installs;
#[path = "keying/inventory.rs"]
mod inventory;
#[path = "keying/linked_names.rs"]
mod linked_names;
#[path = "keying/linked_packages.rs"]
mod linked_packages;
#[path = "keying/moved_links.rs"]
mod moved_links;
#[path = "keying/odd_reads.rs"]
mod odd_reads;
#[path = "keying/outside_files.rs"]
mod outside_files;
#[path = "keying/patches.rs"]
mod patches;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn bundled_session_rekeys_after_host_invalidation() {
    use squeal_wire::{HostRunner, Launch, runner::Session};
    use std::{path::PathBuf, time::Duration};
    let mut t = Fixture::new();
    t.write("helper.mjs", "export default 1;");
    t.write(
        "a.test.mjs",
        "import test from 'node:test'; import x from './helper.mjs'; test('x',()=>x);",
    );
    let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    let options = object! {"childEnv"=>object!{},"process"=>object!{"project"=>object!{
        "name"=>"app", "node"=>node.to_str().unwrap(), "argv"=>array![], "env"=>object!{}, "include"=>array!["a.test.mjs"]
    }}};
    let policy = object! {"observe"=>true,"exclude"=>array![],"excludeProjects"=>array![],"coverage"=>false,"coverageChildren"=>false};
    let launch = Launch {
        program: node,
        cwd: t.env.root().into(),
        temp: t.env.temp().into(),
        env: t.env.vars().clone().into_iter().collect(),
        nice: 0,
        sweeps: false,
        cli: concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        )
        .into(),
    };
    let wait = Duration::from_secs(15);
    let mut session = Session::start(launch, HostRunner::NodeTest, options, policy, wait).unwrap();
    t.producers[0].1.identity = Identity::host(session.started()).unwrap();
    let a = file("a.test.mjs");
    assert_eq!(
        session.test_files(wait).unwrap().wait().unwrap(),
        std::slice::from_ref(&a)
    );
    t.environments = session.environment(wait).unwrap().wait().unwrap();
    t.closures = vec![session.closure(&a, wait).unwrap().wait().unwrap()];
    t.pass();
    let before = t.index();
    assert_eq!(
        before.projects["app"].environment.descriptor.node_version,
        session.started().host.node_version.as_str().unwrap()
    );
    let f = before.get(&t.ledger, &a).unwrap();
    assert!(f.inputs.contains(&t.id("helper.mjs")));
    assert!(
        f.imports
            .as_ref()
            .unwrap()
            .iter()
            .any(|row| row.static_paths.contains(&t.id("helper.mjs")))
    );
    t.write("helper.mjs", "export default 2;");
    let pass = t.stage();
    let impact = before.impact(&t.ledger, &pass).unwrap();
    t.accept(pass);
    assert!(t.refresh().is_err(), "reused the stale import walk");
    session
        .invalidate(&impact.invalidations, wait)
        .unwrap()
        .wait()
        .unwrap();
    t.environments = session.environment(wait).unwrap().wait().unwrap();
    t.closures = vec![session.closure(&a, wait).unwrap().wait().unwrap()];
    let after = t.index();
    assert_ne!(t.key(&before, &a.path), t.key(&after, &a.path));
    session.close(wait).unwrap();
}

#[test]
fn refreshed_keys_match_cold_after_invalidation_and_input_moves() {
    let mut t = Fixture::new();
    t.add("git-reader", &[".git"]);
    t.add("a", &["src/", "src/helper"]);
    t.add("b", &["other"]);
    t.write("src/helper", "1");
    t.write("setup", "default");
    t.environments[0].runner.files.push("setup".into());
    for step in 0..13 {
        match step {
            1 => t.write("src/helper", "2"),
            2 => {
                t.write("a", "changed");
                t.write("other", "3");
            }
            3 => t.write("src/add", ""),
            4 => {
                std::fs::rename(t.env.root().join("src/add"), t.env.root().join("src/new")).unwrap()
            }
            5 => std::fs::remove_file(t.env.root().join("src/new")).unwrap(),
            6 => t.write("setup", "changed"),
            7 => t.environments[0].runner.runner_version.push('1'),
            8 => t.write("node_modules/.package-lock.json", "{}"),
            9 => t.closures[2].paths.push("src/helper".into()),
            10 => {
                t.policy.insert("inputs", array!["setup"]);
            }
            11 => {
                t.policy.insert(
                    "runtimeFiles",
                    array![
                        object! {"project"=>"app","tests"=>array!["b"],"paths"=>array!["runtime"]}
                    ],
                );
            }
            12 => t.write("runtime", "present"),
            _ => (),
        }
        t.pass();
        t.keying.invalidate();
        let warm = t.index();
        let memo = std::mem::take(&mut t.keying);
        let cold = t.index();
        t.keying = memo;
        let (x, y) = (&warm.projects["app"], &cold.projects["app"]);
        assert_eq!(x.environment.hash, y.environment.hash);
        assert_eq!(
            x.walk_files(&t.ledger).unwrap(),
            y.walk_files(&t.ledger).unwrap()
        );
        for path in ["a", "b", "git-reader"] {
            let get = file(path);
            assert_eq!(
                warm.get(&t.ledger, &get),
                cold.get(&t.ledger, &get),
                "step {step}"
            );
        }
    }
}
#[path = "keying/first_walk.rs"]
mod first_walk;
#[path = "keying/same_trees.rs"]
mod same_trees;
#[path = "keying/trees.rs"]
mod trees;
