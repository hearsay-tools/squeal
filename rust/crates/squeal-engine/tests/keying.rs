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
    t.closures[0].imports = Some(vec![FileImports {
        path: "a".into(),
        sha1: squeal_keys::digest::sha1_hex(&[b"a"]),
        static_paths: vec!["z".into(), "m".into()],
        dynamic: vec![],
    }]);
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
#[path = "keying/impact.rs"]
mod impact;
