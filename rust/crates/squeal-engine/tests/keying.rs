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
